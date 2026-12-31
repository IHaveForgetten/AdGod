package com.adgod.core.engine

import com.adgod.core.model.FilterCategory

data class FilterSource(
    val id: String,
    val name: String,
    val category: FilterCategory,
    val content: String
)

data class MatchResult(
    val matched: Boolean,
    val exception: Boolean = false,
    val rule: String? = null,
    val filterList: String? = null,
    val isTracker: Boolean = false,
    val redirectResource: String? = null,
    val removeParams: List<String> = emptyList()
) {
    val shouldBlock: Boolean
        get() = matched && !exception && removeParams.isEmpty()

    companion object {
        val NO_MATCH = MatchResult(matched = false)
    }
}

sealed interface ParsedRule {
    data class Network(val rule: NetworkRule) : ParsedRule
    data class Cosmetic(val rule: CosmeticRule) : ParsedRule
}

data class NetworkRule(
    val raw: String,
    val filterList: String,
    val filterCategory: FilterCategory,
    val exception: Boolean,
    val important: Boolean,
    val anchoredDomain: String?,
    val anchoredStart: Boolean,
    val anchoredEnd: Boolean,
    val regex: Regex?,
    val pattern: String,
    val thirdParty: Boolean?,
    val includedDomains: Set<String>,
    val excludedDomains: Set<String>,
    val includedTypes: Set<String>,
    val excludedTypes: Set<String>,
    val redirectResource: String?,
    val removeParam: String?,
    val tokens: List<String>,
    val isRegexRule: Boolean = false,
    val isPureDomainRule: Boolean = false
)

data class CosmeticRule(
    val raw: String,
    val exception: Boolean,
    val includedDomains: Set<String>,
    val excludedDomains: Set<String>,
    val selector: String
)

object RedirectStubs {
    data class StubContent(val contentType: String, val body: ByteArray)

    private val EMPTY_GIF = byteArrayOf(
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80.toByte(),
        0x00, 0x00, 0xFF.toByte(), 0xFF.toByte(), 0xFF.toByte(), 0x00, 0x00, 0x00,
        0x21, 0xF9.toByte(), 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3B
    )

    fun resolve(name: String): StubContent? = when (name.lowercase()) {
        "noopjs", "noop.js", "empty.js" ->
            StubContent("application/javascript; charset=utf-8", "(()=>{})();".toByteArray())
        "noopcss", "noop.css" ->
            StubContent("text/css; charset=utf-8", "".toByteArray())
        "nooptext", "noop.txt", "empty" ->
            StubContent("text/plain; charset=utf-8", "".toByteArray())
        "noopframe", "noop.html" ->
            StubContent("text/html; charset=utf-8", "<!doctype html><html><body></body></html>".toByteArray())
        "1x1.gif", "1x1-transparent.gif" ->
            StubContent("image/gif", EMPTY_GIF)
        "2x2.png", "32x32.png" ->
            StubContent("image/gif", EMPTY_GIF)
        else -> null
    }
}

object DomainUtils {
    private val IPV4_REGEX = Regex("^\\d{1,3}(\\.\\d{1,3}){3}$")

    fun normalizeHost(raw: String): String {
        val trimmed = raw.trim().trimEnd('.').lowercase()
        return if (trimmed.startsWith("[") && trimmed.endsWith("]")) {
            trimmed.substring(1, trimmed.lastIndex)
        } else {
            trimmed
        }
    }

    fun extractHost(urlOrDomain: String): String {
        val s = urlOrDomain.trim()
        if (s.isEmpty()) return ""
        val afterScheme = s.indexOf("://").let { if (it >= 0) s.substring(it + 3) else s }
        val beforePath = afterScheme.substringBefore('/').substringBefore('?').substringBefore('#')
        val withoutAuth = beforePath.substringAfterLast('@')
        val hostPart = if (withoutAuth.startsWith("[")) {
            withoutAuth.substringBefore(']') + "]"
        } else {
            withoutAuth.substringBefore(':')
        }
        return normalizeHost(hostPart)
    }

    fun isIpAddress(host: String): Boolean {
        val clean = normalizeHost(host)
        return IPV4_REGEX.matches(clean) || clean.contains(':')
    }

