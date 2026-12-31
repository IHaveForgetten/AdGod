package com.adgod.core.engine

import com.adgod.core.model.StealthSettings
import java.net.URI
import java.net.URLDecoder
import java.net.URLEncoder
import java.nio.charset.StandardCharsets

data class StealthRequestOutcome(
    val updatedUrl: String,
    val updatedHeaders: MutableList<Pair<String, String>>,
    val actions: List<String>
)

/**
 * Direct port of src-tauri/src/engine/stealth.rs.
 */
object StealthEngine {
    private val SEARCH_HOSTS = setOf(
        "google.com",
        "bing.com",
        "baidu.com",
        "duckduckgo.com",
        "yahoo.com",
        "yandex.ru",
        "sogou.com",
        "so.com"
    )

    private fun isSearchEngine(host: String): Boolean {
        val lower = DomainUtils.normalizeHost(host)
        return SEARCH_HOSTS.any { lower == it || lower.endsWith(".$it") }
    }

    fun applyRequestStealth(
        fullUrl: String,
        headers: List<Pair<String, String>>,
        reqHost: String,
        sourceHost: String?,
        cfg: StealthSettings,
        extraRemoveParams: List<String> = emptyList()
    ): StealthRequestOutcome {
        val outHeaders = headers.toMutableList()
        val actions = ArrayList<String>()
        var updatedUrl = fullUrl

        // 1. Strip tracking URL query parameters (stealth or rule-driven $removeparam)
        val deny = HashSet<String>()
        if (cfg.enabled && cfg.stripTrackingParams) {
            cfg.trackingParams.forEach { p ->
                val clean = p.trim().lowercase()
                if (clean.isNotEmpty()) deny.add(clean)
            }
        }
        extraRemoveParams.forEach { p ->
            val clean = p.trim().lowercase()
            if (clean.isNotEmpty()) deny.add(clean)
        }

        if (deny.isNotEmpty() && fullUrl.contains('?')) {
            val strippedResult = stripQueryParams(fullUrl, deny)
            if (strippedResult.second.isNotEmpty()) {
                updatedUrl = strippedResult.first
                actions.add("Stripped ${strippedResult.second.size} tracking param(s): ${strippedResult.second.joinToString(", ")}")
            }
        }

        if (!cfg.enabled) {
            return StealthRequestOutcome(updatedUrl, outHeaders, actions)
        }

        // 2. Send DNT & Sec-GPC signals
        if (cfg.sendDnt) {
            upsertHeader(outHeaders, "DNT", "1")
            upsertHeader(outHeaders, "Sec-GPC", "1")
            actions.add("Added DNT & Sec-GPC headers")
        }

        // 3. Hide Referer for search queries or trim 3rd-party Referer to origin
        val refVal = outHeaders.firstOrNull { it.first.equals("Referer", ignoreCase = true) }?.second
        if (!refVal.isNullOrBlank()) {
            runCatching { URI(refVal) }.getOrNull()?.let { uri ->
                val refHost = uri.host.orEmpty()
                if (refHost.isNotEmpty()) {
                    if (cfg.hideSearchQueries && isSearchEngine(refHost)) {
                        outHeaders.removeAll { it.first.equals("Referer", ignoreCase = true) }
                        actions.add("Hidden search query Referer")
                    } else if (cfg.hideReferer && DomainUtils.isThirdParty(reqHost, refHost)) {
                        val scheme = uri.scheme ?: "https"
                        upsertHeader(outHeaders, "Referer", "$scheme://$refHost/")
                        actions.add("Trimmed 3rd-party Referer to origin")
                    }
                }
            }
        }

        // 4. Strip X-Client-Data (Chrome telemetry header)
        if (cfg.stripXClientData && outHeaders.removeAll { it.first.equals("X-Client-Data", ignoreCase = true) }) {
            actions.add("Removed X-Client-Data header")
        }

        // 5. Spoof User-Agent
        if (cfg.spoofUserAgent && cfg.customUserAgent.isNotBlank()) {
            upsertHeader(outHeaders, "User-Agent", cfg.customUserAgent.trim())
            actions.add("Spoofed User-Agent")
        }

        // 6. Strip outgoing Cookie on 3rd-party subresources when TTL == 0
        if (cfg.selfDestructThirdPartyCookies &&
            cfg.thirdPartyCookieTtlMinutes == 0 &&
            DomainUtils.isThirdParty(reqHost, sourceHost) &&
            outHeaders.removeAll { it.first.equals("Cookie", ignoreCase = true) }
        ) {
            actions.add("Blocked 3rd-party outgoing Cookie")
        }

        return StealthRequestOutcome(updatedUrl, outHeaders, actions)
    }

