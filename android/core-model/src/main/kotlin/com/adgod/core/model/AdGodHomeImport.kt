package com.adgod.core.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonPrimitive
import java.net.URI
import java.net.URLDecoder
import java.nio.charset.StandardCharsets

enum class ImportPayloadKind {
    DEEP_LINK,
    HOME_PROFILE_JSON,
    SCHEMA_V1_JSON,
    UNKNOWN
}

@Serializable
data class AdGodHomeImportDnsAddresses(
    val udp: String? = null,
    val tcp: String? = null,
    val doh: String? = null,
    val dot: String? = null,
    val doq: String? = null
)

@Serializable
data class AdGodHomeImportProfile(
    val profileVersion: Int = 1,
    val type: String = AdGodHomeImportParser.TYPE_ADGOD_HOME_CONNECT,
    val exportedAt: String? = null,
    val name: String = "AdGod Home",
    val version: String? = null,
    val host: String = "",
    val apiUrl: String = "",
    val preferredProtocol: DnsProtocol = DnsProtocol.DOH,
    val dnsAddresses: AdGodHomeImportDnsAddresses = AdGodHomeImportDnsAddresses(),
    val clientId: String = "android-phone",
    val allowInsecureTls: Boolean = false,
    val apiToken: String? = null,
    val syncConfig: Boolean = false,
    val target: String? = null,
    val deepLink: String? = null
) {
    fun toAdGodHomeConfig(
        selectedProtocol: DnsProtocol = preferredProtocol,
        overrideClientId: String = clientId,
        overrideAllowInsecureTls: Boolean = allowInsecureTls
    ): AdGodHomeConfig {
        val cleanApi = apiUrl.trim().trimEnd('/').removeSuffix("/api/v1/info").trimEnd('/')
        val parsedHttpPort = runCatching {
            val u = URI(cleanApi)
            when {
                u.port > 0 -> u.port
                u.scheme.equals("https", true) -> 443
                u.scheme.equals("http", true) -> 80
                else -> 3000
            }
        }.getOrDefault(3000)

        val effectiveHost = host.trim().ifEmpty {
            AdGodHomeImportParser.inferHost(cleanApi, dnsAddresses).orEmpty()
        }
        val dotPort = AdGodHomeImportParser.extractPort(dnsAddresses.dot, defaultPort = 853, stripSchemes = listOf("tls://"))
        val doqPort = AdGodHomeImportParser.extractPort(dnsAddresses.doq, defaultPort = 853, stripSchemes = listOf("quic://"))
        val udpPort = AdGodHomeImportParser.extractPort(dnsAddresses.udp, defaultPort = 53, stripSchemes = listOf("udp://"))
        val cleanDoh = dnsAddresses.doh?.trim()?.takeIf { it.isNotEmpty() }
        val dohPath = cleanDoh?.let {
            runCatching {
                val p = URI(it).rawPath.orEmpty()
                if (p.isBlank()) "/dns-query" else p
            }.getOrDefault("/dns-query")
        } ?: "/dns-query"

        return AdGodHomeConfig(
            enabled = true,
            host = effectiveHost,
            httpPort = parsedHttpPort,
            dnsProtocol = selectedProtocol,
            dohPath = dohPath,
            dotPort = dotPort,
            doqPort = doqPort,
            udpPort = udpPort,
            authToken = apiToken?.trim().orEmpty(),
            lastKnownName = name.ifBlank { "AdGod Home" },
            lastKnownVersion = version,
            apiUrl = cleanApi,
            clientId = overrideClientId.trim(),
            dohUrl = cleanDoh,
            allowInsecureTls = overrideAllowInsecureTls
        )
    }

    fun previewEndpoint(protocol: DnsProtocol, overrideClientId: String = clientId): String =
        toAdGodHomeConfig(selectedProtocol = protocol, overrideClientId = overrideClientId).buildEndpoint()

    fun maskedToken(): String? {
        val raw = apiToken?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        return if (raw.length <= 8) {
            "••••"
        } else {
            "${raw.take(3)}••••${raw.takeLast(4)}"
        }
    }
}

