package com.adgod.core.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class ThemeMode {
    @SerialName("system")
    SYSTEM,

    @SerialName("light")
    LIGHT,

    @SerialName("dark")
    DARK
}

@Serializable
data class GeneralSettings(
    val theme: ThemeMode = ThemeMode.SYSTEM,
    val language: String = "zh-CN",
    val autostart: Boolean = false,
    val autoUpdateFiltersHours: Int = 12,
    val onboardingCompleted: Boolean = false,
    val showNotificationStats: Boolean = true
)

@Serializable
enum class FilterCategory {
    @SerialName("ads")
    ADS,

    @SerialName("privacy")
    PRIVACY,

    @SerialName("annoyances")
    ANNOYANCES,

    @SerialName("social")
    SOCIAL,

    @SerialName("regional")
    REGIONAL,

    @SerialName("custom")
    CUSTOM
}

@Serializable
data class FilterSubscription(
    val id: String,
    val name: String,
    val description: String = "",
    val category: FilterCategory = FilterCategory.CUSTOM,
    val url: String,
    val enabled: Boolean = true,
    val builtin: Boolean = false,
    val ruleCount: Int = 0,
    val lastUpdated: String? = null,
    val lastError: String? = null
)

@Serializable
data class UserRuleEntry(
    val id: String,
    val rule: String,
    val enabled: Boolean = true,
    val comment: String? = null
)

@Serializable
data class AdBlockerSettings(
    val enabled: Boolean = true,
    val subscriptions: List<FilterSubscription> = defaultSubscriptions(),
    val userRules: List<UserRuleEntry> = emptyList(),
    val allowlist: List<String> = emptyList(),
    val allowlistInverted: Boolean = false
) {
    companion object {
        fun defaultSubscriptions(): List<FilterSubscription> = listOf(
            FilterSubscription(
                id = "builtin-starter",
                name = "AdGod 内置基础规则",
                description = "开箱即用的国内外广告、追踪器、公告弹窗与元素隐藏规则集（离线可用）",
                category = FilterCategory.ADS,
                url = "builtin://starter_filters.txt",
                enabled = true,
                builtin = true,
                lastUpdated = "builtin"
            ),
            FilterSubscription(
                id = "adguard-base",
                name = "AdGuard 基础过滤器",
                description = "AdGuard Base Filter：配合 EasyList 全面拦截全球网页广告",
                category = FilterCategory.ADS,
                url = "https://filters.adtidy.org/extension/chromium/filters/2.txt",
                enabled = true,
                builtin = false
            ),
            FilterSubscription(
                id = "adguard-chinese",
                name = "AdGuard 中文过滤器",
                description = "AdGuard Chinese Filter：针对中文主流网站的专属广告拦截规则",
                category = FilterCategory.REGIONAL,
                url = "https://filters.adtidy.org/extension/chromium/filters/224.txt",
                enabled = true,
                builtin = false
            ),
            FilterSubscription(
                id = "adguard-tracking",
                name = "AdGuard 跟踪保护过滤器",
                description = "拦截统计分析、用户行为追踪器与广告画像脚本",
                category = FilterCategory.PRIVACY,
                url = "https://filters.adtidy.org/extension/chromium/filters/3.txt",
                enabled = true,
                builtin = false
            ),
            FilterSubscription(
                id = "adguard-annoyances",
                name = "AdGuard 烦人元素过滤器",
                description = "隐藏 Cookie 提示横幅、浮窗挂件、App 下载引导等页面干扰元素",
                category = FilterCategory.ANNOYANCES,
                url = "https://filters.adtidy.org/extension/chromium/filters/14.txt",
                enabled = false,
                builtin = false
            ),
            FilterSubscription(
                id = "adguard-social",
                name = "AdGuard 社交媒体过滤器",
                description = "屏蔽各类“点赞/分享/关注”社交插件及其跨站追踪脚本",
                category = FilterCategory.SOCIAL,
                url = "https://filters.adtidy.org/extension/chromium/filters/4.txt",
                enabled = false,
                builtin = false
            ),
            FilterSubscription(
                id = "easylist-china",
                name = "EasyList China",
                description = "社区维护的中文网站补充广告过滤列表",
                category = FilterCategory.REGIONAL,
                url = "https://filters.adtidy.org/extension/chromium/filters/104.txt",
                enabled = false,
                builtin = false
            )
        )
    }
}

