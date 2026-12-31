package com.adgod.core.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CompanyDbTest {
    @Test
    fun matchesExactAndSubdomainAndNormalizesCaseAndTrailingDot() {
        val google = CompanyDb.lookupCompany("PubAds.G.DoubleClick.Net.")
        assertEquals("Google", google.name)
        assertEquals("Advertising", google.category)

        val baidu = CompanyDb.lookupCompany("hm.baidu.com")
        assertEquals("Baidu", baidu.name)
        assertEquals("Analytics", baidu.category)

        val tencent = CompanyDb.lookupCompany("sub.gdt.qq.com")
        assertEquals("Tencent", tencent.name)
        assertEquals("Advertising", tencent.category)

        val bytedance = CompanyDb.lookupCompany("MON.SNSSDK.COM")
        assertEquals("ByteDance", bytedance.name)
        assertEquals("Telemetry", bytedance.category)

        val unknown = CompanyDb.lookupCompany("example.invalid")
        assertEquals("Other / Direct", unknown.name)
        assertEquals("General", unknown.category)
    }

    @Test
    fun longerSuffixTakesPriorityOverParentDomain() {
        val gdt = CompanyDb.lookupCompany("gdt.qq.com")
        assertEquals("Tencent", gdt.name)
        assertEquals("Advertising", gdt.category)

        val qq = CompanyDb.lookupCompany("news.qq.com")
        assertEquals("Tencent", qq.name)
        assertEquals("Social", qq.category)
    }
}

class CrossPlatformConfigTest {
    @Test
    fun schemaV1RoundTripPreservesSharedAndAndroidFieldsAndIgnoresUnknownKeys() {
        val initial = AppSettings(
            adBlocker = AdBlockerSettings(
                userRules = listOf(UserRuleEntry(id = "r1", rule = "||ads.test^", comment = "test")),
                allowlist = listOf("bank.example.com"),
                allowlistInverted = false
            ),
            dns = DnsSettings(
                dnsUserRules = listOf("||telemetry.test^"),
                adGodHome = AdGodHomeConfig(
                    enabled = true,
                    host = "192.168.1.2",
                    dnsProtocol = DnsProtocol.DOT,
                    dotPort = 853
                )
            ),
            appPolicies = listOf(
                ManagedAppPolicy(
                    packageName = "com.example.bank",
                    appName = "Bank",
                    excludeFromVpn = true,
                    filterHttps = false
                )
            ),
            outboundProxy = OutboundProxySettings(
                conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                protocol = OutboundProtocol.SOCKS5,
                host = "192.168.1.10",
                port = 7890
            ),
            https = HttpsSettings(browsersOnly = true, blockQuicForFilteredApps = false)
        )

        val exported = CrossPlatformConfigCodec.exportToSchemaV1(initial, exportedAt = "2026-12-26T12:00:00Z")
        assertTrue(exported.contains("\"schemaVersion\": 1"))
        assertTrue(exported.contains("\"sourceApp\": \"android\""))
        assertTrue(exported.contains("\"android\":"))

        val withUnknownDesktopKey = exported.replaceFirst(
            "\"sourceApp\": \"android\",",
            "\"sourceApp\": \"desktop\", \"desktopOnlyField\": { \"windivert\": true },"
        )
        val imported = CrossPlatformConfigCodec.importFromSchemaV1(withUnknownDesktopKey, AppSettings())

        assertEquals(listOf("||ads.test^"), imported.adBlocker.userRules.map { it.rule })
        assertEquals(listOf("bank.example.com"), imported.adBlocker.allowlist)
        assertEquals(listOf("||telemetry.test^"), imported.dns.dnsUserRules)
        assertTrue(imported.dns.adGodHome.enabled)
        assertEquals("192.168.1.2", imported.dns.adGodHome.host)
        assertEquals(DnsProtocol.DOT, imported.dns.adGodHome.dnsProtocol)
        assertEquals(1, imported.appPolicies.size)
        assertEquals("com.example.bank", imported.appPolicies.first().packageName)
        assertEquals(ProxyConflictMode.VPN_CHAIN_OUTBOUND, imported.outboundProxy.conflictMode)
        assertFalse(imported.https.blockQuicForFilteredApps)
        assertNotNull(imported.dns.activeServer())
        assertEquals("tls://192.168.1.2:853", imported.dns.activeServer().endpoint)
    }

    @Test
    fun blockRateClampsToHundredPercent() {
        val overview = OverviewStats(
            totalRequests = 5,
            adsBlocked = 4,
            trackersBlocked = 3,
            threatsBlocked = 0,
            dnsBlocked = 0
        )
        assertEquals(7, overview.totalBlocked)
        assertEquals(100.0, overview.blockRatePercent, 0.0001)
    }
}