object AdGodHomeImportParser {
    const val TYPE_ADGOD_HOME_CONNECT = "adgod-home-connect"
    val CLIENT_ID_REGEX = Regex("^[A-Za-z0-9._-]{1,64}$")

    private val json = Json {
        ignoreUnknownKeys = true
        coerceInputValues = true
    }

    private fun stripBomAndTrim(raw: String): String =
        raw.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()

    internal fun selectDefaultProtocol(dns: AdGodHomeImportDnsAddresses): DnsProtocol = when {
        !dns.doh.isNullOrBlank() -> DnsProtocol.DOH
        !dns.dot.isNullOrBlank() -> DnsProtocol.DOT
        !dns.doq.isNullOrBlank() -> DnsProtocol.DOQ
        !dns.udp.isNullOrBlank() -> DnsProtocol.UDP
        else -> DnsProtocol.DOH
    }

    fun isValidClientId(cid: String): Boolean =
        cid.isBlank() || CLIENT_ID_REGEX.matches(cid.trim())

    fun detectImportKind(rawText: String): ImportPayloadKind {
        val trimmed = stripBomAndTrim(rawText)
        if (trimmed.isEmpty()) return ImportPayloadKind.UNKNOWN
        if (trimmed.startsWith("adgod://", ignoreCase = true)) return ImportPayloadKind.DEEP_LINK
        if (trimmed.startsWith("{")) {
            val obj = runCatching { json.parseToJsonElement(trimmed) as? JsonObject }.getOrNull()
                ?: return ImportPayloadKind.UNKNOWN
            val typeVal = obj["type"]?.jsonPrimitive?.content
            if (typeVal == TYPE_ADGOD_HOME_CONNECT) return ImportPayloadKind.HOME_PROFILE_JSON
            if (obj.containsKey("schemaVersion")) return ImportPayloadKind.SCHEMA_V1_JSON
        }
        return ImportPayloadKind.UNKNOWN
    }

    fun parseAnyHomeInput(rawText: String): Result<AdGodHomeImportProfile> {
        val trimmed = stripBomAndTrim(rawText)
        return when {
            trimmed.startsWith("adgod://", ignoreCase = true) -> parseDeepLink(trimmed)
            trimmed.startsWith("{") -> parseProfileJson(trimmed)
            else -> Result.failure(IllegalArgumentException("Expected adgod://home?... link or .adgod-home.json payload"))
        }
    }