    fun registrableRoot(host: String): String {
        val clean = normalizeHost(host)
        if (clean.isEmpty() || isIpAddress(clean)) return clean
        val parts = clean.split('.')
        if (parts.size < 2) return clean
        val lastTwo = "${parts[parts.size - 2]}.${parts[parts.size - 1]}"
        val twoPartTlds = setOf("co.uk", "com.cn", "net.cn", "org.cn", "gov.cn", "co.jp", "com.au", "com.tw", "com.hk")
        return if (parts.size >= 3 && lastTwo in twoPartTlds) {
            "${parts[parts.size - 3]}.$lastTwo"
        } else {
            lastTwo
        }
    }

    fun isThirdParty(reqHost: String, sourceHost: String?): Boolean {
        if (sourceHost.isNullOrBlank() || reqHost.isBlank()) return false
        return registrableRoot(reqHost) != registrableRoot(sourceHost)
    }

    fun matchesDomainSuffix(host: String, domain: String): Boolean {
        val cleanHost = normalizeHost(host)
        val cleanDomain = normalizeHost(domain)
        if (cleanHost.isEmpty() || cleanDomain.isEmpty()) return false
        return cleanHost == cleanDomain || cleanHost.endsWith(".$cleanDomain")
    }

    fun matchesWildcard(host: String, pattern: String): Boolean {
        val h = normalizeHost(host)
        val p = normalizeHost(pattern)
        if (h.isEmpty() || p.isEmpty()) return false
        if (p.startsWith("*.")) {
            val suffix = p.substring(2)
            return h == suffix || h.endsWith(".$suffix")
        }
        if (p.endsWith(".*")) {
            val prefix = p.substring(0, p.lastIndex - 1)
            return h.startsWith("$prefix.")
        }
        return if (p.contains('*')) {
            val regex = Regex("^" + p.split('*').joinToString(".*") { Regex.escape(it) } + "$")
            regex.matches(h)
        } else {
            h == p || h.endsWith(".$p")
        }
    }
}

object FilterRuleParser {
    private val TOKEN_REGEX = Regex("[a-z0-9]{3,}")
    private val KNOWN_TYPES = setOf(
        "script", "image", "stylesheet", "xmlhttprequest", "xhr",
        "subdocument", "document", "font", "media", "other", "object"
    )

    private val UNSUPPORTED_OPTION_HINTS = listOf(
        "replace=", "csp=", "permissions=", "header=", "jsonprune=", "urltransform=",
        "cookie=", "denyallow=", "from=", "to=", "app=", "method=", "referrerpolicy=",
        "hls=", "removeparam=", "domain=", "redirect=", "redirect-rule="
    )

