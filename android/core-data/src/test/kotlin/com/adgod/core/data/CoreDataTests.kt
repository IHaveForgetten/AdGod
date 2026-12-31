package com.adgod.core.data

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.prefs.SettingsRepository
import com.adgod.core.data.stats.SqlExecutor
import com.adgod.core.data.stats.SqlRow
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.model.FilterLogEvent
import com.adgod.core.model.LogStatus
import com.adgod.core.model.StatKind
import com.adgod.core.model.StatRange
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.sql.Connection
import java.sql.DriverManager
import java.time.Instant
import java.time.ZoneOffset
import java.util.UUID

private class JdbcSqlExecutor(private val conn: Connection) : SqlExecutor {
    val recordedSql = mutableListOf<String>()

    override fun execBatch(statements: List<String>) {
        conn.createStatement().use { stmt ->
            for (s in statements) {
                recordedSql.add(s)
                stmt.execute(s)
            }
        }
    }

    override fun exec(sql: String, args: List<Any?>) {
        recordedSql.add(sql)
        conn.prepareStatement(sql).use { ps ->
            args.forEachIndexed { idx, arg -> ps.setObject(idx + 1, arg) }
            ps.executeUpdate()
        }
    }

    override fun execTransactional(statements: List<Pair<String, List<Any?>>>) {
        val prevAuto = conn.autoCommit
        conn.autoCommit = false
        try {
            for ((sql, args) in statements) {
                exec(sql, args)
            }
            conn.commit()
        } catch (t: Throwable) {
            runCatching { conn.rollback() }
            throw t
        } finally {
            conn.autoCommit = prevAuto
        }
    }

    override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> {
        conn.prepareStatement(sql).use { ps ->
            args.forEachIndexed { idx, arg -> ps.setObject(idx + 1, arg) }
            ps.executeQuery().use { rs ->
                val out = ArrayList<T>()
                val row = object : SqlRow {
                    override fun getString(index: Int): String = rs.getString(index + 1).orEmpty()
                    override fun getLong(index: Int): Long = rs.getLong(index + 1)
                }
                while (rs.next()) out.add(mapper(row))
                return out
            }
        }
    }
}

class CoreDataTests {
    @Test
    fun statsStoreMatchesDesktopInvariants() {
        val dbFile = File.createTempFile("adgod_stats_${UUID.randomUUID()}", ".db")
        val conn = DriverManager.getConnection("jdbc:sqlite:${dbFile.absolutePath}")
        try {
            val fixedNow = Instant.parse("2026-12-26T12:30:00Z").epochSecond
            val exec = JdbcSqlExecutor(conn)
            val store = StatsSqlStore(exec, nowEpochSeconds = { fixedNow }, zoneId = { ZoneOffset.UTC })

            store.record(StatKind.ALLOWED, "Microsoft", "Search", "Firefox", "org.mozilla.firefox", "   ", 0)
            store.record(StatKind.TRACKER_BLOCKED, "Microsoft", "Tracker", "Firefox", "org.mozilla.firefox", "Telemetry.MSN.com.", 512)
            store.record(StatKind.AD_BLOCKED, "", "", "", "", "ads.example.com", 1024)
            store.record(StatKind.DNS_BLOCKED, "Google", "Advertising", "System", "android", "doubleclick.net", 256)

            val b24 = store.queryBundle(StatRange.H24)
            assertEquals(4L, b24.overview.totalRequests)
            assertEquals(1L, b24.overview.adsBlocked)
            assertEquals(1L, b24.overview.trackersBlocked)
            assertEquals(1L, b24.overview.dnsBlocked)
            assertEquals(3L, b24.overview.totalBlocked)
            assertEquals(1792L, b24.overview.bytesSaved)
            assertEquals(24, b24.overview.timeline.size)
            assertEquals(b24.overview.totalRequests, b24.overview.timeline.sumOf { it.totalRequests })
            assertEquals(b24.overview.adsBlocked, b24.overview.timeline.sumOf { it.adsBlocked })

            assertTrue(b24.domains.all { it.domain.isNotEmpty() })
            assertTrue(b24.domains.any { it.domain == "telemetry.msn.com" })

            val ms = b24.companies.first { it.company == "Microsoft" }
            assertEquals("Tracker", ms.category)
            assertEquals(2L, ms.totalRequests)
            assertEquals(1L, ms.blockedRequests)

            val b7 = store.queryBundle(StatRange.D7)
            assertEquals(7, b7.overview.timeline.size)
            assertEquals(4L, b7.overview.timeline.sumOf { it.totalRequests })

            val b30 = store.queryBundle(StatRange.D30)
            assertEquals(30, b30.overview.timeline.size)

            // Insert row 72h earlier to verify "all" switches to daily bucketing when span > 48h
            val oldHour = Math.floorDiv(fixedNow, 3600L) - 72L
            exec.exec(
                "INSERT INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved) VALUES (?, 4, 2, 0, 0, 0, 200)",
                listOf(oldHour)
            )
            val bAll = store.queryBundle(StatRange.ALL)
            assertEquals(8L, bAll.overview.totalRequests)
            assertTrue(bAll.overview.timeline.size in 4..5)
            assertEquals(8L, bAll.overview.timeline.sumOf { it.totalRequests })

            store.clear()
            val cleared = store.queryBundle(StatRange.ALL)
            assertEquals(0L, cleared.overview.totalRequests)
            assertTrue(cleared.overview.timeline.isEmpty())
            assertTrue(cleared.companies.isEmpty())
            assertTrue(cleared.domains.isEmpty())

            // Verify zero SQLite 3.24+ ON CONFLICT syntax used (compatibility with Android 8-10 SQLite 3.19-3.22)
            assertTrue(exec.recordedSql.none { it.contains("ON CONFLICT", ignoreCase = true) })
        } finally {
            conn.close()
            dbFile.delete()
        }
    }

