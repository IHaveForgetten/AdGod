package com.adgod.core.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.time.Instant

@Serializable
data class SchemaV1Subscription(
    val id: String,
    val name: String,
    val url: String,
    val category: FilterCategory = FilterCategory.CUSTOM,
    val enabled: Boolean = true
)

@Serializable
data class SchemaV1UserRule(
    val id: String,
    val rule: String,
    val enabled: Boolean = true,
    val comment: String? = null
)

@Serializable
data class SchemaV1DnsUpstream(
    val id: String,
    val name: String,
    val protocol: DnsProtocol,
    val endpoint: String,
    val bootstrapIp: String? = null
)

@Serializable
data class SchemaV1DnsFilter(
    val id: String,
    val name: String,
    val url: String,
    val enabled: Boolean = true
)

@Serializable
data class SchemaV1DnsBlock(
    val upstreams: List<SchemaV1DnsUpstream> = emptyList(),
    val dnsFilters: List<SchemaV1DnsFilter> = emptyList(),
    val dnsUserRules: List<String> = emptyList()
)

@Serializable
data class SchemaV1StealthBlock(
    val enabled: Boolean = true,
    val blockTrackers: Boolean = true,
    val stripTrackingParams: Boolean = true,
    val sendDnt: Boolean = true,
    val hideReferer: Boolean = true,
    val blockWebrtc: Boolean = true
)

@Serializable
data class SchemaV1AndroidExtension(
    val appPolicies: List<ManagedAppPolicy> = emptyList(),
    val outboundProxy: OutboundProxySettings? = null,
    val httpsBrowsersOnly: Boolean = true,
    val blockQuic: Boolean = true,
    val adGodHome: AdGodHomeConfig? = null
)

@Serializable
data class CrossPlatformConfigV1(
    val schemaVersion: Int = 1,
    val exportedAt: String = Instant.now().toString(),
    val sourceApp: String = "android",
    val subscriptions: List<SchemaV1Subscription> = emptyList(),
    val userRules: List<SchemaV1UserRule> = emptyList(),
    val allowlist: List<String> = emptyList(),
    val allowlistInverted: Boolean = false,
    val dns: SchemaV1DnsBlock = SchemaV1DnsBlock(),
    val stealth: SchemaV1StealthBlock = SchemaV1StealthBlock(),
    val android: SchemaV1AndroidExtension? = null
)