    fun parseLine(line: String, filterList: String, filterCategory: FilterCategory): ParsedRule? {
        val trimmed = line.trim()
        if (trimmed.isEmpty() || trimmed.startsWith('!') || trimmed.startsWith('[')) {
            return null
        }
        // Skip unsupported scriptlet/HTML-filter/extended-CSS rules gracefully
        if (trimmed.contains("#%#") || trimmed.contains("#@%#") ||
            trimmed.contains("#$#") || trimmed.contains("#@$#") ||
            trimmed.contains("#?#") || trimmed.contains("$?#") ||
            trimmed.contains("$$") || trimmed.contains("$@$")
        ) {
            return null
        }

        // Cosmetic rules
        val cosmeticExcIdx = trimmed.indexOf("#@#")
        val cosmeticIdx = if (cosmeticExcIdx >= 0) -1 else trimmed.indexOf("##")
        if (cosmeticExcIdx >= 0 || cosmeticIdx >= 0) {
            val isException = cosmeticExcIdx >= 0
            val idx = if (isException) cosmeticExcIdx else cosmeticIdx
            val sepLen = if (isException) 3 else 2
            val domainsPart = trimmed.substring(0, idx).trim()
            val selector = trimmed.substring(idx + sepLen).trim()
            if (selector.isEmpty()) return null
            val included = mutableSetOf<String>()
            val excluded = mutableSetOf<String>()
            if (domainsPart.isNotEmpty()) {
                for (d in domainsPart.split(',')) {
                    val clean = d.trim().lowercase()
                    if (clean.startsWith('~')) excluded += clean.substring(1)
                    else if (clean.isNotEmpty()) included += clean
                }
            }
            return ParsedRule.Cosmetic(
                CosmeticRule(
                    raw = trimmed,
                    exception = isException,
                    includedDomains = included,
                    excludedDomains = excluded,
                    selector = selector
                )
            )
        }

        // Network rules
        var body = trimmed
        val exception = body.startsWith("@@")
        if (exception) body = body.substring(2)

        // Split options safely (avoid splitting inside /regex/)
        val optionSplit = splitOptions(body)
        val patternPart = optionSplit.first
        val optionsPart = optionSplit.second

        var important = false
        var thirdParty: Boolean? = null
        val includedDomains = mutableSetOf<String>()
        val excludedDomains = mutableSetOf<String>()
        val includedTypes = mutableSetOf<String>()
        val excludedTypes = mutableSetOf<String>()
        var redirectResource: String? = null
        var removeParam: String? = null

        if (!optionsPart.isNullOrBlank()) {
            for (optRaw in optionsPart.split(',')) {
                val opt = optRaw.trim()
                if (opt.isEmpty()) continue
                val optLower = opt.lowercase()
                when {
                    optLower == "important" -> important = true
                    optLower == "third-party" || optLower == "3p" -> thirdParty = true
                    optLower == "~third-party" || optLower == "~3p" || optLower == "first-party" || optLower == "1p" -> thirdParty = false
                    optLower.startsWith("domain=") -> {
                        val values = opt.substringAfter('=').split('|')
                        for (v in values) {
                            val d = v.trim().lowercase()
                            if (d.startsWith('/') && d.endsWith('/')) return null
                            if (d.startsWith('~')) excludedDomains += d.substring(1)
                            else if (d.isNotEmpty()) includedDomains += d
                        }
                    }
                    optLower.startsWith("redirect=") -> redirectResource = opt.substringAfter('=').trim()
                    optLower.startsWith("redirect-rule=") -> redirectResource = opt.substringAfter('=').trim()
                    optLower.startsWith("removeparam=") -> removeParam = opt.substringAfter('=').trim()
                    optLower == "removeparam" -> removeParam = "*"
                    optLower.startsWith("~") && optLower.substring(1) in KNOWN_TYPES -> {
                        excludedTypes += normalizeType(optLower.substring(1))
                    }
                    optLower in KNOWN_TYPES -> {
                        includedTypes += normalizeType(optLower)
                    }
                    else -> {
                        // Never silently strip unsupported modifiers (e.g., $permissions, $csp, $cookie,
                        // $popup, $badfilter, $stealth, $replace, $denyallow, $app, $method, $elemhide, etc.)
                        // because stripping them can turn narrow rules into global blocks.
                        return null
                    }
                }
            }
        }

        if (patternPart.isEmpty()) return null

        // Regex rule /.../
        if (patternPart.length >= 2 && patternPart.startsWith('/') && patternPart.endsWith('/')) {
            val regex = runCatching {
                Regex(patternPart.substring(1, patternPart.lastIndex), RegexOption.IGNORE_CASE)
            }.getOrNull() ?: return null
            return ParsedRule.Network(
                NetworkRule(
                    raw = trimmed,
                    filterList = filterList,
                    filterCategory = filterCategory,
                    exception = exception,
                    important = important,
                    anchoredDomain = null,
                    anchoredStart = false,
                    anchoredEnd = false,
                    regex = regex,
                    pattern = patternPart,
                    thirdParty = thirdParty,
                    includedDomains = includedDomains,
                    excludedDomains = excludedDomains,
                    includedTypes = includedTypes,
                    excludedTypes = excludedTypes,
                    redirectResource = redirectResource,
                    removeParam = removeParam,
                    tokens = emptyList(),
                    isRegexRule = true,
                    isPureDomainRule = false
                )
            )
        }

        var working = patternPart
        var anchoredDomain: String? = null
        var anchoredStart = false
        var anchoredEnd = false

        if (working.startsWith("||")) {
            working = working.substring(2)
            val candidateDomain = working
                .substringBefore('^')
                .substringBefore('/')
                .substringBefore('?')
                .substringBefore('*')
                .substringBefore(':')
                .lowercase()
                .trimEnd('.')
            if (candidateDomain.contains('.') && !candidateDomain.contains(' ')) {
                anchoredDomain = candidateDomain
            }
        } else if (working.startsWith("|")) {
            anchoredStart = true
            working = working.substring(1)
        }

        if (working.endsWith("|")) {
            anchoredEnd = true
            working = working.substring(0, working.lastIndex)
        }

        val normalizedPattern = working.lowercase()
        val isPureDomainPattern = anchoredDomain != null &&
            (normalizedPattern == anchoredDomain || normalizedPattern == "$anchoredDomain^")
        val hasWildcards = normalizedPattern.contains('*') || normalizedPattern.contains('^') || anchoredStart || anchoredEnd
        val compiledRegex = if (!isPureDomainPattern && (anchoredDomain != null || hasWildcards)) {
            compilePatternRegex(normalizedPattern, anchoredDomain != null, anchoredStart, anchoredEnd)
        } else {
            null
        }
        val isPureDomainRule = anchoredDomain != null &&
            compiledRegex == null &&
            includedDomains.isEmpty() &&
            excludedDomains.isEmpty() &&
            thirdParty == null &&
            includedTypes.isEmpty() &&
            excludedTypes.isEmpty() &&
            removeParam == null &&
            redirectResource == null

        val tokens = if (anchoredDomain == null) {
            extractTokens(normalizedPattern)
        } else {
            emptyList()
        }

        return ParsedRule.Network(
            NetworkRule(
                raw = trimmed,
                filterList = filterList,
                filterCategory = filterCategory,
                exception = exception,
                important = important,
                anchoredDomain = anchoredDomain,
                anchoredStart = anchoredStart,
                anchoredEnd = anchoredEnd,
                regex = compiledRegex,
                pattern = normalizedPattern,
                thirdParty = thirdParty,
                includedDomains = includedDomains,
                excludedDomains = excludedDomains,
                includedTypes = includedTypes,
                excludedTypes = excludedTypes,
                redirectResource = redirectResource,
                removeParam = removeParam,
                tokens = tokens,
                isRegexRule = false,
                isPureDomainRule = isPureDomainRule
            )
        )
    }