    @Test
    fun statsStoreUsesSqlite3CompatibleUpsertPrecedenceAndSwallowsDbErrors() {
        val dbFile = File.createTempFile("adgod_stats_compat_${UUID.randomUUID()}", ".db")
        val conn = DriverManager.getConnection("jdbc:sqlite:${dbFile.absolutePath}")
        try {
            val fixedNow = Instant.parse("2026-12-27T10:00:00Z").epochSecond
            val exec = JdbcSqlExecutor(conn)
            val store = StatsSqlStore(exec, nowEpochSeconds = { fixedNow }, zoneId = { ZoneOffset.UTC })

            // General -> Analytics (allowed) -> Tracker (blocked) -> Search (allowed, must NOT downgrade Tracker)
            store.record(StatKind.ALLOWED, "Acme", "General", "App", "com.acme", "a.acme.com", 0)
            store.record(StatKind.ALLOWED, "Acme", "Analytics", "App", "com.acme", "a.acme.com", 0)
            store.record(StatKind.TRACKER_BLOCKED, "Acme", "Tracker", "App", "com.acme", "t.acme.com", 300)
            store.record(StatKind.ALLOWED, "Acme", "Search", "App", "com.acme", "s.acme.com", 0)

            val bundle = store.queryBundle(StatRange.H24)
            val acme = bundle.companies.first { it.company == "Acme" }
            assertEquals("Tracker", acme.category)
            assertEquals(4L, acme.totalRequests)
            assertEquals(1L, acme.blockedRequests)
            assertEquals(300L, acme.bytesSaved)
            assertTrue(exec.recordedSql.any { it.contains("INSERT OR IGNORE", ignoreCase = true) })
            assertTrue(exec.recordedSql.none { it.contains("ON CONFLICT", ignoreCase = true) })
        } finally {
            conn.close()
            dbFile.delete()
        }

        val brokenExec = object : SqlExecutor {
            override fun execBatch(statements: List<String>) {
                throw IllegalStateException("disk full")
            }
            override fun exec(sql: String, args: List<Any?>) {
                throw IllegalStateException("locked")
            }
            override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> {
                throw IllegalStateException("corrupt")
            }
        }
        val resilient = StatsSqlStore(brokenExec)
        resilient.record(StatKind.AD_BLOCKED, "X", "Advertising", "App", "pkg", "ads.x", 10)
        assertEquals(0L, resilient.queryBundle(StatRange.H24).overview.totalRequests)
        resilient.clear()
    }

    @Test
    fun filteringLogBusCapsCapacityAndPreservesNewestFirst() {
        val bus = FilteringLogBus(maxEntries = 3)
        repeat(5) { idx ->
            bus.push(
                FilterLogEvent(
                    protocol = "DNS",
                    method = "QUERY",
                    url = "https://d$idx.example",
                    domain = "d$idx.example",
                    status = LogStatus.BLOCKED
                )
            )
        }
        val items = bus.snapshot()
        assertEquals(3, items.size)
        assertEquals("d4.example", items.first().domain)
        assertEquals("d2.example", items.last().domain)
        bus.clear()
        assertTrue(bus.events.value.isEmpty())
    }

    @Test
    fun settingsRepositoryPersistsAndImportsSchemaV1() {
        val tmp = File.createTempFile("adgod_settings_${UUID.randomUUID()}", ".json")
        try {
            val repo = SettingsRepository(tmp)
            repo.update { it.copy(adBlocker = it.adBlocker.copy(allowlist = listOf("keep.example"))) }
            val reloaded = SettingsRepository(tmp)
            assertEquals(listOf("keep.example"), reloaded.current().adBlocker.allowlist)
            val exported = reloaded.exportSchemaV1()
            assertTrue(exported.contains("keep.example"))
        } finally {
            tmp.delete()
        }
    }
}
