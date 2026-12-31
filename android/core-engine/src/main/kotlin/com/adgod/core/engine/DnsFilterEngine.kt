package com.adgod.core.engine

import java.util.concurrent.atomic.AtomicReference

data class DnsMatchResult(
    val blocked: Boolean,
    val rule: String,
    val filterList: String
)

interface DnsFilterEngine {
    fun checkDomain(domain: String): DnsMatchResult?
    fun reload(sources: List<Pair<String, String>>, userRules: List<String>): Int
    fun ruleCount(): Int
}

private class CompiledDnsSnapshot(
    val blocked: Map<String, String> = emptyMap(),
    val importantBlocked: Map<String, String> = emptyMap(),
    val allowed: Map<String, String> = emptyMap(),
    val regexBlocked: List<Triple<Regex, String, String>> = emptyList(),
    val regexAllowed: List<Triple<Regex, String, String>> = emptyList(),
    val totalRules: Int = 0
)

/**
 * Matches AdGuard DNS filter syntax: ||domain^, @@||domain^, 0.0.0.0 domain, /regex/, $important.
 * Aligned with src-tauri/src/dns/filter.rs.
 */
class KotlinDnsFilterEngine : DnsFilterEngine {
    private val snapshotRef = AtomicReference(CompiledDnsSnapshot())

    override fun ruleCount(): Int = snapshotRef.get().totalRules

