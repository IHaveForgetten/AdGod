package com.adgod.core.data.stats

import com.adgod.core.model.AppStatRow
import com.adgod.core.model.CompanyStatRow
import com.adgod.core.model.DomainStatRow
import com.adgod.core.model.HourlyPoint
import com.adgod.core.model.OverviewStats
import com.adgod.core.model.StatKind
import com.adgod.core.model.StatRange
import com.adgod.core.model.StatisticsBundle
import java.time.Instant
import java.time.ZoneId

/**
 * 4-table SQLite statistics store matching src-tauri/src/telemetry/sqlite.rs 1:1.
 */
class StatsSqlStore(
    private val sql: SqlExecutor,
    private val nowEpochSeconds: () -> Long = { Instant.now().epochSecond },
    private val zoneId: () -> ZoneId = { ZoneId.systemDefault() }
) {
    private val lock = Any()

    init {
        runCatching { initSchema() }
    }

    private fun initSchema() {
        sql.execBatch(
            listOf(
                """
                CREATE TABLE IF NOT EXISTS hourly_stats (
                    bucket_hour INTEGER PRIMARY KEY,
                    total_requests INTEGER NOT NULL DEFAULT 0,
                    ads_blocked INTEGER NOT NULL DEFAULT 0,
                    trackers_blocked INTEGER NOT NULL DEFAULT 0,
                    threats_blocked INTEGER NOT NULL DEFAULT 0,
                    dns_blocked INTEGER NOT NULL DEFAULT 0,
                    bytes_saved INTEGER NOT NULL DEFAULT 0
                )
                """.trimIndent(),
                """
                CREATE TABLE IF NOT EXISTS company_stats (
                    bucket_hour INTEGER NOT NULL,
                    company TEXT NOT NULL,
                    category TEXT NOT NULL,
                    total_requests INTEGER NOT NULL DEFAULT 0,
                    blocked_requests INTEGER NOT NULL DEFAULT 0,
                    bytes_saved INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (bucket_hour, company)
                )
                """.trimIndent(),
                """
                CREATE TABLE IF NOT EXISTS app_stats (
                    bucket_hour INTEGER NOT NULL,
                    app_name TEXT NOT NULL,
                    app_path TEXT NOT NULL,
                    total_requests INTEGER NOT NULL DEFAULT 0,
                    blocked_requests INTEGER NOT NULL DEFAULT 0,
                    bytes_saved INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (bucket_hour, app_name)
                )
                """.trimIndent(),
                """
                CREATE TABLE IF NOT EXISTS domain_stats (
                    bucket_hour INTEGER NOT NULL,
                    domain TEXT NOT NULL,
                    total_requests INTEGER NOT NULL DEFAULT 0,
                    blocked_requests INTEGER NOT NULL DEFAULT 0,
                    bytes_saved INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (bucket_hour, domain)
                )
                """.trimIndent()
            )
        )
    }

    fun record(
        kind: StatKind,
        company: String,
        category: String,
        appName: String,
        appPackage: String,
        domain: String,
        bytesSaved: Long = 0L
    ) {
        val bucket = Math.floorDiv(nowEpochSeconds(), 3600L)
        val cleanDomain = domain.trim().trimEnd('.').lowercase()
        val cleanCompany = company.trim().ifEmpty { "Other" }
        val cleanCategory = category.trim().ifEmpty { "General" }
        val cleanApp = appName.trim().ifEmpty { "Unknown App" }
        val cleanPath = appPackage.trim()
        val safeBytes = bytesSaved.coerceAtLeast(0L)

        val (ad, tr, th, dns, blocked) = when (kind) {
            StatKind.ALLOWED -> listOf(0L, 0L, 0L, 0L, 0L)
            StatKind.AD_BLOCKED -> listOf(1L, 0L, 0L, 0L, 1L)
            StatKind.TRACKER_BLOCKED -> listOf(0L, 1L, 0L, 0L, 1L)
            StatKind.THREAT_BLOCKED -> listOf(0L, 0L, 1L, 0L, 1L)
            StatKind.DNS_BLOCKED -> listOf(0L, 0L, 0L, 1L, 1L)
        }

        synchronized(lock) {
            runCatching {
                val stmts = ArrayList<Pair<String, List<Any?>>>(8)
                stmts.add(
                    """
                    INSERT OR IGNORE INTO hourly_stats (bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved)
                    VALUES (?, 0, 0, 0, 0, 0, 0)
                    """.trimIndent() to listOf(bucket)
                )
                stmts.add(
                    """
                    UPDATE hourly_stats SET
                      total_requests = total_requests + 1,
                      ads_blocked = ads_blocked + ?,
                      trackers_blocked = trackers_blocked + ?,
                      threats_blocked = threats_blocked + ?,
                      dns_blocked = dns_blocked + ?,
                      bytes_saved = bytes_saved + ?
                    WHERE bucket_hour = ?
                    """.trimIndent() to listOf(ad, tr, th, dns, safeBytes, bucket)
                )

                stmts.add(
                    """
                    INSERT OR IGNORE INTO company_stats (bucket_hour, company, category, total_requests, blocked_requests, bytes_saved)
                    VALUES (?, ?, ?, 0, 0, 0)
                    """.trimIndent() to listOf(bucket, cleanCompany, cleanCategory)
                )
                stmts.add(
                    """
                    UPDATE company_stats SET
                      category = CASE
                        WHEN ? > 0 AND ? NOT IN ('General', 'Search', '') THEN ?
                        WHEN category IN ('General', '') AND ? <> '' THEN ?
                        ELSE category
                      END,
                      total_requests = total_requests + 1,
                      blocked_requests = blocked_requests + ?,
                      bytes_saved = bytes_saved + ?
                    WHERE bucket_hour = ? AND company = ?
                    """.trimIndent() to listOf(
                        blocked, cleanCategory, cleanCategory,
                        cleanCategory, cleanCategory,
                        blocked, safeBytes,
                        bucket, cleanCompany
                    )
                )

                stmts.add(
                    """
                    INSERT OR IGNORE INTO app_stats (bucket_hour, app_name, app_path, total_requests, blocked_requests, bytes_saved)
                    VALUES (?, ?, ?, 0, 0, 0)
                    """.trimIndent() to listOf(bucket, cleanApp, cleanPath)
                )
                stmts.add(
                    """
                    UPDATE app_stats SET
                      total_requests = total_requests + 1,
                      blocked_requests = blocked_requests + ?,
                      bytes_saved = bytes_saved + ?
                    WHERE bucket_hour = ? AND app_name = ?
                    """.trimIndent() to listOf(blocked, safeBytes, bucket, cleanApp)
                )

                if (cleanDomain.isNotEmpty()) {
                    stmts.add(
                        """
                        INSERT OR IGNORE INTO domain_stats (bucket_hour, domain, total_requests, blocked_requests, bytes_saved)
                        VALUES (?, ?, 0, 0, 0)
                        """.trimIndent() to listOf(bucket, cleanDomain)
                    )
                    stmts.add(
                        """
                        UPDATE domain_stats SET
                          total_requests = total_requests + 1,
                          blocked_requests = blocked_requests + ?,
                          bytes_saved = bytes_saved + ?
                        WHERE bucket_hour = ? AND domain = ?
                        """.trimIndent() to listOf(blocked, safeBytes, bucket, cleanDomain)
                    )
                }

                sql.execTransactional(stmts)
            }
        }
    }

    fun queryBundle(range: StatRange): StatisticsBundle = synchronized(lock) {
        runCatching { queryBundleInternal(range) }.getOrElse { StatisticsBundle(range = range.wireValue) }
    }

    private fun queryBundleInternal(range: StatRange): StatisticsBundle {
        val nowSec = nowEpochSeconds()
        val nowHour = Math.floorDiv(nowSec, 3600L)
        val offsetSeconds = zoneId().rules.getOffset(Instant.ofEpochSecond(nowSec)).totalSeconds.toLong()
        val offsetHours = Math.floorDiv(offsetSeconds, 3600L)
        val todayStart = TimelineBuilder.localDayStart(nowHour, offsetHours)

        val minHour = when (range) {
            StatRange.H24 -> nowHour - 23L
            StatRange.D7 -> todayStart - 6L * 24L
            StatRange.D30 -> todayStart - 29L * 24L
            StatRange.ALL -> 0L
        }

        val rawPoints = sql.query(
            """
            SELECT bucket_hour, total_requests, ads_blocked, trackers_blocked, threats_blocked, dns_blocked, bytes_saved
            FROM hourly_stats WHERE bucket_hour >= ? ORDER BY bucket_hour ASC
            """.trimIndent(),
            listOf(minHour)
        ) { r ->
            HourlyPoint(
                bucketHour = r.getLong(0),
                totalRequests = r.getLong(1),
                adsBlocked = r.getLong(2),
                trackersBlocked = r.getLong(3),
                threatsBlocked = r.getLong(4),
                dnsBlocked = r.getLong(5),
                bytesSaved = r.getLong(6)
            )
        }

        var totalReq = 0L
        var ads = 0L
        var trackers = 0L
        var threats = 0L
        var dns = 0L
        var bytes = 0L
        for (p in rawPoints) {
            totalReq += p.totalRequests
            ads += p.adsBlocked
            trackers += p.trackersBlocked
            threats += p.threatsBlocked
            dns += p.dnsBlocked
            bytes += p.bytesSaved
        }

        val companies = sql.query(
            """
            SELECT company,
                   COALESCE(
                       NULLIF(MAX(CASE WHEN blocked_requests > 0 AND category NOT IN ('General', 'Search', '') THEN category END), ''),
                       NULLIF(MAX(CASE WHEN category NOT IN ('General', '') THEN category END), ''),
                       MAX(category)
                   ) AS resolved_category,
                   SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
            FROM company_stats WHERE bucket_hour >= ? AND company <> ''
            GROUP BY company ORDER BY SUM(blocked_requests) DESC, SUM(total_requests) DESC LIMIT 40
            """.trimIndent(),
            listOf(minHour)
        ) { r ->
            CompanyStatRow(
                company = r.getString(0),
                category = r.getString(1),
                totalRequests = r.getLong(2),
                blockedRequests = r.getLong(3),
                bytesSaved = r.getLong(4)
            )
        }

        val apps = sql.query(
            """
            SELECT app_name, MAX(app_path), SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
            FROM app_stats WHERE bucket_hour >= ? AND app_name <> ''
            GROUP BY app_name ORDER BY SUM(total_requests) DESC LIMIT 40
            """.trimIndent(),
            listOf(minHour)
        ) { r ->
            AppStatRow(
                appName = r.getString(0),
                appPath = r.getString(1),
                totalRequests = r.getLong(2),
                blockedRequests = r.getLong(3),
                bytesSaved = r.getLong(4)
            )
        }

        val domains = sql.query(
            """
            SELECT domain, SUM(total_requests), SUM(blocked_requests), SUM(bytes_saved)
            FROM domain_stats WHERE bucket_hour >= ? AND domain <> ''
            GROUP BY domain ORDER BY SUM(blocked_requests) DESC, SUM(total_requests) DESC LIMIT 60
            """.trimIndent(),
            listOf(minHour)
        ) { r ->
            DomainStatRow(
                domain = r.getString(0),
                totalRequests = r.getLong(1),
                blockedRequests = r.getLong(2),
                bytesSaved = r.getLong(3)
            )
        }

        val timeline = TimelineBuilder.buildContinuousTimeline(range, nowHour, offsetHours, rawPoints)

        return StatisticsBundle(
            range = range.wireValue,
            overview = OverviewStats(
                totalRequests = totalReq,
                adsBlocked = ads,
                trackersBlocked = trackers,
                threatsBlocked = threats,
                dnsBlocked = dns,
                bytesSaved = bytes,
                timeline = timeline
            ),
            companies = companies,
            apps = apps,
            domains = domains
        )
    }

    fun clear() = synchronized(lock) {
        runCatching {
            sql.execBatch(
                listOf(
                    "DELETE FROM hourly_stats",
                    "DELETE FROM company_stats",
                    "DELETE FROM app_stats",
                    "DELETE FROM domain_stats"
                )
            )
        }
    }
}
