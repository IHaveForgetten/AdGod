package com.adgod.core.net.dns

import com.adgod.core.model.AdGodHomeConfig
import com.adgod.core.model.CrossPlatformConfigCodec
import com.adgod.core.model.DnsServerPreset
import com.adgod.core.model.DnsSettings
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.URI
import java.util.concurrent.TimeUnit

@Serializable
data class AdGodHomeDnsAddresses(
    val udp: String? = null,
    val tcp: String? = null,
    val doh: String? = null,
    val dot: String? = null,
    val doq: String? = null
)

@Serializable
data class AdGodHomeInfo(
    val name: String = "AdGod Home",
    val version: String = "",
    val initialized: Boolean = true,
    val dnsAddresses: AdGodHomeDnsAddresses = AdGodHomeDnsAddresses(),
    val protectionEnabled: Boolean = true,
    val authRequiredForStats: Boolean = false,
    val doqSupported: Boolean = false
)

object AdGodHomeProbe {
    private val json = Json { ignoreUnknownKeys = true }

    fun toDnsPreset(config: AdGodHomeConfig): DnsServerPreset {
        val cleanHost = config.effectiveHost()
        val endpoint = config.buildEndpoint()
        return DnsServerPreset(
            id = DnsSettings.ADGOD_HOME_SERVER_ID,
            name = config.lastKnownName.ifBlank { "AdGod Home" },
            provider = "AdGod Home (LAN)",
            description = endpoint,
            protocol = config.dnsProtocol,
            endpoint = endpoint,
            bootstrapIp = cleanHost.takeIf { it.matches(Regex("^\\d+\\.\\d+\\.\\d+\\.\\d+$")) },
            custom = true,
            allowInsecureTls = config.allowInsecureTls
        )
    }

    suspend fun probeInfo(config: AdGodHomeConfig): Result<AdGodHomeInfo> = withContext(Dispatchers.IO) {
        runCatching {
            val candidates = config.effectiveApiUrls()
            require(candidates.isNotEmpty()) { "AdGod Home host or apiUrl is empty" }
            val client = buildHttpClient(config.allowInsecureTls)
            var lastError: Throwable? = null
            for (baseUrl in candidates) {
                val url = "$baseUrl/api/v1/info"
                val attempt = runCatching {
                    val req = buildRequest(url, config.authToken)
                    client.newCall(req).execute().use { resp ->
                        if (!resp.isSuccessful) error("HTTP ${resp.code}")
                        val body = resp.body?.string().orEmpty()
                        json.decodeFromString(AdGodHomeInfo.serializer(), body)
                    }
                }
                if (attempt.isSuccess) return@runCatching attempt.getOrThrow()
                lastError = attempt.exceptionOrNull()
            }
            throw (lastError ?: IllegalStateException("Unable to reach AdGod Home"))
        }
    }

    suspend fun fetchPortableConfigV1(config: AdGodHomeConfig): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val candidates = config.effectiveApiUrls()
            require(candidates.isNotEmpty()) { "AdGod Home apiUrl is empty" }
            val client = buildHttpClient(config.allowInsecureTls)
            var lastError: Throwable? = null
            for (baseUrl in candidates) {
                val url = "$baseUrl/api/v1/config/export"
                val attempt = runCatching {
                    val req = buildRequest(url, config.authToken)
                    client.newCall(req).execute().use { resp ->
                        if (!resp.isSuccessful) error("HTTP ${resp.code}")
                        val body = resp.body?.string().orEmpty()
                        CrossPlatformConfigCodec.parseSchemaV1(body)
                        body
                    }
                }
                if (attempt.isSuccess) return@runCatching attempt.getOrThrow()
                lastError = attempt.exceptionOrNull()
            }
            throw (lastError ?: IllegalStateException("Failed to fetch config export from AdGod Home"))
        }
    }

    fun applyDiscoveredInfo(config: AdGodHomeConfig, info: AdGodHomeInfo): AdGodHomeConfig {
        val addrs = info.dnsAddresses
        val discoveredDoh = addrs.doh?.trim()?.takeIf { it.isNotEmpty() }
        val discoveredPath = discoveredDoh?.let {
            runCatching { URI(it).rawPath?.takeIf { p -> p.isNotBlank() } }.getOrNull()
        } ?: config.dohPath
        return config.copy(
            lastKnownName = info.name.ifBlank { config.lastKnownName },
            lastKnownVersion = info.version.ifBlank { config.lastKnownVersion },
            dohUrl = discoveredDoh ?: config.dohUrl,
            dohPath = discoveredPath,
            dotPort = parsePort(addrs.dot, config.dotPort, "tls://"),
            doqPort = parsePort(addrs.doq, config.doqPort, "quic://"),
            udpPort = parsePort(addrs.udp, config.udpPort, "udp://")
        )
    }

    private fun buildHttpClient(allowInsecureTls: Boolean): OkHttpClient {
        val builder = OkHttpClient.Builder()
            .connectTimeout(4, TimeUnit.SECONDS)
            .readTimeout(6, TimeUnit.SECONDS)
        if (allowInsecureTls) {
            val sslCtx = InsecureTlsHelper.createSslContext()
            builder.sslSocketFactory(sslCtx.socketFactory, InsecureTlsHelper.trustAllManager)
            builder.hostnameVerifier(InsecureTlsHelper.acceptAllHostnameVerifier)
        }
        return builder.build()
    }

    private fun buildRequest(url: String, authToken: String): Request {
        val reqBuilder = Request.Builder().url(url).get()
        if (authToken.isNotBlank()) {
            reqBuilder.header("Authorization", "Bearer ${authToken.trim()}")
        }
        return reqBuilder.build()
    }

    private fun parsePort(endpoint: String?, fallback: Int, scheme: String): Int {
        if (endpoint.isNullOrBlank()) return fallback
        val clean = endpoint.trim().removePrefix(scheme).substringBefore('/')
        return if (clean.startsWith("[")) {
            clean.substringAfter(']').removePrefix(":").toIntOrNull()?.takeIf { it in 1..65535 } ?: fallback
        } else {
            val idx = clean.lastIndexOf(':')
            if (idx >= 0) clean.substring(idx + 1).toIntOrNull()?.takeIf { it in 1..65535 } ?: fallback
            else fallback
        }
    }
}