    fun applyResponseStealth(
        headers: MutableList<Pair<String, String>>,
        reqHost: String,
        sourceHost: String?,
        cfg: StealthSettings
    ): List<String> {
        val actions = ArrayList<String>()
        if (!cfg.enabled || !cfg.selfDestructThirdPartyCookies) return actions
        if (!DomainUtils.isThirdParty(reqHost, sourceHost)) return actions

        val existing = headers.filter { it.first.equals("Set-Cookie", ignoreCase = true) }
        if (existing.isEmpty()) return actions

        headers.removeAll { it.first.equals("Set-Cookie", ignoreCase = true) }
        if (cfg.thirdPartyCookieTtlMinutes <= 0) {
            actions.add("Removed ${existing.size} 3rd-party Set-Cookie header(s)")
        } else {
            val maxAgeSeconds = cfg.thirdPartyCookieTtlMinutes * 60
            for ((name, value) in existing) {
                val filteredParts = value.split(';')
                    .filter { part ->
                        val lower = part.trim().lowercase()
                        !lower.startsWith("max-age=") && !lower.startsWith("expires=")
                    }
                    .joinToString(";")
                headers.add(name to "$filteredParts; Max-Age=$maxAgeSeconds")
            }
            actions.add("Limited 3rd-party Set-Cookie TTL to ${cfg.thirdPartyCookieTtlMinutes} min")
        }
        return actions
    }

    fun stripQueryParams(url: String, denyKeys: Set<String>): Pair<String, List<String>> {
        val fragIdx = url.indexOf('#')
        val fragment = if (fragIdx >= 0) url.substring(fragIdx) else ""
        val withoutFrag = if (fragIdx >= 0) url.substring(0, fragIdx) else url

        val qIdx = withoutFrag.indexOf('?')
        if (qIdx < 0) return url to emptyList()

        val base = withoutFrag.substring(0, qIdx)
        val query = withoutFrag.substring(qIdx + 1)
        if (query.isEmpty()) return url to emptyList()

        val stripAll = "*" in denyKeys
        val kept = ArrayList<String>()
        val stripped = ArrayList<String>()

        for (pair in query.split('&')) {
            if (pair.isEmpty()) continue
            val rawKey = pair.substringBefore('=')
            val decodedKey = runCatching { URLDecoder.decode(rawKey, StandardCharsets.UTF_8.name()) }
                .getOrDefault(rawKey)
                .lowercase()
            if (stripAll || decodedKey in denyKeys) {
                stripped.add(rawKey)
            } else {
                kept.add(pair)
            }
        }

        if (stripped.isEmpty()) return url to emptyList()
        val rebuilt = if (kept.isEmpty()) "$base$fragment" else "$base?${kept.joinToString("&")}$fragment"
        return rebuilt to stripped
    }

    private fun upsertHeader(headers: MutableList<Pair<String, String>>, name: String, value: String) {
        val idx = headers.indexOfFirst { it.first.equals(name, ignoreCase = true) }
        if (idx >= 0) headers[idx] = name to value else headers.add(name to value)
    }

    fun webrtcBlockerScript(): String = """
        (function(){
          try {
            var noop = function() { throw new DOMException("WebRTC disabled by AdGod", "SecurityError"); };
            ['RTCPeerConnection', 'webkitRTCPeerConnection', 'mozRTCPeerConnection'].forEach(function(k){
              if (window[k]) { Object.defineProperty(window, k, { value: noop, writable: false, configurable: false }); }
            });
          } catch (e) {}
        })();
    """.trimIndent()

    @Suppress("unused")
    private fun encodeQueryComponent(v: String): String = URLEncoder.encode(v, StandardCharsets.UTF_8.name())
}
