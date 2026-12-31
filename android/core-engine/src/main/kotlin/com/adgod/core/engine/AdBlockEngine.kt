package com.adgod.core.engine

import com.adgod.core.model.CompanyDb
import com.adgod.core.model.FilterCategory
import com.adgod.core.model.UserRuleEntry
import java.util.concurrent.atomic.AtomicReference

/**
 * Pluggable SPI for AdGod's ad/tracker filtering core.
 * Pure Kotlin implementation is used today; a Rust UniFFI engine can drop in behind this interface later.
 */
interface AdBlockEngine {
    fun checkRequest(url: String, sourceUrl: String? = null, requestType: String = "other"): MatchResult
    fun checkDomain(domain: String): MatchResult
    fun cosmeticSelectorsFor(domain: String): List<String>
    fun reload(
        sources: List<FilterSource>,
        userRules: List<UserRuleEntry>,
        allowlist: List<String>,
        allowlistInverted: Boolean
    ): Int
    fun ruleCount(): Int
}

private class CompiledFilterSnapshot(
    val allowlist: List<String> = emptyList(),
    val allowlistInverted: Boolean = false,
    val domainBlockMap: Map<String, List<NetworkRule>> = emptyMap(),
    val domainAllowMap: Map<String, List<NetworkRule>> = emptyMap(),
    val tokenBlockIndex: Map<String, List<NetworkRule>> = emptyMap(),
    val tokenAllowIndex: Map<String, List<NetworkRule>> = emptyMap(),
    val genericBlockRules: List<NetworkRule> = emptyList(),
    val genericAllowRules: List<NetworkRule> = emptyList(),
    val genericCosmetic: List<String> = emptyList(),
    val domainCosmetic: Map<String, List<CosmeticRule>> = emptyMap(),
    val cosmeticExceptions: Map<String, Set<String>> = emptyMap(),
    val totalRules: Int = 0
)

class KotlinAdBlockEngine : AdBlockEngine {
    private val snapshotRef = AtomicReference(CompiledFilterSnapshot())

    override fun ruleCount(): Int = snapshotRef.get().totalRules

    override fun reload(
        sources: List<FilterSource>,
        userRules: List<UserRuleEntry>,
        allowlist: List<String>,
        allowlistInverted: Boolean
    ): Int {
        val domainBlock = HashMap<String, MutableList<NetworkRule>>()
        val domainAllow = HashMap<String, MutableList<NetworkRule>>()
        val tokenBlock = HashMap<String, MutableList<NetworkRule>>()
        val tokenAllow = HashMap<String, MutableList<NetworkRule>>()
        val genericBlock = ArrayList<NetworkRule>()
        val genericAllow = ArrayList<NetworkRule>()
        val genericCosmetic = ArrayList<String>()
        val domainCosmetic = HashMap<String, MutableList<CosmeticRule>>()
        val cosmeticExc = HashMap<String, MutableSet<String>>()
        var count = 0

        fun addParsed(parsed: ParsedRule) {
            count++
            when (parsed) {
                is ParsedRule.Network -> {
                    val rule = parsed.rule
                    if (rule.anchoredDomain != null) {
                        val map = if (rule.exception) domainAllow else domainBlock
                        map.getOrPut(rule.anchoredDomain) { ArrayList(2) }.add(rule)
                    } else if (rule.tokens.isNotEmpty()) {
                        val indexToken = rule.tokens.maxByOrNull { it.length } ?: rule.tokens.first()
                        val map = if (rule.exception) tokenAllow else tokenBlock
                        map.getOrPut(indexToken) { ArrayList(2) }.add(rule)
                    } else {
                        val list = if (rule.exception) genericAllow else genericBlock
                        list.add(rule)
                    }
                }
                is ParsedRule.Cosmetic -> {
                    val rule = parsed.rule
                    if (rule.exception) {
                        if (rule.includedDomains.isEmpty()) {
                            cosmeticExc.getOrPut("*") { HashSet() }.add(rule.selector)
                        } else {
                            for (d in rule.includedDomains) {
                                cosmeticExc.getOrPut(d) { HashSet() }.add(rule.selector)
                            }
                        }
                    } else if (rule.includedDomains.isEmpty()) {
                        genericCosmetic.add(rule.selector)
                    } else {
                        for (d in rule.includedDomains) {
                            domainCosmetic.getOrPut(d) { ArrayList(2) }.add(rule)
                        }
                    }
                }
            }
        }

        for (source in sources) {
            for (line in source.content.lineSequence()) {
                FilterRuleParser.parseLine(line, source.name, source.category)?.let(::addParsed)
            }
        }

        for (entry in userRules) {
            if (!entry.enabled) continue
            FilterRuleParser.parseLine(entry.rule, "User Rules", FilterCategory.CUSTOM)?.let(::addParsed)
        }

        val cleanAllow = allowlist
            .map { DomainUtils.extractHost(it) }
            .filter { it.isNotEmpty() }
            .distinct()

        snapshotRef.set(
            CompiledFilterSnapshot(
                allowlist = cleanAllow,
                allowlistInverted = allowlistInverted,
                domainBlockMap = domainBlock,
                domainAllowMap = domainAllow,
                tokenBlockIndex = tokenBlock,
                tokenAllowIndex = tokenAllow,
                genericBlockRules = genericBlock,
                genericAllowRules = genericAllow,
                genericCosmetic = genericCosmetic,
                domainCosmetic = domainCosmetic,
                cosmeticExceptions = cosmeticExc,
                totalRules = count
            )
        )
        return count
    }