@Serializable
data class StealthSettings(
    val enabled: Boolean = true,
    val blockTrackers: Boolean = true,
    val stripTrackingParams: Boolean = true,
    val trackingParams: List<String> = defaultTrackingParams(),
    val hideSearchQueries: Boolean = true,
    val sendDnt: Boolean = true,
    val hideReferer: Boolean = true,
    val spoofUserAgent: Boolean = false,
    val customUserAgent: String = "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
    val stripXClientData: Boolean = true,
    val selfDestructThirdPartyCookies: Boolean = true,
    val thirdPartyCookieTtlMinutes: Int = 0,
    val blockWebrtc: Boolean = true
) {
    companion object {
        fun defaultTrackingParams(): List<String> = listOf(
            "utm_source",
            "utm_medium",
            "utm_campaign",
            "utm_term",
            "utm_content",
            "fbclid",
            "gclid",
            "msclkid",
            "yclid",
            "mc_cid",
            "mc_eid",
            "spm",
            "vd_source",
            "share_source",
            "_hsenc",
            "_hsmi"
        )
    }
}

@Serializable
enum class DnsProtocol {
    @SerialName("doh")
    DOH,

    @SerialName("dot")
    DOT,

    @SerialName("doq")
    DOQ,

    @SerialName("udp")
    UDP,

    @SerialName("tcp")
    TCP
}

@Serializable
enum class DnsBlockingMode {
    @SerialName("zeroIp")
    ZERO_IP,

    @SerialName("nxDomain")
    NXDOMAIN
}

@Serializable
data class DnsServerPreset(
    val id: String,
    val name: String,
    val provider: String = "",
    val description: String = "",
    val protocol: DnsProtocol,
    val endpoint: String,
    val bootstrapIp: String? = null,
    val custom: Boolean = false,
    val lastLatencyMs: Long? = null,
    val allowInsecureTls: Boolean = false
)

@Serializable
data class DnsFilterList(
    val id: String,
    val name: String,
    val url: String,
    val enabled: Boolean = true,
    val builtin: Boolean = false,
    val ruleCount: Int = 0,
    val lastUpdated: String? = null
)

