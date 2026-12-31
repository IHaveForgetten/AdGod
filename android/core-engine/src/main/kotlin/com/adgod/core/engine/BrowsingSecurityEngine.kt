package com.adgod.core.engine

import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicReference

data class ThreatMatch(
    val indicator: String,
    val source: String
)

data class TempBypassEntry(
    val domain: String,
    val expiresAtMs: Long
)

class BrowsingSecurityEngine(
    private val clockMs: () -> Long = { System.currentTimeMillis() }
) {
    private class ThreatSnapshot(
        val domains: Set<String> = emptySet(),
        val urlPrefixes: List<String> = emptyList(),
        val totalCount: Int = 0
    )

    private val snapshotRef = AtomicReference(ThreatSnapshot())
    private val tempBypasses = ConcurrentHashMap<String, Long>()

    fun threatCount(): Int = snapshotRef.get().totalCount

    fun reload(builtinContent: String, remoteContent: String? = null): Int {
        val domains = HashSet<String>()
        val prefixes = ArrayList<String>()

        fun ingest(text: String) {
            for (raw in text.lineSequence()) {
                val line = raw.trim()
                if (line.isEmpty() || line.startsWith('#') || line.startsWith('!')) continue
                val normalized = when {
                    line.startsWith("0.0.0.0 ") || line.startsWith("127.0.0.1 ") -> {
                        line.substringAfter(' ').trim().split(Regex("\\s+")).firstOrNull().orEmpty()
                    }
                    else -> line
                }.removePrefix("http://").removePrefix("https://").trimEnd('.').lowercase()

                if (normalized.isEmpty() || normalized == "localhost") continue
                if (normalized.contains('/')) {
                    prefixes.add(normalized)
                } else if (normalized.contains('.')) {
                    domains.add(normalized)
                }
            }
        }

        ingest(builtinContent)
        if (!remoteContent.isNullOrBlank()) ingest(remoteContent)

        val total = domains.size + prefixes.size
        snapshotRef.set(ThreatSnapshot(domains = domains, urlPrefixes = prefixes, totalCount = total))
        return total
    }

    fun checkUrl(url: String?, domain: String): ThreatMatch? {
        val cleanDomain = DomainUtils.normalizeHost(domain)
        if (cleanDomain.isEmpty()) return null
        if (isTempBypassed(cleanDomain)) return null

        val snap = snapshotRef.get()
        // Suffix match against threat domains
        var cur = cleanDomain
        while (true) {
            if (cur in snap.domains) {
                return ThreatMatch(indicator = cur, source = "AdGod Threat DB")
            }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }

        // Prefix match against host/path indicators (e.g. amtso.org/security-features-check-phishing)
        if (!url.isNullOrBlank() && snap.urlPrefixes.isNotEmpty()) {
            val cleanUrl = url.trim().removePrefix("http://").removePrefix("https://").lowercase()
            snap.urlPrefixes.firstOrNull { cleanUrl.startsWith(it) }?.let {
                return ThreatMatch(indicator = it, source = "AdGod Threat DB")
            }
        }
        return null
    }

    fun addTempBypass(domain: String, ttlMs: Long = 15 * 60_000L) {
        val clean = DomainUtils.normalizeHost(domain)
        if (clean.isNotEmpty()) {
            tempBypasses[clean] = clockMs() + ttlMs
        }
    }

    fun removeTempBypass(domain: String) {
        tempBypasses.remove(DomainUtils.normalizeHost(domain))
    }

    fun listTempBypasses(): List<TempBypassEntry> {
        val now = clockMs()
        tempBypasses.entries.removeIf { it.value <= now }
        return tempBypasses.entries
            .map { TempBypassEntry(it.key, it.value) }
            .sortedBy { it.expiresAtMs }
    }

    fun isTempBypassed(domain: String): Boolean {
        val clean = DomainUtils.normalizeHost(domain)
        val now = clockMs()
        var cur = clean
        while (true) {
            val exp = tempBypasses[cur]
            if (exp != null) {
                if (exp > now) return true
                tempBypasses.remove(cur)
            }
            val dot = cur.indexOf('.')
            if (dot < 0 || dot == cur.lastIndex) break
            cur = cur.substring(dot + 1)
        }
        return false
    }
}