    override fun checkDomain(domain: String): MatchResult {
        val host = DomainUtils.extractHost(domain)
        if (host.isEmpty() || DomainUtils.isIpAddress(host)) return MatchResult.NO_MATCH
        val snap = snapshotRef.get()

        if (isAllowlisted(host, snap)) {
            return MatchResult(
                matched = true,
                exception = true,
                rule = if (snap.allowlistInverted) "@@inverted-allowlist" else "@@allowlist:$host",
                filterList = "Allowlist"
            )
        }

        val blockCandidates = ArrayList<NetworkRule>()
        val allowCandidates = ArrayList<NetworkRule>()
        collectDomainCandidates(host, snap.domainBlockMap, blockCandidates)
        collectDomainCandidates(host, snap.domainAllowMap, allowCandidates)

        var importantBlock: NetworkRule? = null
        var normalBlock: NetworkRule? = null

        for (rule in blockCandidates) {
            if (!rule.isPureDomainRule) continue
            if (rule.important) {
                if (importantBlock == null) importantBlock = rule
            } else if (normalBlock == null) {
                normalBlock = rule
            }
        }

        if (importantBlock != null) {
            return toMatchResult(importantBlock, host, emptyList())
        }

        for (rule in allowCandidates) {
            if (!rule.isPureDomainRule) continue
            return MatchResult(
                matched = true,
                exception = true,
                rule = rule.raw,
                filterList = rule.filterList
            )
        }

        if (normalBlock != null) {
            return toMatchResult(normalBlock, host, emptyList())
        }

        return MatchResult.NO_MATCH
    }

    override fun checkRequest(url: String, sourceUrl: String?, requestType: String): MatchResult {
        val snap = snapshotRef.get()
        val reqHost = DomainUtils.extractHost(url)
        if (reqHost.isEmpty()) return MatchResult.NO_MATCH
        val sourceHost = sourceUrl?.let { DomainUtils.extractHost(it) }?.ifEmpty { null }
        val effectiveHostForAllowlist = sourceHost ?: reqHost

        if (isAllowlisted(effectiveHostForAllowlist, snap)) {
            return MatchResult(
                matched = true,
                exception = true,
                rule = if (snap.allowlistInverted) "@@inverted-allowlist" else "@@allowlist:$effectiveHostForAllowlist",
                filterList = "Allowlist"
            )
        }

        val normalizedUrl = url.lowercase()
        val normalizedType = FilterRuleParser.normalizeType(requestType)
        val is3p = DomainUtils.isThirdParty(reqHost, sourceHost)
        val urlTokens = FilterRuleParser.extractTokens(normalizedUrl)

        val blockCandidates = ArrayList<NetworkRule>()
        val allowCandidates = ArrayList<NetworkRule>()

        collectDomainCandidates(reqHost, snap.domainBlockMap, blockCandidates)
        collectDomainCandidates(reqHost, snap.domainAllowMap, allowCandidates)

        for (token in urlTokens) {
            snap.tokenBlockIndex[token]?.let { blockCandidates.addAll(it) }
            snap.tokenAllowIndex[token]?.let { allowCandidates.addAll(it) }
        }

        blockCandidates.addAll(snap.genericBlockRules)
        allowCandidates.addAll(snap.genericAllowRules)

        val removeParams = ArrayList<String>()
        var importantBlock: NetworkRule? = null
        var normalBlock: NetworkRule? = null

        for (rule in blockCandidates) {
            if (!matchesRule(rule, normalizedUrl, reqHost, sourceHost, normalizedType, is3p)) continue
            if (rule.removeParam != null) {
                removeParams.add(rule.removeParam)
                continue
            }
            if (rule.important) {
                if (importantBlock == null) importantBlock = rule
            } else if (normalBlock == null) {
                normalBlock = rule
            }
        }

        if (importantBlock != null) {
            return toMatchResult(importantBlock, reqHost, emptyList())
        }

        for (rule in allowCandidates) {
            if (rule.removeParam != null) continue
            if (matchesRule(rule, normalizedUrl, reqHost, sourceHost, normalizedType, is3p)) {
                return MatchResult(
                    matched = true,
                    exception = true,
                    rule = rule.raw,
                    filterList = rule.filterList
                )
            }
        }

        if (normalBlock != null) {
            return toMatchResult(normalBlock, reqHost, emptyList())
        }

        if (removeParams.isNotEmpty()) {
            return MatchResult(
                matched = true,
                exception = false,
                rule = "\$removeparam=${removeParams.joinToString(",")}",
                filterList = "AdGod",
                isTracker = true,
                removeParams = removeParams.distinct()
            )
        }

        return MatchResult.NO_MATCH
    }