@Serializable
data class AdGodHomeConfig(
    val enabled: Boolean = false,
    val host: String = "",
    val httpPort: Int = 3000,
    val dnsProtocol: DnsProtocol = DnsProtocol.DOH,
    val dohPath: String = "/dns-query",
    val dotPort: Int = 853,
    val doqPort: Int = 853,
    val udpPort: Int = 53,
    val authToken: String = "",
    val lastKnownName: String = "AdGod Home",
    val lastKnownVersion: String? = null,
    val apiUrl: String = "",
    val clientId: String = "android-phone",
    val dohUrl: String? = null,
    val allowInsecureTls: Boolean = false
) {
    fun effectiveHost(): String {
        val raw = host.trim()
            .removePrefix("http://")
            .removePrefix("https://")
            .substringBefore('/')
            .trim()
        if (raw.isNotEmpty()) {
            return if (raw.startsWith("[")) {
                raw.substringBefore(']') + "]"
            } else {
                raw.substringBefore(':')
            }
        }
        for (candidate in listOf(apiUrl, dohUrl.orEmpty())) {
            val trimmed = candidate.trim()
            if (trimmed.isEmpty()) continue
            val parsedHost = runCatching { java.net.URI(trimmed).host }.getOrNull()
            if (!parsedHost.isNullOrBlank()) return parsedHost
        }
        return ""
    }

    fun effectiveApiUrls(): List<String> {
        val out = LinkedHashSet<String>()
        val cleanApi = apiUrl.trim().trimEnd('/').removeSuffix("/api/v1/info").trimEnd('/')
        if (cleanApi.startsWith("http://", ignoreCase = true) ||
            cleanApi.startsWith("https://", ignoreCase = true)
        ) {
            // Respect explicit apiUrl without silently downgrading https:// to http://
            return listOf(cleanApi)
        }
        dohUrl?.trim()?.takeIf {
            it.startsWith("http://", ignoreCase = true) || it.startsWith("https://", ignoreCase = true)
        }?.let { d ->
            runCatching {
                val uri = java.net.URI(d)
                val h = uri.host
                if (!h.isNullOrBlank()) {
                    val hostFmt = if (h.contains(':') && !h.startsWith("[")) "[$h]" else h
                    val portPart = if (uri.port > 0) ":${uri.port}" else ""
                    out.add("${uri.scheme.lowercase()}://$hostFmt$portPart")
                }
            }
        }
        val h = effectiveHost()
        if (h.isNotEmpty()) {
            val hostFmt = if (h.contains(':') && !h.startsWith("[")) "[$h]" else h
            if (httpPort == 443 || httpPort == 8443) {
                out.add("https://$hostFmt:$httpPort")
            } else {
                out.add("http://$hostFmt:$httpPort")
            }
        }
        return out.toList()
    }

    fun buildEndpoint(
        protocol: DnsProtocol = dnsProtocol,
        overrideClientId: String = clientId
    ): String {
        val h = effectiveHost()
        val hostFmt = if (h.contains(':') && !h.startsWith("[")) "[$h]" else h
        val path = if (dohPath.startsWith("/")) dohPath else "/$dohPath"
        return when (protocol) {
            DnsProtocol.DOH -> {
                val base = dohUrl?.trim()?.takeIf { it.isNotEmpty() }
                    ?: if (h.isNotEmpty()) "https://$hostFmt$path" else ""
                if (base.isEmpty()) "" else appendClientIdToDohUrl(base, overrideClientId)
            }
            DnsProtocol.DOT -> if (h.isNotEmpty()) "tls://$hostFmt:$dotPort" else ""
            DnsProtocol.DOQ -> if (h.isNotEmpty()) "quic://$hostFmt:$doqPort" else ""
            DnsProtocol.UDP -> if (h.isNotEmpty()) "$hostFmt:$udpPort" else ""
            DnsProtocol.TCP -> if (h.isNotEmpty()) "tcp://$hostFmt:$udpPort" else ""
        }
    }

    companion object {
        fun appendClientIdToDohUrl(baseUrl: String, clientId: String): String {
            val cleanBase = baseUrl.trim()
            val cleanCid = clientId.trim()
            if (cleanBase.isEmpty() || cleanCid.isEmpty()) return cleanBase

            val hashIdx = cleanBase.indexOf('#')
            val fragment = if (hashIdx >= 0) cleanBase.substring(hashIdx) else ""
            val beforeHash = if (hashIdx >= 0) cleanBase.substring(0, hashIdx) else cleanBase

            val qIdx = beforeHash.indexOf('?')
            val query = if (qIdx >= 0) beforeHash.substring(qIdx) else ""
            val noQuery = if (qIdx >= 0) beforeHash.substring(0, qIdx) else beforeHash

            val trimmedNoQuery = noQuery.trimEnd('/')
            return if (trimmedNoQuery.endsWith("/dns-query", ignoreCase = true)) {
                val encoded = java.net.URLEncoder.encode(cleanCid, java.nio.charset.StandardCharsets.UTF_8.name())
                "$trimmedNoQuery/$encoded$query$fragment"
            } else {
                cleanBase
            }
        }
    }
}

