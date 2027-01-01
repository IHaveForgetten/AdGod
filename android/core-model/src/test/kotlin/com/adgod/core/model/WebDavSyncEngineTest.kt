package com.adgod.core.model

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class WebDavSyncEngineTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun legacyWebDavSettingsDeserializeWithSyncDefaultsAndSyncFilesDoNotMatchBackupRegex() {
        val oldJson = """
            {
              "enabled": true,
              "serverUrl": "https://nas.local/dav",
              "username": "u",
              "password": "p",
              "remoteDir": "/AdGod",
              "maxRemoteBackups": 5
            }
        """.trimIndent()
        val decoded = json.decodeFromString(WebDavSettings.serializer(), oldJson)
        assertTrue(decoded.enabled)
        assertFalse(decoded.syncEnabled)
        assertEquals(15, decoded.syncIntervalMinutes)
        assertEquals("", decoded.syncDeviceId)
        assertTrue(decoded.syncScope.subscriptions)
        assertTrue(decoded.syncScope.userRules)
        assertTrue(decoded.syncScope.allowlist)
        assertTrue(decoded.syncScope.dnsFilters)
        assertTrue(decoded.syncScope.dnsUserRules)
        assertFalse("dnsUpstreams MUST default to false to prevent AdGod Home loop", decoded.syncScope.dnsUpstreams)
        assertTrue(decoded.syncScope.stealth)
        assertEquals(0L, decoded.lastSyncRevision)
        assertNull(decoded.lastSyncEtag)

        assertFalse(WebDavPaths.BACKUP_FILE_REGEX.matches(WebDavPaths.SYNC_STATE_PLAIN_FILE))
        assertFalse(WebDavPaths.BACKUP_FILE_REGEX.matches(WebDavPaths.SYNC_STATE_ENCRYPTED_FILE))
        assertFalse(WebDavPaths.isSafeBackupFileName(WebDavPaths.SYNC_STATE_PLAIN_FILE))
        assertFalse(WebDavPaths.isSafeBackupFileName(WebDavPaths.SYNC_STATE_ENCRYPTED_FILE))
        assertTrue(WebDavPaths.isAllowedSyncFileName(WebDavPaths.SYNC_STATE_PLAIN_FILE))
        assertTrue(WebDavPaths.isAllowedSyncFileName(WebDavPaths.SYNC_STATE_ENCRYPTED_FILE))
    }

    @Test
    fun firstSyncAntiResurrectionPreventsNewDeviceFromRevivingTombstonesOrOverwritingRemoteScalars() {
        val tRemote = "2026-12-30T10:00:00.000Z"
        val now = Instant.parse("2026-12-31T16:00:00.000Z")

        val remote = SyncStateDocument(
            revision = 3,
            updatedAt = tRemote,
            updatedBy = "desktop-11111111",
            sourceApp = "desktop",
            sections = SyncSections(
                allowlist = SyncAllowlistSection(
                    items = mapOf(
                        "deleted.example.com" to SyncItem("deleted.example.com", tRemote, "desktop-11111111", deleted = true),
                        "kept.example.com" to SyncItem("kept.example.com", tRemote, "desktop-11111111", deleted = false)
                    ),
                    inverted = SyncScalar(true, tRemote, "desktop-11111111")
                ),
                stealth = SyncStealthSection(
                    enabled = SyncScalar(false, tRemote, "desktop-11111111"),
                    blockTrackers = SyncScalar(true, tRemote, "desktop-11111111"),
                    stripTrackingParams = SyncScalar(false, tRemote, "desktop-11111111"),
                    sendDnt = SyncScalar(true, tRemote, "desktop-11111111"),
                    hideReferer = SyncScalar(true, tRemote, "desktop-11111111"),
                    blockWebrtc = SyncScalar(true, tRemote, "desktop-11111111")
                )
            )
        )

        val local = AppSettings(
            adBlocker = AdBlockerSettings(
                allowlist = listOf("deleted.example.com", "brand-new-android.example.com"),
                allowlistInverted = false
            ),
            stealth = StealthSettings(enabled = true, stripTrackingParams = true)
        )

        val outcome = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = WebDavSyncScope(),
            deviceId = "android-aaaaaaaa",
            now = now
        )

        val mergedAllow = outcome.mergedDocument.sections.allowlist.items
        assertTrue("Deleted remote key must NOT be resurrected by joining device", mergedAllow["deleted.example.com"]!!.deleted)
        assertFalse(mergedAllow["kept.example.com"]!!.deleted)
        assertFalse("Brand-new local item absent from remote must merge in", mergedAllow["brand-new-android.example.com"]!!.deleted)
        assertEquals(WebDavSyncEngine.formatTimestamp(now), mergedAllow["brand-new-android.example.com"]!!.updatedAt)
        assertTrue("Remote scalar inverted=true must win over joining device default", outcome.mergedDocument.sections.allowlist.inverted!!.value)
        assertFalse("Remote stealth.enabled=false must win over joining device default", outcome.mergedDocument.sections.stealth.enabled!!.value)
        assertTrue(outcome.shouldUpload)
        assertTrue(outcome.appliedLocal)
        assertFalse("deleted.example.com must be removed locally", "deleted.example.com" in outcome.updatedSettings.adBlocker.allowlist)
        assertTrue("kept.example.com" in outcome.updatedSettings.adBlocker.allowlist)
        assertTrue("brand-new-android.example.com" in outcome.updatedSettings.adBlocker.allowlist)
        assertTrue(outcome.updatedSettings.adBlocker.allowlistInverted)
        assertFalse(outcome.updatedSettings.stealth.enabled)
    }

    @Test
    fun incrementalSyncHandlesAddModifyTombstoneDeleteAndReAddAndGc90Days() {
        val t1 = Instant.parse("2026-09-01T00:00:00.000Z")
        val t2 = Instant.parse("2026-12-31T16:00:00.000Z") // > 90 days later
        val initialSettings = AppSettings(
            adBlocker = AdBlockerSettings(
                userRules = listOf(
                    UserRuleEntry(id = "r1", rule = "||Keep.Example^", enabled = true),
                    UserRuleEntry(id = "r2", rule = "||DeleteMe.Example^", enabled = true)
                ),
                allowlist = listOf("old-del.example.com", "live.example.com")
            )
        )

        val initOut = WebDavSyncEngine.computeSync(
            localSettings = initialSettings,
            baseline = null,
            remote = null,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = t1
        )
        assertTrue(initOut.shouldUpload)
        assertEquals(1L, initOut.mergedDocument.revision)

        // Inject an ancient tombstone (>90 days old) on remote to verify GC
        val remoteWithOldTombstone = initOut.mergedDocument.copy(
            sections = initOut.mergedDocument.sections.copy(
                allowlist = initOut.mergedDocument.sections.allowlist.copy(
                    items = initOut.mergedDocument.sections.allowlist.items + (
                        "expired.example.com" to SyncItem(
                            value = "expired.example.com",
                            updatedAt = "2026-08-01T00:00:00.000Z",
                            updatedBy = "desktop-1",
                            deleted = true
                        )
                        )
                )
            )
        )

        // Modify r1, delete r2 (case-preserved key!), add r3
        val edited = initialSettings.copy(
            adBlocker = initialSettings.adBlocker.copy(
                userRules = listOf(
                    UserRuleEntry(id = "r1", rule = "||Keep.Example^", enabled = false, comment = "paused"),
                    UserRuleEntry(id = "r3", rule = "||New.Example^", enabled = true)
                )
            )
        )
        val incOut = WebDavSyncEngine.computeSync(
            localSettings = edited,
            baseline = initOut.mergedDocument,
            remote = remoteWithOldTombstone,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = t2
        )

        val ruleItems = incOut.mergedDocument.sections.userRules.items
        assertFalse(ruleItems["||Keep.Example^"]!!.value.enabled)
        assertEquals("paused", ruleItems["||Keep.Example^"]!!.value.comment)
        assertTrue("Deleted rule must become tombstone", ruleItems["||DeleteMe.Example^"]!!.deleted)
        assertFalse(ruleItems["||New.Example^"]!!.deleted)
        assertNull("Expired >90d tombstone must be pruned by GC", incOut.mergedDocument.sections.allowlist.items["expired.example.com"])
        assertEquals(1, incOut.tombstonesPruned)
        assertTrue(incOut.shouldUpload)

        // Re-adding a previously deleted rule revives it with newer timestamp
        val t3 = t2.plusSeconds(10)
        val reAdded = edited.copy(
            adBlocker = edited.adBlocker.copy(
                userRules = edited.adBlocker.userRules + UserRuleEntry(id = "r2-new", rule = "||DeleteMe.Example^", enabled = true)
            )
        )
        val reviveOut = WebDavSyncEngine.computeSync(
            localSettings = reAdded,
            baseline = incOut.mergedDocument,
            remote = incOut.mergedDocument,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = t3
        )
        assertFalse(reviveOut.mergedDocument.sections.userRules.items["||DeleteMe.Example^"]!!.deleted)
        assertTrue(reviveOut.shouldUpload)

        // Running sync again with zero diff skips PUT
        val noopOut = WebDavSyncEngine.computeSync(
            localSettings = reviveOut.updatedSettings,
            baseline = reviveOut.mergedDocument,
            remote = reviveOut.mergedDocument,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = t3.plusSeconds(5)
        )
        assertFalse("Identical state must skip remote PUT", noopOut.shouldUpload)
        assertFalse(noopOut.appliedLocal)
    }

    @Test
    fun uncheckedSectionsPassThroughVerbatimAndBuiltinTombstonesDegradeToDisabled() {
        val tRemote = "2026-12-31T15:00:00.000Z"
        val now = Instant.parse("2026-12-31T16:00:00.000Z")
        val remote = SyncStateDocument(
            revision = 4,
            updatedAt = tRemote,
            updatedBy = "home-1",
            sourceApp = "home",
            sections = SyncSections(
                dnsUpstreams = SyncDnsUpstreamSection(
                    items = mapOf(
                        "doq|quic://dns.adguard-dns.com:853" to SyncItem(
                            value = SyncDnsUpstreamValue(
                                id = "remote-doq",
                                name = "AdGuard DoQ",
                                protocol = DnsProtocol.DOQ,
                                endpoint = "quic://dns.adguard-dns.com:853",
                                bootstrapIp = "94.140.14.14"
                            ),
                            updatedAt = tRemote,
                            updatedBy = "home-1",
                            deleted = false
                        )
                    )
                ),
                dnsFilters = SyncDnsFilterSection(
                    items = mapOf(
                        "builtin://starter_dns_filters.txt" to SyncItem(
                            value = SyncDnsFilterValue(
                                id = "builtin-dns",
                                name = "Built-in",
                                url = "builtin://starter_dns_filters.txt",
                                enabled = false
                            ),
                            updatedAt = tRemote,
                            updatedBy = "home-1",
                            deleted = true
                        )
                    )
                )
            )
        )

        val local = AppSettings(
            dns = DnsSettings(
                servers = listOf(
                    DnsServerPreset(id = "local-home", name = "LAN Home", protocol = DnsProtocol.DOH, endpoint = "https://192.168.1.2/dns-query")
                ),
                dnsFilters = listOf(
                    DnsFilterList(id = "builtin-dns", name = "Built-in", url = "builtin://starter_dns_filters.txt", enabled = true, builtin = true)
                )
            )
        )

        // 1. With dnsUpstreams unchecked: remote DoQ stays untouched on cloud AND local LAN Home stays untouched!
        val outOff = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = WebDavSyncScope(dnsUpstreams = false),
            deviceId = "android-1",
            now = now
        )
        assertTrue(outOff.mergedDocument.sections.dnsUpstreams.items.containsKey("doq|quic://dns.adguard-dns.com:853"))
        assertEquals(1, outOff.mergedDocument.sections.dnsUpstreams.items.size)
        assertEquals("local-home", outOff.updatedSettings.dns.servers.single().id)
        // Builtin DNS filter tombstoned by remote MUST remain present locally with enabled=false
        val localBuiltin = outOff.updatedSettings.dns.dnsFilters.firstOrNull { it.id == "builtin-dns" }
        assertNotNull("Builtin filter must NOT be deleted locally", localBuiltin)
        assertFalse("Builtin filter tombstone must downgrade to enabled=false", localBuiltin!!.enabled)

        // 2. With dnsUpstreams checked: Android accepts DoQ alongside local upstream (all-protocol sync)
        val outOn = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = WebDavSyncScope(dnsUpstreams = true),
            deviceId = "android-1",
            now = now
        )
        assertTrue(outOn.updatedSettings.dns.servers.any { it.protocol == DnsProtocol.DOQ })
        assertTrue(outOn.updatedSettings.dns.servers.any { it.id == "local-home" })
    }

    @Test
    fun syncEngineStrictlyIsolatesSensitiveLocalSettings() {
        val tRemote = "2026-12-31T15:00:00.000Z"
        val local = AppSettings(
            webdav = WebDavSettings(enabled = true, serverUrl = "https://dav.example/dav", password = "secret", encryptionPassword = "enc"),
            appPolicies = listOf(ManagedAppPolicy(packageName = "com.bank.app", appName = "Bank", excludeFromVpn = true)),
            outboundProxy = OutboundProxySettings(host = "127.0.0.1", port = 7890, password = "pxy"),
            https = HttpsSettings(enabled = true, browsersOnly = false),
            dns = DnsSettings(adGodHome = AdGodHomeConfig(enabled = true, host = "192.168.1.5", authToken = "tok"))
        )
        val remote = SyncStateDocument(
            revision = 2,
            updatedAt = tRemote,
            updatedBy = "desktop-1",
            sourceApp = "desktop",
            sections = SyncSections(
                allowlist = SyncAllowlistSection(
                    items = mapOf("synced.example.com" to SyncItem("synced.example.com", tRemote, "desktop-1"))
                )
            )
        )
        val out = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:00:00.000Z")
        )
        val encoded = WebDavSyncEngine.encodeDocument(out.mergedDocument)
        assertFalse(encoded.contains("secret"))
        assertFalse(encoded.contains("pxy"))
        assertFalse(encoded.contains("com.bank.app"))
        assertFalse(encoded.contains("tok"))
        assertEquals(local.webdav, out.updatedSettings.webdav)
        assertEquals(local.appPolicies, out.updatedSettings.appPolicies)
        assertEquals(local.outboundProxy, out.updatedSettings.outboundProxy)
        assertEquals(local.https, out.updatedSettings.https)
        assertEquals(local.dns.adGodHome, out.updatedSettings.dns.adGodHome)
    }

    @Test
    fun builtinTombstoneDoesNotResurrectOnSecondSyncUntilUserReEnables() {
        val t1 = "2026-12-31T15:00:00.000Z"
        val remote = SyncStateDocument(
            revision = 2,
            updatedAt = t1,
            updatedBy = "desktop-1",
            sourceApp = "desktop",
            sections = SyncSections(
                subscriptions = SyncSubscriptionSection(
                    items = mapOf(
                        "builtin://starter_filters.txt" to SyncItem(
                            value = SyncSubscriptionValue(
                                id = "builtin-starter",
                                name = "Built-in Starter",
                                url = "builtin://starter_filters.txt",
                                category = FilterCategory.ADS,
                                enabled = false
                            ),
                            updatedAt = t1,
                            updatedBy = "desktop-1",
                            deleted = true
                        )
                    )
                ),
                dnsFilters = SyncDnsFilterSection(
                    items = mapOf(
                        "builtin://starter_dns_filters.txt" to SyncItem(
                            value = SyncDnsFilterValue(
                                id = "builtin-dns",
                                name = "Built-in DNS",
                                url = "builtin://starter_dns_filters.txt",
                                enabled = false
                            ),
                            updatedAt = t1,
                            updatedBy = "desktop-1",
                            deleted = true
                        )
                    )
                )
            )
        )

        val local = AppSettings(
            adBlocker = AdBlockerSettings(
                subscriptions = listOf(
                    FilterSubscription(id = "builtin-starter", name = "Built-in Starter", url = "builtin://starter_filters.txt", enabled = true, builtin = true)
                )
            ),
            dns = DnsSettings(
                dnsFilters = listOf(
                    DnsFilterList(id = "builtin-dns", name = "Built-in DNS", url = "builtin://starter_dns_filters.txt", enabled = true, builtin = true)
                )
            )
        )

        // Sync #1: both builtins downgrade to enabled=false while keeping remote tombstones
        val sync1 = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:00:00.000Z")
        )
        assertFalse(sync1.updatedSettings.adBlocker.subscriptions.single().enabled)
        assertFalse(sync1.updatedSettings.dns.dnsFilters.single().enabled)
        assertTrue(sync1.mergedDocument.sections.subscriptions.items["builtin://starter_filters.txt"]!!.deleted)
        assertTrue(sync1.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]!!.deleted)

        // Sync #2 (no user action): MUST keep tombstones and skip PUT
        val sync2 = WebDavSyncEngine.computeSync(
            localSettings = sync1.updatedSettings,
            baseline = sync1.mergedDocument,
            remote = sync1.mergedDocument,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:05:00.000Z"),
            baselineScope = WebDavSyncScope()
        )
        assertTrue("Built-in ad subscription tombstone must NOT resurrect on Sync #2", sync2.mergedDocument.sections.subscriptions.items["builtin://starter_filters.txt"]!!.deleted)
        assertTrue("Built-in DNS filter tombstone must NOT resurrect on Sync #2", sync2.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]!!.deleted)
        assertFalse("Sync #2 with no user changes must skip PUT", sync2.shouldUpload)

        // Sync #3 (user explicitly re-enables both builtins): tombstones revive cleanly and upload
        val reEnabled = sync2.updatedSettings.copy(
            adBlocker = sync2.updatedSettings.adBlocker.copy(
                subscriptions = sync2.updatedSettings.adBlocker.subscriptions.map { it.copy(enabled = true) }
            ),
            dns = sync2.updatedSettings.dns.copy(
                dnsFilters = sync2.updatedSettings.dns.dnsFilters.map { it.copy(enabled = true) }
            )
        )
        val sync3 = WebDavSyncEngine.computeSync(
            localSettings = reEnabled,
            baseline = sync2.mergedDocument,
            remote = sync2.mergedDocument,
            scope = WebDavSyncScope(),
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:10:00.000Z"),
            baselineScope = WebDavSyncScope()
        )
        assertFalse(sync3.mergedDocument.sections.subscriptions.items["builtin://starter_filters.txt"]!!.deleted)
        assertTrue(sync3.mergedDocument.sections.subscriptions.items["builtin://starter_filters.txt"]!!.value.enabled)
        assertFalse(sync3.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]!!.deleted)
        assertTrue(sync3.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]!!.value.enabled)
        assertTrue(sync3.shouldUpload)
    }

    @Test
    fun enablingPreviouslyUncheckedDnsUpstreamsPullsRemoteWithoutSpuriousTombstones() {
        val tRemote = "2026-12-31T15:00:00.000Z"
        val remote = SyncStateDocument(
            revision = 3,
            updatedAt = tRemote,
            updatedBy = "desktop-1",
            sourceApp = "desktop",
            sections = SyncSections(
                dnsUpstreams = SyncDnsUpstreamSection(
                    items = mapOf(
                        "dot|tls://dns.quad9.net:853" to SyncItem(
                            value = SyncDnsUpstreamValue(
                                id = "quad9-dot",
                                name = "Quad9 DoT",
                                protocol = DnsProtocol.DOT,
                                endpoint = "tls://dns.quad9.net:853",
                                bootstrapIp = "9.9.9.9"
                            ),
                            updatedAt = tRemote,
                            updatedBy = "desktop-1",
                            deleted = false
                        )
                    )
                )
            )
        )
        val local = AppSettings(
            dns = DnsSettings(
                servers = listOf(
                    DnsServerPreset(id = "local-ali", name = "AliDNS", protocol = DnsProtocol.DOH, endpoint = "https://dns.alidns.com/dns-query")
                )
            )
        )

        // Sync #1 with dnsUpstreams=false: remote stays intact, masked baseline drops dnsUpstreams
        val scopeOff = WebDavSyncScope(dnsUpstreams = false)
        val sync1 = WebDavSyncEngine.computeSync(
            localSettings = local,
            baseline = null,
            remote = remote,
            scope = scopeOff,
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:00:00.000Z")
        )
        assertTrue(sync1.mergedDocument.sections.dnsUpstreams.items.containsKey("dot|tls://dns.quad9.net:853"))
        val savedBaseline = WebDavSyncEngine.maskBaselineForScope(sync1.mergedDocument, scopeOff)
        assertTrue("Masked baseline must NOT retain unchecked dnsUpstreams", savedBaseline.sections.dnsUpstreams.items.isEmpty())

        // Sync #2 after enabling dnsUpstreams=true (both via masked baseline AND via baselineScope=scopeOff)
        val scopeOn = WebDavSyncScope(dnsUpstreams = true)
        val sync2Masked = WebDavSyncEngine.computeSync(
            localSettings = sync1.updatedSettings,
            baseline = savedBaseline,
            remote = sync1.mergedDocument,
            scope = scopeOn,
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:05:00.000Z"),
            baselineScope = scopeOff
        )
        val quad9Masked = sync2Masked.mergedDocument.sections.dnsUpstreams.items["dot|tls://dns.quad9.net:853"]!!
        assertFalse("Remote upstream must NOT be tombstoned when enabling dnsUpstreams", quad9Masked.deleted)
        assertTrue(sync2Masked.updatedSettings.dns.servers.any { it.endpoint == "tls://dns.quad9.net:853" })
        assertTrue(sync2Masked.updatedSettings.dns.servers.any { it.id == "local-ali" })

        // Even with an unmasked legacy baseline doc, passing baselineScope=scopeOff prevents spurious tombstones
        val sync2Unmasked = WebDavSyncEngine.computeSync(
            localSettings = sync1.updatedSettings,
            baseline = sync1.mergedDocument,
            remote = sync1.mergedDocument,
            scope = scopeOn,
            deviceId = "android-1",
            now = Instant.parse("2026-12-31T16:05:00.000Z"),
            baselineScope = scopeOff
        )
        assertFalse(sync2Unmasked.mergedDocument.sections.dnsUpstreams.items["dot|tls://dns.quad9.net:853"]!!.deleted)
        assertTrue(sync2Unmasked.updatedSettings.dns.servers.any { it.endpoint == "tls://dns.quad9.net:853" })
    }
}