    fun parseDeepLink(rawUri: String): Result<AdGodHomeImportProfile> = runCatching {
        val trimmed = stripBomAndTrim(rawUri)
        require(trimmed.startsWith("adgod://", ignoreCase = true)) {
            "Invalid scheme: expected adgod://home"
        }
        val uri = URI(trimmed)
        require(uri.scheme.equals("adgod", ignoreCase = true) && uri.host.equals("home", ignoreCase = true)) {
            "Invalid deep link host: expected adgod://home"
        }

        val params = parseQueryParams(uri.rawQuery.orEmpty())
        val versionStr = params["v"]?.trim().orEmpty()
        val version = if (versionStr.isEmpty()) 1 else versionStr.toIntOrNull()
            ?: error("Invalid protocol version: $versionStr")
        require(version == 1) { "Unsupported adgod://home protocol version: $version (please update app)" }

        val rawApi = params["api"]?.trim().orEmpty()
        val cleanApi = if (rawApi.isNotEmpty()) validateHttpUrl(rawApi, "api").trimEnd('/').removeSuffix("/api/v1/info").trimEnd('/') else ""

        val rawDoh = params["doh"]?.trim().orEmpty()
        val cleanDoh = if (rawDoh.isNotEmpty()) validateHttpUrl(rawDoh, "doh") else null

        val rawDot = params["dot"]?.trim().orEmpty()
        val cleanDot = if (rawDot.isNotEmpty()) validateTlsOrQuicEndpoint(rawDot, "tls", "dot") else null

        val rawDoq = params["doq"]?.trim().orEmpty()
        val cleanDoq = if (rawDoq.isNotEmpty()) validateTlsOrQuicEndpoint(rawDoq, "quic", "doq") else null

        val rawHost = params["host"]?.trim().orEmpty()
        if (rawHost.isNotEmpty()) {
            require(!rawHost.contains("://") && !rawHost.contains(' ') && !rawHost.contains('/')) {
                "Invalid host value: $rawHost"
            }
        }

        val rawUdp = params["udp"]?.trim().orEmpty()
        val cleanUdp = if (rawUdp.isNotEmpty()) {
            normalizeAndValidateUdp(rawUdp, rawHost.ifEmpty {
                inferHost(cleanApi, AdGodHomeImportDnsAddresses(doh = cleanDoh, dot = cleanDot, doq = cleanDoq)).orEmpty()
            })
        } else null

        val rawCid = params["cid"]?.trim().orEmpty()
        if (rawCid.isNotEmpty()) {
            require(CLIENT_ID_REGEX.matches(rawCid)) {
                "Invalid clientId '$rawCid': only [A-Za-z0-9._-] up to 64 chars allowed"
            }
        }
        val cid = rawCid.ifEmpty { "android-phone" }

        val dnsAddresses = AdGodHomeImportDnsAddresses(
            udp = cleanUdp,
            doh = cleanDoh,
            dot = cleanDot,
            doq = cleanDoq
        )

        val proto = when (params["proto"]?.trim()?.lowercase().orEmpty()) {
            "" -> selectDefaultProtocol(dnsAddresses)
            "doh" -> DnsProtocol.DOH
            "dot" -> DnsProtocol.DOT
            "doq" -> DnsProtocol.DOQ
            "udp" -> DnsProtocol.UDP
            else -> error("Unsupported DNS protocol: ${params["proto"]}")
        }

        val effectiveHost = rawHost.ifEmpty { inferHost(cleanApi, dnsAddresses).orEmpty() }
        require(effectiveHost.isNotEmpty() || cleanApi.isNotEmpty() || cleanDoh != null || cleanDot != null || cleanDoq != null || cleanUdp != null) {
            "Missing host, api, or DNS endpoint in adgod://home link"
        }

        AdGodHomeImportProfile(
            profileVersion = version,
            type = TYPE_ADGOD_HOME_CONNECT,
            name = params["name"]?.trim()?.takeIf { it.isNotEmpty() } ?: "AdGod Home",
            host = effectiveHost,
            apiUrl = cleanApi,
            preferredProtocol = proto,
            dnsAddresses = dnsAddresses,
            clientId = cid,
            allowInsecureTls = parseBoolFlag(params["insecure"]),
            apiToken = params["token"]?.trim()?.takeIf { it.isNotEmpty() },
            syncConfig = parseBoolFlag(params["sync"]),
            target = params["target"]?.trim()?.takeIf { it.isNotEmpty() },
            deepLink = trimmed
        )
    }