object CrossPlatformConfigCodec {
    val json: Json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = true
        explicitNulls = false
    }

    fun exportToSchemaV1(settings: AppSettings, exportedAt: String = Instant.now().toString()): String =
        encodeSchemaV1(settings = settings, exportedAt = exportedAt, includeSensitiveLocalExtensions = true)

    /**
     * Exports a Schema v1 backup payload strictly free of local credentials, proxy secrets,
     * AdGod Home auth tokens, and WebDAV settings (PROTOCOL.md §10.1 / §10.3).
     */
    fun exportForBackupSchemaV1(settings: AppSettings, exportedAt: String = Instant.now().toString()): String =
        encodeSchemaV1(settings = settings, exportedAt = exportedAt, includeSensitiveLocalExtensions = false)

    private fun encodeSchemaV1(
        settings: AppSettings,
        exportedAt: String,
        includeSensitiveLocalExtensions: Boolean
    ): String {
        val payload = CrossPlatformConfigV1(
            schemaVersion = 1,
            exportedAt = exportedAt,
            sourceApp = "android",
            subscriptions = settings.adBlocker.subscriptions.map {
                SchemaV1Subscription(
                    id = it.id,
                    name = it.name,
                    url = it.url,
                    category = it.category,
                    enabled = it.enabled
                )
            },
            userRules = settings.adBlocker.userRules.map {
                SchemaV1UserRule(
                    id = it.id,
                    rule = it.rule,
                    enabled = it.enabled,
                    comment = it.comment
                )
            },
            allowlist = settings.adBlocker.allowlist,
            allowlistInverted = settings.adBlocker.allowlistInverted,
            dns = SchemaV1DnsBlock(
                upstreams = settings.dns.servers.map {
                    SchemaV1DnsUpstream(
                        id = it.id,
                        name = it.name,
                        protocol = it.protocol,
                        endpoint = it.endpoint,
                        bootstrapIp = it.bootstrapIp
                    )
                },
                dnsFilters = settings.dns.dnsFilters.map {
                    SchemaV1DnsFilter(
                        id = it.id,
                        name = it.name,
                        url = it.url,
                        enabled = it.enabled
                    )
                },
                dnsUserRules = settings.dns.dnsUserRules
            ),
            stealth = SchemaV1StealthBlock(
                enabled = settings.stealth.enabled,
                blockTrackers = settings.stealth.blockTrackers,
                stripTrackingParams = settings.stealth.stripTrackingParams,
                sendDnt = settings.stealth.sendDnt,
                hideReferer = settings.stealth.hideReferer,
                blockWebrtc = settings.stealth.blockWebrtc
            ),
            android = SchemaV1AndroidExtension(
                appPolicies = if (includeSensitiveLocalExtensions) settings.appPolicies else emptyList(),
                outboundProxy = if (includeSensitiveLocalExtensions) settings.outboundProxy else null,
                httpsBrowsersOnly = settings.https.browsersOnly,
                blockQuic = settings.https.blockQuicForFilteredApps,
                adGodHome = if (includeSensitiveLocalExtensions) settings.dns.adGodHome else null
            )
        )
        return json.encodeToString(CrossPlatformConfigV1.serializer(), payload)
    }

    fun parseSchemaV1(jsonText: String): CrossPlatformConfigV1 {
        val parsed = json.decodeFromString(CrossPlatformConfigV1.serializer(), jsonText)
        require(parsed.schemaVersion == 1) {
            "Unsupported config schemaVersion: ${parsed.schemaVersion} (expected 1)"
        }
        return parsed
    }

    fun importFromSchemaV1(jsonText: String, base: AppSettings): AppSettings {
        val incoming = parseSchemaV1(jsonText)

        val existingSubs = base.adBlocker.subscriptions.associateBy { it.id }
        val mergedSubs = if (incoming.subscriptions.isEmpty()) {
            base.adBlocker.subscriptions
        } else {
            val mapped = incoming.subscriptions.map { sub ->
                val prev = existingSubs[sub.id]
                FilterSubscription(
                    id = sub.id,
                    name = sub.name,
                    description = prev?.description ?: "",
                    category = sub.category,
                    url = sub.url,
                    enabled = sub.enabled,
                    builtin = prev?.builtin ?: sub.url.startsWith("builtin://"),
                    ruleCount = prev?.ruleCount ?: 0,
                    lastUpdated = prev?.lastUpdated,
                    lastError = prev?.lastError
                )
            }
            val incomingIds = incoming.subscriptions.mapTo(mutableSetOf()) { it.id }
            val preservedBuiltins = base.adBlocker.subscriptions.filter { it.builtin && it.id !in incomingIds }
            preservedBuiltins + mapped
        }

        val mergedUserRules = incoming.userRules.map {
            UserRuleEntry(id = it.id, rule = it.rule, enabled = it.enabled, comment = it.comment)
        }

        val existingServers = base.dns.servers.associateBy { it.id }
        val mergedServers = if (incoming.dns.upstreams.isEmpty()) {
            base.dns.servers
        } else {
            val incomingIds = incoming.dns.upstreams.mapTo(mutableSetOf()) { it.id }
            val mapped = incoming.dns.upstreams.map { up ->
                val prev = existingServers[up.id]
                DnsServerPreset(
                    id = up.id,
                    name = up.name,
                    provider = prev?.provider ?: "Imported",
                    description = prev?.description ?: up.endpoint,
                    protocol = up.protocol,
                    endpoint = up.endpoint,
                    bootstrapIp = up.bootstrapIp,
                    custom = prev?.custom ?: true,
                    lastLatencyMs = prev?.lastLatencyMs
                )
            }
            mapped + base.dns.servers.filter { !it.custom && it.id !in incomingIds }
        }

        val existingDnsFilters = base.dns.dnsFilters.associateBy { it.id }
        val mergedDnsFilters = if (incoming.dns.dnsFilters.isEmpty()) {
            base.dns.dnsFilters
        } else {
            val mapped = incoming.dns.dnsFilters.map { df ->
                val prev = existingDnsFilters[df.id]
                DnsFilterList(
                    id = df.id,
                    name = df.name,
                    url = df.url,
                    enabled = df.enabled,
                    builtin = prev?.builtin ?: df.url.startsWith("builtin://"),
                    ruleCount = prev?.ruleCount ?: 0,
                    lastUpdated = prev?.lastUpdated
                )
            }
            val incomingIds = incoming.dns.dnsFilters.mapTo(mutableSetOf()) { it.id }
            base.dns.dnsFilters.filter { it.builtin && it.id !in incomingIds } + mapped
        }

        val ext = incoming.android
        return base.copy(
            adBlocker = base.adBlocker.copy(
                subscriptions = mergedSubs,
                userRules = mergedUserRules,
                allowlist = incoming.allowlist.map { it.trim().lowercase() }.filter { it.isNotEmpty() }.distinct(),
                allowlistInverted = incoming.allowlistInverted
            ),
            dns = base.dns.copy(
                servers = mergedServers,
                selectedServerId = base.dns.selectedServerId.takeIf { id -> mergedServers.any { it.id == id } }
                    ?: mergedServers.first().id,
                dnsFilters = mergedDnsFilters,
                dnsUserRules = incoming.dns.dnsUserRules,
                adGodHome = ext?.adGodHome ?: base.dns.adGodHome
            ),
            stealth = base.stealth.copy(
                enabled = incoming.stealth.enabled,
                blockTrackers = incoming.stealth.blockTrackers,
                stripTrackingParams = incoming.stealth.stripTrackingParams,
                sendDnt = incoming.stealth.sendDnt,
                hideReferer = incoming.stealth.hideReferer,
                blockWebrtc = incoming.stealth.blockWebrtc
            ),
            https = if (ext != null) {
                base.https.copy(
                    browsersOnly = ext.httpsBrowsersOnly,
                    blockQuicForFilteredApps = ext.blockQuic
                )
            } else {
                base.https
            },
            outboundProxy = ext?.outboundProxy ?: base.outboundProxy,
            appPolicies = ext?.appPolicies ?: base.appPolicies,
            webdav = base.webdav
        )
    }

    /**
     * Restores a WebDAV backup while strictly isolating local device-specific settings:
     * webdav, adGodHome, appPolicies, outboundProxy, and https (PROTOCOL.md §10.1 / §10.3).
     */
    fun importFromBackupSchemaV1(jsonText: String, base: AppSettings): AppSettings {
        val merged = importFromSchemaV1(jsonText, base)
        return merged.copy(
            webdav = base.webdav,
            dns = merged.dns.copy(adGodHome = base.dns.adGodHome),
            https = base.https,
            outboundProxy = base.outboundProxy,
            appPolicies = base.appPolicies
        )
    }
}