    override fun cosmeticSelectorsFor(domain: String): List<String> {
        val snap = snapshotRef.get()
        val host = DomainUtils.extractHost(domain)
        if (host.isEmpty() || isAllowlisted(host, snap)) return emptyList()

        val excluded = HashSet<String>()
        snap.cosmeticExceptions["*"]?.let { excluded.addAll(it) }
        var cur = host
        while (true) {
            snap.cosmeticExceptions[cur]?.let { excluded.addAll(it) }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }

        val selectors = LinkedHashSet<String>()
        for (sel in snap.genericCosmetic) {
            if (sel !in excluded) selectors.add(sel)
        }
        cur = host
        while (true) {
            snap.domainCosmetic[cur]?.forEach { rule ->
                if (rule.excludedDomains.none { DomainUtils.matchesDomainSuffix(host, it) } && rule.selector !in excluded) {
                    selectors.add(rule.selector)
                }
            }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }
        return selectors.toList()
    }

    private fun toMatchResult(rule: NetworkRule, reqHost: String, removeParams: List<String>): MatchResult {
        val company = CompanyDb.lookupCompany(reqHost)
        val isTracker = rule.filterCategory == FilterCategory.PRIVACY ||
            company.category == "Analytics" ||
            company.category == "Telemetry"
        return MatchResult(
            matched = true,
            exception = false,
            rule = rule.raw,
            filterList = rule.filterList,
            isTracker = isTracker,
            redirectResource = rule.redirectResource,
            removeParams = removeParams
        )
    }

    private fun isAllowlisted(host: String, snap: CompiledFilterSnapshot): Boolean {
        val matched = snap.allowlist.any { DomainUtils.matchesDomainSuffix(host, it) }
        return if (snap.allowlistInverted) !matched else matched
    }

    private fun collectDomainCandidates(
        host: String,
        map: Map<String, List<NetworkRule>>,
        out: MutableList<NetworkRule>
    ) {
        var cur = host
        while (true) {
            map[cur]?.let { out.addAll(it) }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }
    }

    private fun matchesRule(
        rule: NetworkRule,
        normalizedUrl: String,
        reqHost: String,
        sourceHost: String?,
        requestType: String,
        isThirdParty: Boolean
    ): Boolean {
        // Third-party option
        if (rule.thirdParty != null) {
            if (rule.thirdParty && !isThirdParty) return false
            if (!rule.thirdParty && isThirdParty) return false
        }

        // Resource type option
        if (rule.includedTypes.isNotEmpty() && requestType !in rule.includedTypes) {
            return false
        }
        if (rule.excludedTypes.isNotEmpty() && requestType in rule.excludedTypes) {
            return false
        }

        // Domain option (checked against sourceHost when available, otherwise reqHost)
        val contextHost = sourceHost ?: reqHost
        if (rule.includedDomains.isNotEmpty() &&
            rule.includedDomains.none { DomainUtils.matchesDomainSuffix(contextHost, it) }
        ) {
            return false
        }
        if (rule.excludedDomains.isNotEmpty() &&
            rule.excludedDomains.any { DomainUtils.matchesDomainSuffix(contextHost, it) }
        ) {
            return false
        }

        // Anchored domain fast-path (only for pure domain pattern without path/port/wildcard)
        if (rule.anchoredDomain != null && rule.regex == null &&
            (rule.pattern == rule.anchoredDomain || rule.pattern == "${rule.anchoredDomain}^")
        ) {
            return DomainUtils.matchesDomainSuffix(reqHost, rule.anchoredDomain)
        }

        // Regex match
        rule.regex?.let { return it.containsMatchIn(normalizedUrl) }

        // Plain substring match
        return if (rule.pattern.isEmpty()) false else normalizedUrl.contains(rule.pattern)
    }
}