    fun parseProfileJson(rawJson: String): Result<AdGodHomeImportProfile> = runCatching {
        val trimmed = stripBomAndTrim(rawJson)
        val parsed = json.decodeFromString(AdGodHomeImportProfile.serializer(), trimmed)
        val rawObj = json.parseToJsonElement(trimmed) as? JsonObject
        require(parsed.type == TYPE_ADGOD_HOME_CONNECT) {
            "Invalid profile type: expected '$TYPE_ADGOD_HOME_CONNECT'"
        }
        require(parsed.profileVersion == 1) {
            "Unsupported profileVersion: ${parsed.profileVersion} (expected 1)"
        }

        val cleanApi = if (parsed.apiUrl.isNotBlank()) {
            validateHttpUrl(parsed.apiUrl.trim(), "apiUrl").trimEnd('/').removeSuffix("/api/v1/info").trimEnd('/')
        } else ""
        val cleanDoh = parsed.dnsAddresses.doh?.trim()?.takeIf { it.isNotEmpty() }?.let { validateHttpUrl(it, "dnsAddresses.doh") }
        val cleanDot = parsed.dnsAddresses.dot?.trim()?.takeIf { it.isNotEmpty() }?.let { validateTlsOrQuicEndpoint(it, "tls", "dnsAddresses.dot") }
        val cleanDoq = parsed.dnsAddresses.doq?.trim()?.takeIf { it.isNotEmpty() }?.let { validateTlsOrQuicEndpoint(it, "quic", "dnsAddresses.doq") }
        val rawHost = parsed.host.trim()
        if (rawHost.isNotEmpty()) {
            require(!rawHost.contains("://") && !rawHost.contains(' ') && !rawHost.contains('/')) {
                "Invalid host value: $rawHost"
            }
        }
        val inferredHost = rawHost.ifEmpty {
            inferHost(cleanApi, AdGodHomeImportDnsAddresses(doh = cleanDoh, dot = cleanDot, doq = cleanDoq)).orEmpty()
        }
        val cleanUdp = parsed.dnsAddresses.udp?.trim()?.takeIf { it.isNotEmpty() }?.let {
            normalizeAndValidateUdp(it, inferredHost)
        }
        val cleanCid = parsed.clientId.trim()
        if (cleanCid.isNotEmpty()) {
            require(CLIENT_ID_REGEX.matches(cleanCid)) {
                "Invalid clientId '$cleanCid': only [A-Za-z0-9._-] up to 64 chars allowed"
            }
        }
        val finalDns = parsed.dnsAddresses.copy(
            udp = cleanUdp,
            doh = cleanDoh,
            dot = cleanDot,
            doq = cleanDoq
        )
        val rawProtoElement = rawObj?.get("preferredProtocol")
        val rawProtoStr = (rawProtoElement as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim()?.lowercase()
        val resolvedProtocol = when {
            rawProtoElement == null || rawProtoElement is JsonNull -> selectDefaultProtocol(finalDns)
            rawProtoStr == null -> error("Invalid preferredProtocol: $rawProtoElement")
            rawProtoStr.isEmpty() -> selectDefaultProtocol(finalDns)
            rawProtoStr == "doh" -> DnsProtocol.DOH
            rawProtoStr == "dot" -> DnsProtocol.DOT
            rawProtoStr == "doq" -> DnsProtocol.DOQ
            rawProtoStr == "udp" -> DnsProtocol.UDP
            else -> error("Unsupported preferredProtocol: $rawProtoStr")
        }
        val finalHost = rawHost.ifEmpty { inferHost(cleanApi, finalDns).orEmpty() }
        require(finalHost.isNotEmpty() || cleanApi.isNotEmpty() || cleanDoh != null || cleanDot != null || cleanDoq != null || cleanUdp != null) {
            "Missing host, apiUrl, or dnsAddresses in .adgod-home.json"
        }

        parsed.copy(
            host = finalHost,
            apiUrl = cleanApi,
            preferredProtocol = resolvedProtocol,
            dnsAddresses = finalDns,
            clientId = cleanCid.ifEmpty { "android-phone" },
            name = parsed.name.ifBlank { "AdGod Home" },
            apiToken = parsed.apiToken?.trim()?.takeIf { it.isNotEmpty() }
        )
    }

    internal fun inferHost(apiUrl: String, dns: AdGodHomeImportDnsAddresses): String? {
        for (url in listOf(apiUrl, dns.doh.orEmpty())) {
            if (url.isBlank()) continue
            runCatching { URI(url).host }.getOrNull()?.takeIf { it.isNotBlank() }?.let { return it }
        }
        for (ep in listOf(dns.dot, dns.doq, dns.udp)) {
            val clean = ep?.trim().orEmpty()
            if (clean.isEmpty()) continue
            val stripped = clean.substringAfter("://", clean).substringBefore('/')
            val host = if (stripped.startsWith("[")) {
                stripped.substringBefore(']') + "]"
            } else {
                stripped.substringBefore(':')
            }
            if (host.isNotBlank() && host.toIntOrNull() == null) return host
        }
        return null
    }

    internal fun extractPort(endpoint: String?, defaultPort: Int, stripSchemes: List<String>): Int {
        if (endpoint.isNullOrBlank()) return defaultPort
        var clean = endpoint.trim()
        for (scheme in stripSchemes) {
            if (clean.startsWith(scheme, ignoreCase = true)) {
                clean = clean.substring(scheme.length)
            }
        }
        clean = clean.substringBefore('/')
        clean.toIntOrNull()?.takeIf { it in 1..65535 }?.let { return it }
        return if (clean.startsWith("[")) {
            clean.substringAfter(']').removePrefix(":").toIntOrNull()?.takeIf { it in 1..65535 } ?: defaultPort
        } else {
            val idx = clean.lastIndexOf(':')
            if (idx >= 0) clean.substring(idx + 1).toIntOrNull()?.takeIf { it in 1..65535 } ?: defaultPort
            else defaultPort
        }
    }

    private fun validateHttpUrl(value: String, field: String): String {
        val uri = runCatching { URI(value) }.getOrElse { error("Invalid URL for $field: $value") }
        val scheme = uri.scheme?.lowercase().orEmpty()
        require(scheme == "http" || scheme == "https") {
            "Illegal scheme '$scheme' for $field (only http/https allowed)"
        }
        require(!uri.host.isNullOrBlank()) { "Missing host in $field: $value" }
        return value
    }

    private fun validateTlsOrQuicEndpoint(value: String, requiredScheme: String, field: String): String {
        val schemeIdx = value.indexOf("://")
        val normalized = if (schemeIdx >= 0) {
            val scheme = value.substring(0, schemeIdx).lowercase()
            require(scheme == requiredScheme) {
                "Illegal scheme '$scheme' for $field (expected $requiredScheme:// or host:port)"
            }
            value
        } else {
            require(!value.contains(':') || !value.substringBefore(':').lowercase().let { it == "javascript" || it == "file" || it == "http" || it == "https" || it == "ftp" || it == "data" }) {
                "Illegal scheme in $field: $value"
            }
            "$requiredScheme://$value"
        }
        val uri = runCatching { URI(normalized) }.getOrElse { error("Invalid endpoint for $field: $value") }
        require(!uri.host.isNullOrBlank()) { "Missing host in $field: $value" }
        return normalized
    }

    private fun normalizeAndValidateUdp(value: String, fallbackHost: String): String {
        val schemeIdx = value.indexOf("://")
        if (schemeIdx >= 0) {
            val scheme = value.substring(0, schemeIdx).lowercase()
            require(scheme == "udp") { "Illegal scheme '$scheme' for udp endpoint" }
            val hostPort = value.substring(schemeIdx + 3).substringBefore('/')
            require(hostPort.isNotBlank()) { "Invalid udp endpoint: $value" }
            return hostPort
        }
        val purePort = value.toIntOrNull()
        if (purePort != null) {
            require(purePort in 1..65535) { "Invalid udp port: $purePort" }
            return if (fallbackHost.isNotBlank()) "$fallbackHost:$purePort" else value
        }
        val colonIdx = value.indexOf(':')
        if (colonIdx > 0) {
            val prefix = value.substring(0, colonIdx).lowercase()
            require(prefix !in setOf("javascript", "file", "http", "https", "ftp", "data")) {
                "Illegal scheme '$prefix' for udp endpoint"
            }
        }
        return value
    }

    private fun parseBoolFlag(raw: String?): Boolean {
        val v = raw?.trim()?.lowercase().orEmpty()
        return v == "1" || v == "true" || v == "yes"
    }

    private fun parseQueryParams(rawQuery: String): Map<String, String> {
        if (rawQuery.isBlank()) return emptyMap()
        val map = LinkedHashMap<String, String>()
        for (pair in rawQuery.split('&')) {
            if (pair.isEmpty()) continue
            val idx = pair.indexOf('=')
            val key = if (idx >= 0) pair.substring(0, idx) else pair
            val valRaw = if (idx >= 0) pair.substring(idx + 1) else ""
            val decodedKey = URLDecoder.decode(key, StandardCharsets.UTF_8.name()).lowercase()
            val decodedVal = URLDecoder.decode(valRaw, StandardCharsets.UTF_8.name())
            map[decodedKey] = decodedVal
        }
        return map
    }
}