@Serializable
data class DnsSettings(
    val enabled: Boolean = true,
    val selectedServerId: String = "alidns-doh",
    val servers: List<DnsServerPreset> = defaultServers(),
    val blockingMode: DnsBlockingMode = DnsBlockingMode.ZERO_IP,
    val dnsFilters: List<DnsFilterList> = defaultDnsFilters(),
    val dnsUserRules: List<String> = emptyList(),
    val cacheEnabled: Boolean = true,
    val cacheSize: Int = 4096,
    val adGodHome: AdGodHomeConfig = AdGodHomeConfig()
) {
    fun activeServer(): DnsServerPreset {
        val homeEndpoint = adGodHome.buildEndpoint()
        if (adGodHome.enabled && homeEndpoint.isNotBlank()) {
            val cleanHost = adGodHome.effectiveHost()
            return DnsServerPreset(
                id = ADGOD_HOME_SERVER_ID,
                name = adGodHome.lastKnownName.ifBlank { "AdGod Home" },
                provider = "AdGod Home (LAN)",
                description = homeEndpoint,
                protocol = adGodHome.dnsProtocol,
                endpoint = homeEndpoint,
                bootstrapIp = cleanHost.takeIf { it.matches(Regex("^\\d+\\.\\d+\\.\\d+\\.\\d+$")) },
                custom = true,
                allowInsecureTls = adGodHome.allowInsecureTls
            )
        }
        return servers.firstOrNull { it.id == selectedServerId } ?: servers.first()
    }

    companion object {
        const val ADGOD_HOME_SERVER_ID = "adgod-home-lan"

        fun defaultServers(): List<DnsServerPreset> = listOf(
            DnsServerPreset(
                id = "alidns-doh",
                name = "阿里公共 DNS (DoH)",
                provider = "Alibaba",
                description = "国内高速低延迟 HTTPS 加密解析",
                protocol = DnsProtocol.DOH,
                endpoint = "https://dns.alidns.com/dns-query",
                bootstrapIp = "223.5.5.5"
            ),
            DnsServerPreset(
                id = "dnspod-doh",
                name = "DNSPod 腾讯 DNS (DoH)",
                provider = "Tencent",
                description = "国内稳定可靠的 HTTPS 加密解析",
                protocol = DnsProtocol.DOH,
                endpoint = "https://doh.pub/dns-query",
                bootstrapIp = "119.29.29.29"
            ),
            DnsServerPreset(
                id = "adguard-doh",
                name = "AdGuard DNS (DoH)",
                provider = "AdGuard",
                description = "默认加密 DNS，兼具广告与追踪域名拦截",
                protocol = DnsProtocol.DOH,
                endpoint = "https://dns.adguard-dns.com/dns-query",
                bootstrapIp = "94.140.14.14"
            ),
            DnsServerPreset(
                id = "adguard-dot",
                name = "AdGuard DNS (DoT)",
                provider = "AdGuard",
                description = "通过 TLS 853 端口加密的 AdGuard DNS",
                protocol = DnsProtocol.DOT,
                endpoint = "tls://dns.adguard-dns.com:853",
                bootstrapIp = "94.140.14.14"
            ),
            DnsServerPreset(
                id = "adguard-doq",
                name = "AdGuard DNS (DoQ)",
                provider = "AdGuard",
                description = "基于 QUIC/UDP 853 的低延迟加密 DNS (RFC 9250)",
                protocol = DnsProtocol.DOQ,
                endpoint = "quic://dns.adguard-dns.com:853",
                bootstrapIp = "94.140.14.14"
            ),
            DnsServerPreset(
                id = "cloudflare-doh",
                name = "Cloudflare 1.1.1.1 (DoH)",
                provider = "Cloudflare",
                description = "注重隐私保护的全球高速加密 DNS",
                protocol = DnsProtocol.DOH,
                endpoint = "https://cloudflare-dns.com/dns-query",
                bootstrapIp = "1.1.1.1"
            ),
            DnsServerPreset(
                id = "quad9-doh",
                name = "Quad9 (DoH)",
                provider = "Quad9",
                description = "自带恶意域名安全拦截的加密 DNS",
                protocol = DnsProtocol.DOH,
                endpoint = "https://dns.quad9.net/dns-query",
                bootstrapIp = "9.9.9.9"
            ),
            DnsServerPreset(
                id = "google-doh",
                name = "Google DNS (DoH)",
                provider = "Google",
                description = "全球覆盖广泛的公共 HTTPS DNS",
                protocol = DnsProtocol.DOH,
                endpoint = "https://dns.google/dns-query",
                bootstrapIp = "8.8.8.8"
            ),
            DnsServerPreset(
                id = "alidns-udp",
                name = "阿里公共 DNS (UDP)",
                provider = "Alibaba",
                description = "传统 UDP 53 端口极速解析（未加密）",
                protocol = DnsProtocol.UDP,
                endpoint = "223.5.5.5:53",
                bootstrapIp = "223.5.5.5"
            )
        )

        fun defaultDnsFilters(): List<DnsFilterList> = listOf(
            DnsFilterList(
                id = "builtin-dns",
                name = "AdGod 内置 DNS 拦截列表",
                url = "builtin://starter_dns_filters.txt",
                enabled = true,
                builtin = true,
                lastUpdated = "builtin"
            )
        )
    }
}

