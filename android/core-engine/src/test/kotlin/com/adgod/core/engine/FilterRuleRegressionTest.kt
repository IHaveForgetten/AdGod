package com.adgod.core.engine

import com.adgod.core.model.FilterCategory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FilterRuleRegressionTest {
    @Test
    fun unsupportedModifiersAndExtendedCssAreSkippedCompletely() {
        val skippedRules = listOf(
            "/.*/\$permissions=join-ad-interest-group=(),document",
            "@@/.*/\$permissions=autoplay=()",
            "||qq.com^\$popup",
            "||qq.com^\$cookie=x",
            "||qq.com^\$csp=default-src 'none'",
            "||qq.com^\$badfilter",
            "||qq.com^\$stealth=referrer",
            "||qq.com^\$denyallow=ok.qq.com",
            "||qq.com^\$replace=/foo/bar/",
            "||qq.com^\$ping",
            "||qq.com^\$websocket",
            "||qq.com^\$elemhide",
            "||qq.com^\$generichide",
            "||qq.com^\$app=com.tencent.mobileqq",
            "||qq.com^\$method=post",
            "\$?#.list_ads",
            "example.com\$?#.ad-item"
        )
        for (rule in skippedRules) {
            val parsed = FilterRuleParser.parseLine(rule, "TestList", FilterCategory.ADS)
            assertNull("Expected unsupported rule to be skipped: $rule", parsed)
        }

        val pureRule = FilterRuleParser.parseLine("||gdt.qq.com^", "TestList", FilterCategory.ADS) as ParsedRule.Network
        assertTrue(pureRule.rule.isPureDomainRule)
        assertFalse(pureRule.rule.isRegexRule)
        assertNull(pureRule.rule.regex)

        val pathRule = FilterRuleParser.parseLine("||qq.com/stdlog", "TestList", FilterCategory.PRIVACY) as ParsedRule.Network
        assertFalse(pathRule.rule.isPureDomainRule)
        assertNotNull(pathRule.rule.regex)

        val queryRule = FilterRuleParser.parseLine("||3g.qq.com/lview?", "TestList", FilterCategory.ADS) as ParsedRule.Network
        assertFalse(queryRule.rule.isPureDomainRule)
        assertNotNull(queryRule.rule.regex)

        val removeParamRule = FilterRuleParser.parseLine("||qq.com^\$removeparam=utm_source", "TestList", FilterCategory.PRIVACY) as ParsedRule.Network
        assertFalse(removeParamRule.rule.isPureDomainRule)
        assertEquals("utm_source", removeParamRule.rule.removeParam)

        val redirectRule = FilterRuleParser.parseLine("||qq.com^\$redirect=noopjs", "TestList", FilterCategory.ADS) as ParsedRule.Network
        assertFalse(redirectRule.rule.isPureDomainRule)
    }

    @Test
    fun realAdGuardPoisonRulesNeverKillQqDomainsOrRawIps() {
        val poisonFilter = """
            /.*/${'$'}permissions=join-ad-interest-group=(),document
            ||qq.com/stdlog
            ||3g.qq.com/lview?
            ||qpic.cn/qqgameedu/0/banner.png
            ||gtimg.com/adxcdn/
            ||myqcloud.com/ad/
            ||qq.com^${'$'}popup
            ||qq.com^${'$'}cookie=x
            ||qq.com^${'$'}csp=default-src
            ||qq.com^${'$'}badfilter
            ||qq.com^${'$'}stealth=referrer
            ||qq.com^${'$'}removeparam=utm_source
            ${'$'}?#.list_ads
            ||gdt.qq.com^
        """.trimIndent()

        val engine = KotlinAdBlockEngine()
        engine.reload(
            sources = listOf(FilterSource("poison", "Poison Regression", FilterCategory.ADS, poisonFilter)),
            userRules = emptyList(),
            allowlist = emptyList(),
            allowlistInverted = false
        )

        // Pure domain checks (used by TLS SNI) must NOT be tripped by path rules, regex/permissions rules, or raw IPs
        for (safeTarget in listOf(
            "msfwifi.3g.qq.com",
            "qpic.cn",
            "gtimg.com",
            "myqcloud.com",
            "183.47.101.201",
            "example.com",
            "qq.com",
            "3g.qq.com"
        )) {
            assertFalse("Expected checkDomain($safeTarget) to NOT block", engine.checkDomain(safeTarget).shouldBlock)
        }

        // Legitimate pure-domain ad rule and path rules MUST still block accurately
        assertTrue(engine.checkDomain("gdt.qq.com").shouldBlock)
        assertTrue(engine.checkDomain("sub.gdt.qq.com").shouldBlock)
        assertTrue(engine.checkRequest("https://qq.com/stdlog", null, "xmlhttprequest").shouldBlock)
        assertTrue(engine.checkRequest("https://3g.qq.com/lview?id=123", null, "document").shouldBlock)
        assertTrue(engine.checkRequest("https://qpic.cn/qqgameedu/0/banner.png", null, "image").shouldBlock)
        assertTrue(engine.checkRequest("https://gtimg.com/adxcdn/a.js", null, "script").shouldBlock)
        assertTrue(engine.checkRequest("https://myqcloud.com/ad/slot1", null, "image").shouldBlock)

        // Benign paths on the same domains must pass cleanly
        assertFalse(engine.checkRequest("https://qq.com/index.html", null, "document").shouldBlock)
        assertFalse(engine.checkRequest("https://msfwifi.3g.qq.com/connect", null, "other").shouldBlock)
        assertFalse(engine.checkRequest("https://qpic.cn/avatar/123.png", null, "image").shouldBlock)
    }

    @Test
    fun dnsFilterEngineSkipsUnsupportedModifiersAndPathRules() {
        val engine = KotlinDnsFilterEngine()
        engine.reload(
            sources = listOf(
                "Poison DNS" to """
                    ||qq.com^${'$'}badfilter
                    ||qpic.cn^${'$'}denyallow=safe.qpic.cn
                    ||gtimg.com^${'$'}dnsrewrite=NOERROR;A;127.0.0.1
                    ||myqcloud.com^${'$'}client=192.168.1.1
                    ||3g.qq.com^${'$'}ctag=device_pc
                    ||qq.com/stdlog
                    /^.*qq\.com.*$/${'$'}badfilter
                    ${'$'}?#.list_ads
                    ||gdt.qq.com^
                    ||forced.example^${'$'}important
                    @@||forced.example^
                """.trimIndent()
            ),
            userRules = emptyList()
        )

        assertNull(engine.checkDomain("qq.com"))
        assertNull(engine.checkDomain("qpic.cn"))
        assertNull(engine.checkDomain("gtimg.com"))
        assertNull(engine.checkDomain("myqcloud.com"))
        assertNull(engine.checkDomain("3g.qq.com"))
        assertEquals("||gdt.qq.com^", engine.checkDomain("gdt.qq.com")?.rule)
        assertTrue(engine.checkDomain("forced.example")?.blocked == true)
    }

    @Test
    fun builtinExclusionsProtectNativeImEndpoints() {
        assertTrue(BuiltinExclusions.isHostHttpsExcluded("msfwifi.3g.qq.com", emptyList(), useBuiltin = true))
        assertTrue(BuiltinExclusions.isHostHttpsExcluded("msfxg.3g.qq.com", emptyList(), useBuiltin = true))
        assertTrue(BuiltinExclusions.isHostHttpsExcluded("szlong.weixin.qq.com", emptyList(), useBuiltin = true))
        assertTrue(BuiltinExclusions.isHostHttpsExcluded("short.wechat.com", emptyList(), useBuiltin = true))
    }
}