    override fun reload(sources: List<Pair<String, String>>, userRules: List<String>): Int {
        val blocked = HashMap<String, String>()
        val importantBlocked = HashMap<String, String>()
        val allowed = HashMap<String, String>()
        val regexBlocked = ArrayList<Triple<Regex, String, String>>()
        val regexAllowed = ArrayList<Triple<Regex, String, String>>()
        var count = 0

        fun findClosingRegexSlash(s: String, startIdx: Int): Int {
            var i = startIdx
            var inCharClass = false
            while (i < s.length) {
                val ch = s[i]
                if (ch == '\\') {
                    i += 2
                    continue
                }
                if (ch == '[') {
                    inCharClass = true
                } else if (ch == ']') {
                    inCharClass = false
                } else if (ch == '/' && !inCharClass) {
                    if (i == s.lastIndex || s[i + 1] == '$') return i
                }
                i++
            }
            return -1
        }

        fun parseDnsOptions(optionsPart: String): Pair<Boolean, Boolean> {
            // Returns (supported, important)
            if (optionsPart.isBlank()) return true to false
            var important = false
            for (optRaw in optionsPart.split(',')) {
                val opt = optRaw.trim().lowercase()
                if (opt.isEmpty()) continue
                if (opt == "important") {
                    important = true
                } else {
                    return false to false
                }
            }
            return true to important
        }

        fun isValidDnsDomain(domain: String): Boolean =
            domain.contains('.') &&
                !domain.contains(' ') &&
                !domain.contains('/') &&
                !domain.contains('?') &&
                !domain.contains('*') &&
                !domain.contains(':')

        fun parseLine(line: String, listName: String) {
            val trimmed = line.trim()
            if (trimmed.isEmpty() || trimmed.startsWith('!') || trimmed.startsWith('#')) return
            if (trimmed.contains("$?#") || trimmed.contains("#?#") ||
                trimmed.contains("#%#") || trimmed.contains("#$#")
            ) {
                return
            }

            // Handle regex rules before splitting '$' options so regex end anchor '$' is preserved
            val isRegexCandidate = (trimmed.startsWith("/") || trimmed.startsWith("@@/"))
            val important: Boolean
            val body: String
            if (isRegexCandidate) {
                val startIdx = if (trimmed.startsWith("@@/")) 3 else 1
                val closingSlash = findClosingRegexSlash(trimmed, startIdx)
                if (closingSlash < startIdx) return
                val trailing = trimmed.substring(closingSlash + 1).trim()
                if (trailing.isNotEmpty()) {
                    if (!trailing.startsWith('$')) return
                    val (supported, imp) = parseDnsOptions(trailing.substring(1))
                    if (!supported) return
                    important = imp
                } else {
                    important = false
                }
                body = trimmed.substring(0, closingSlash + 1).trim()
            } else {
                val dollarIdx = trimmed.indexOf('$')
                if (dollarIdx >= 0) {
                    val (supported, imp) = parseDnsOptions(trimmed.substring(dollarIdx + 1))
                    if (!supported) return
                    important = imp
                    body = trimmed.substring(0, dollarIdx).trim()
                } else {
                    important = false
                    body = trimmed
                }
            }
            if (body.isEmpty()) return

            when {
                body.startsWith("@@/") && body.endsWith("/") && body.length > 4 -> {
                    val expr = body.substring(3, body.lastIndex)
                    runCatching { Regex(expr, RegexOption.IGNORE_CASE) }.getOrNull()?.let {
                        regexAllowed.add(Triple(it, trimmed, listName))
                        count++
                    }
                }
                body.startsWith("/") && body.endsWith("/") && body.length > 2 -> {
                    val expr = body.substring(1, body.lastIndex)
                    runCatching { Regex(expr, RegexOption.IGNORE_CASE) }.getOrNull()?.let {
                        regexBlocked.add(Triple(it, trimmed, listName))
                        count++
                    }
                }
                body.startsWith("@@||") -> {
                    val domain = body.substring(4).substringBefore('^').trim().trimEnd('.').lowercase()
                    if (isValidDnsDomain(domain)) {
                        allowed[domain] = listName
                        count++
                    }
                }
                body.startsWith("||") -> {
                    val domain = body.substring(2).substringBefore('^').trim().trimEnd('.').lowercase()
                    if (isValidDnsDomain(domain)) {
                        if (important) importantBlocked[domain] = listName else blocked[domain] = listName
                        count++
                    }
                }
                body.startsWith("0.0.0.0 ") || body.startsWith("127.0.0.1 ") -> {
                    val domain = body.substringAfter(' ').trim().split(Regex("\\s+")).firstOrNull()
                        ?.trimEnd('.')?.lowercase().orEmpty()
                    if (isValidDnsDomain(domain) && domain != "localhost") {
                        blocked[domain] = listName
                        count++
                    }
                }
                else -> {
                    val plain = body.trimEnd('^', '.').lowercase()
                    if (isValidDnsDomain(plain)) {
                        if (important) importantBlocked[plain] = listName else blocked[plain] = listName
                        count++
                    }
                }
            }
        }

        for ((listName, content) in sources) {
            for (line in content.lineSequence()) {
                parseLine(line, listName)
            }
        }
        for (rule in userRules) {
            parseLine(rule, "DNS User Rules")
        }

        snapshotRef.set(
            CompiledDnsSnapshot(
                blocked = blocked,
                importantBlocked = importantBlocked,
                allowed = allowed,
                regexBlocked = regexBlocked,
                regexAllowed = regexAllowed,
                totalRules = count
            )
        )
        return count
    }

    override fun checkDomain(domain: String): DnsMatchResult? {
        val clean = DomainUtils.normalizeHost(domain)
        if (clean.isEmpty()) return null
        val snap = snapshotRef.get()

        // 1. $important blocks override allow exceptions
        matchSuffix(clean, snap.importantBlocked)?.let { (matched, listName) ->
            return DnsMatchResult(blocked = true, rule = "||$matched^\$important", filterList = listName)
        }

        // 2. Allowlist exceptions
        if (matchSuffix(clean, snap.allowed) != null) return null
        if (snap.regexAllowed.any { it.first.containsMatchIn(clean) }) return null

        // 3. Normal suffix block rules
        matchSuffix(clean, snap.blocked)?.let { (matched, listName) ->
            return DnsMatchResult(blocked = true, rule = "||$matched^", filterList = listName)
        }

        // 4. Regex block rules
        snap.regexBlocked.firstOrNull { it.first.containsMatchIn(clean) }?.let { (_, raw, listName) ->
            return DnsMatchResult(blocked = true, rule = raw, filterList = listName)
        }

        return null
    }

    private fun matchSuffix(domain: String, map: Map<String, String>): Pair<String, String>? {
        var cur = domain
        while (true) {
            map[cur]?.let { return cur to it }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }
        return null
    }
}