@Serializable
data class BrowsingSecuritySettings(
    val enabled: Boolean = true,
    val notifyOnBlock: Boolean = true,
    val threatListUrl: String = "https://urlhaus.abuse.ch/downloads/hostfile/",
    val lastUpdated: String? = "builtin",
    val threatCount: Int = 0
)

@Serializable
data class HttpsSettings(
    val enabled: Boolean = false,
    val browsersOnly: Boolean = true,
    val useBuiltinExclusions: Boolean = true,
    val bypassPinnedCerts: Boolean = true,
    val blockQuicForFilteredApps: Boolean = true,
    val exclusions: List<String> = listOf(
        "*.windowsupdate.com",
        "ocsp.*",
        "crl.*",
        "localhost",
        "127.0.0.1"
    )
)

@Serializable
enum class ProxyConflictMode {
    @SerialName("vpnExcludeApps")
    VPN_EXCLUDE_APPS,

    @SerialName("vpnChainOutbound")
    VPN_CHAIN_OUTBOUND,

    @SerialName("localProxyOnly")
    LOCAL_PROXY_ONLY
}

@Serializable
enum class OutboundProtocol {
    @SerialName("socks5")
    SOCKS5,

    @SerialName("http")
    HTTP,

    @SerialName("https")
    HTTPS
}

@Serializable
data class OutboundProxySettings(
    val conflictMode: ProxyConflictMode = ProxyConflictMode.VPN_EXCLUDE_APPS,
    val protocol: OutboundProtocol = OutboundProtocol.SOCKS5,
    val host: String = "",
    val port: Int = 7890,
    val username: String = "",
    val password: String = "",
    val bypassLan: Boolean = true,
    val fallbackToDirect: Boolean = true,
    val localHttpProxyPort: Int = 18080,
    val localDnsPort: Int = 15353
)

@Serializable
data class ManagedAppPolicy(
    val packageName: String,
    val appName: String,
    val isSystemApp: Boolean = false,
    val filterTraffic: Boolean = true,
    val allowWifi: Boolean = true,
    val allowCellular: Boolean = true,
    val allowScreenOff: Boolean = true,
    val filterHttps: Boolean = false,
    val excludeFromVpn: Boolean = false
)

@Serializable
data class AppSettings(
    val protectionEnabled: Boolean = false,
    val general: GeneralSettings = GeneralSettings(),
    val adBlocker: AdBlockerSettings = AdBlockerSettings(),
    val stealth: StealthSettings = StealthSettings(),
    val dns: DnsSettings = DnsSettings(),
    val browsingSecurity: BrowsingSecuritySettings = BrowsingSecuritySettings(),
    val https: HttpsSettings = HttpsSettings(),
    val outboundProxy: OutboundProxySettings = OutboundProxySettings(),
    val appPolicies: List<ManagedAppPolicy> = emptyList(),
    val webdav: WebDavSettings = WebDavSettings()
)
