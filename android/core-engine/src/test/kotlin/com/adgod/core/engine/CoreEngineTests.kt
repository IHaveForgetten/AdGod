package com.adgod.core.engine

import com.adgod.core.model.FilterCategory
import com.adgod.core.model.StealthSettings
import com.adgod.core.model.UserRuleEntry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class CoreEngineTests {
    private fun repoAsset(name: String): String {
        val candidates = listOf(
            File("../../src-tauri/assets/$name"),
            File("../src-tauri/assets/$name"),
            File("e:/WorkSpace/AdGod/src-tauri/assets/$name")
        )
        return candidates.first { it.isFile }.readText()
    }

    @Test
    fun adBlockEngineHandlesRulesExceptionsModifiersAndStarterAssets() {
        val engine = KotlinAdBlockEngine()
        val starter = repoAsset("starter_filters.txt")
        val count = engine.reload(
            sources = listOf(
                FilterSource("builtin", "Starter", FilterCategory.ADS, starter),
                FilterSource(
                    "custom-test",
                    "Privacy Test",
                    FilterCategory.PRIVACY,
                    """
                    ||tracker-only.example^${'$'}third-party
                    ||script-ad.example/ad.js${'$'}script
                    ||important-ad.example^${'$'}important
                    @@||important-ad.example^
                    ||allowed-sub.example^
                    @@||allowed-sub.example^
                    ||redirect-test.example/ad.js${'$'}redirect=noopjs
                    ||param-test.example^${'$'}removeparam=track_id
                    example.com##.banner-ad
                    example.com#@#.keep-me
                    """.trimIndent()
                )
            ),
            userRules = listOf(
                UserRuleEntry(id = "u1", rule = "||user-blocked.example^", enabled = true),
                UserRuleEntry(id = "u2", rule = "||user-disabled.example^", enabled = false)
            ),
            allowlist = listOf("trusted.example"),
            allowlistInverted = false
        )
        assertTrue(count > 50)

        // Starter asset domain match
        val dc = engine.checkRequest("https://pubads.g.doubleclick.net/gampad/ads", "https://news.example/", "xmlhttprequest")
        assertTrue(dc.shouldBlock)
        assertNotNull(dc.rule)

        // Third-party check
        assertTrue(engine.checkRequest("https://tracker-only.example/p", "https://site.example/", "script").shouldBlock)
        assertFalse(engine.checkRequest("https://tracker-only.example/p", "https://tracker-only.example/", "script").shouldBlock)

        // Resource type check
        assertTrue(engine.checkRequest("https://script-ad.example/ad.js", "https://site.example/", "script").shouldBlock)
        assertFalse(engine.checkRequest("https://script-ad.example/ad.js", "https://site.example/", "image").shouldBlock)

        // $important overrides @@ exception
        assertTrue(engine.checkRequest("https://important-ad.example/x", "https://site.example/", "other").shouldBlock)

        // Normal @@ exception works
        val allowedSub = engine.checkRequest("https://allowed-sub.example/x", "https://site.example/", "other")
        assertTrue(allowedSub.matched)
        assertTrue(allowedSub.exception)
        assertFalse(allowedSub.shouldBlock)

        // Redirect & removeparam
        assertEquals("noopjs", engine.checkRequest("https://redirect-test.example/ad.js", "https://site.example/", "script").redirectResource)
        val rp = engine.checkRequest("https://param-test.example/page?track_id=123", "https://site.example/", "document")
        assertTrue(rp.removeParams.contains("track_id"))
        assertFalse(rp.shouldBlock)

        // User rules & allowlist
        assertTrue(engine.checkDomain("user-blocked.example").shouldBlock)
        assertFalse(engine.checkDomain("user-disabled.example").shouldBlock)
        assertTrue(engine.checkRequest("https://doubleclick.net/ad", "https://trusted.example/", "script").exception)

        // Cosmetic selectors
        val selectors = engine.cosmeticSelectorsFor("example.com")
        assertTrue(selectors.contains(".banner-ad"))
        assertFalse(selectors.contains(".keep-me"))
    }

    @Test
    fun adBlockEngineSupportsInvertedAllowlist() {
        val engine = KotlinAdBlockEngine()
        engine.reload(
            sources = listOf(FilterSource("b", "Base", FilterCategory.ADS, "||ads.example^")),
            userRules = emptyList(),
            allowlist = listOf("only-filter-me.example"),
            allowlistInverted = true
        )
        assertTrue(engine.checkRequest("https://ads.example/a", "https://only-filter-me.example/", "script").shouldBlock)
        assertTrue(engine.checkRequest("https://ads.example/a", "https://other.example/", "script").exception)
    }

    @Test
    fun dnsFilterEngineMatchesSuffixHostsExceptionsRegexAndStarterAsset() {
        val engine = KotlinDnsFilterEngine()
        val starterDns = repoAsset("starter_dns_filters.txt")
        val count = engine.reload(
            sources = listOf("Starter DNS" to starterDns),
            userRules = listOf(
                "@@||safe.doubleclick.net^",
                "0.0.0.0 evil-ads.example",
                "/^ad-[0-9]+\\.example$/",
                "||forced.doubleclick.net^\$important",
                "@@||forced.doubleclick.net^"
            )
        )
        assertTrue(count > 50)
        assertEquals("||doubleclick.net^", engine.checkDomain("sub.doubleclick.net")?.rule)
        assertNull(engine.checkDomain("safe.doubleclick.net"))
        assertEquals("||evil-ads.example^", engine.checkDomain("evil-ads.example")?.rule)
        assertTrue(engine.checkDomain("ad-42.example")?.blocked == true)
        assertTrue(engine.checkDomain("forced.doubleclick.net")?.blocked == true)
        assertNull(engine.checkDomain("kotlinlang.org"))
    }

    @Test
    fun browsingSecurityMatchesThreatsAndHonorsTempBypass() {
        var now = 1_000_000L
        val engine = BrowsingSecurityEngine(clockMs = { now })
        val count = engine.reload(repoAsset("starter_threats.txt"))
        assertTrue(count >= 15)

        assertNotNull(engine.checkUrl("https://malware.wicar.org/x", "malware.wicar.org"))
        assertNotNull(engine.checkUrl("https://amtso.org/security-features-check-phishing", "amtso.org"))
        assertNull(engine.checkUrl("https://amtso.org/other", "amtso.org"))

        engine.addTempBypass("malware.wicar.org", ttlMs = 15 * 60_000L)
        assertNull(engine.checkUrl("https://malware.wicar.org/x", "malware.wicar.org"))
        assertEquals(1, engine.listTempBypasses().size)

        now += 15 * 60_000L + 1
        assertNotNull(engine.checkUrl("https://malware.wicar.org/x", "malware.wicar.org"))
        assertTrue(engine.listTempBypasses().isEmpty())
    }

    @Test
    fun stealthEngineStripsParamsTrimsRefererAndControlsThirdPartyCookies() {
        val cfg = StealthSettings()
        val outcome = StealthEngine.applyRequestStealth(
            fullUrl = "https://tracker.other.com/page?id=1&utm_source=fb&fbclid=abc",
            headers = listOf(
                "Referer" to "https://www.google.com/search?q=secret",
                "X-Client-Data" to "xyz",
                "Cookie" to "sid=123"
            ),
            reqHost = "tracker.other.com",
            sourceHost = "news.example.com",
            cfg = cfg
        )
        assertEquals("https://tracker.other.com/page?id=1", outcome.updatedUrl)
        assertTrue(outcome.updatedHeaders.any { it.first == "DNT" && it.second == "1" })
        assertTrue(outcome.updatedHeaders.any { it.first == "Sec-GPC" && it.second == "1" })
        assertFalse(outcome.updatedHeaders.any { it.first.equals("Referer", ignoreCase = true) })
        assertFalse(outcome.updatedHeaders.any { it.first.equals("X-Client-Data", ignoreCase = true) })
        assertFalse(outcome.updatedHeaders.any { it.first.equals("Cookie", ignoreCase = true) })

        val refTrim = StealthEngine.applyRequestStealth(
            fullUrl = "https://cdn.other.com/a.js",
            headers = listOf("Referer" to "https://blog.example.com/private/path?k=v"),
            reqHost = "cdn.other.com",
            sourceHost = "blog.example.com",
            cfg = cfg.copy(hideSearchQueries = false)
        )
        assertEquals(
            "https://blog.example.com/",
            refTrim.updatedHeaders.first { it.first == "Referer" }.second
        )

        val respHeaders = mutableListOf("Set-Cookie" to "a=1; Max-Age=86400; Path=/")
        val actions = StealthEngine.applyResponseStealth(respHeaders, "ads.other.com", "news.example.com", cfg.copy(thirdPartyCookieTtlMinutes = 10))
        assertTrue(actions.isNotEmpty())
        assertTrue(respHeaders.first().second.contains("Max-Age=600"))
    }
}