    fun normalizeType(type: String): String = when (type.lowercase()) {
        "xhr" -> "xmlhttprequest"
        "img" -> "image"
        "css" -> "stylesheet"
        "sub_frame" -> "subdocument"
        "main_frame" -> "document"
        else -> type.lowercase()
    }

    fun extractTokens(text: String): List<String> =
        TOKEN_REGEX.findAll(text.lowercase()).map { it.value }.distinct().toList()

    private fun findClosingRegexSlash(body: String): Int {
        var i = 1
        var inCharClass = false
        while (i < body.length) {
            val ch = body[i]
            if (ch == '\\') {
                i += 2
                continue
            }
            if (ch == '[') {
                inCharClass = true
            } else if (ch == ']') {
                inCharClass = false
            } else if (ch == '/' && !inCharClass) {
                if (i == body.lastIndex || body[i + 1] == '$') {
                    return i
                }
            }
            i++
        }
        return -1
    }

    private fun splitOptions(body: String): Pair<String, String?> {
        if (body.startsWith('/')) {
            val closingSlash = findClosingRegexSlash(body)
            if (closingSlash > 0) {
                return if (closingSlash < body.lastIndex && body[closingSlash + 1] == '$') {
                    body.substring(0, closingSlash + 1) to body.substring(closingSlash + 2)
                } else {
                    body to null
                }
            }
        }
        val idx = body.lastIndexOf('$')
        if (idx <= 0) return body to null
        val opt = body.substring(idx + 1)
        val optLower = opt.lowercase()
        // Heuristic: avoid mistaking query strings like $foo=1 in URL paths unless they look like AdGuard options
        if (opt.contains('/') && UNSUPPORTED_OPTION_HINTS.none { optLower.contains(it) }) {
            return body to null
        }
        return body.substring(0, idx) to opt
    }

    private fun compilePatternRegex(
        pattern: String,
        isDomainAnchor: Boolean,
        anchoredStart: Boolean,
        anchoredEnd: Boolean
    ): Regex? {
        val sb = StringBuilder()
        if (isDomainAnchor) {
            sb.append("^https?://([^/]+\\.)?")
        } else if (anchoredStart) {
            sb.append('^')
        }
        for (ch in pattern) {
            when (ch) {
                '*' -> sb.append(".*")
                '^' -> sb.append("(?:[^a-zA-Z0-9_\\-.%]|$)")
                '.', '+', '?', '(', ')', '[', ']', '{', '}', '|', '\\', '$' -> {
                    sb.append('\\').append(ch)
                }
                else -> sb.append(ch)
            }
        }
        if (anchoredEnd) sb.append('$')
        return runCatching { Regex(sb.toString(), RegexOption.IGNORE_CASE) }.getOrNull()
    }
}
