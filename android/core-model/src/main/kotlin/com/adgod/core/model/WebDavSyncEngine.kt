package com.adgod.core.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.security.MessageDigest
import java.security.SecureRandom
import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.TreeMap

@Serializable
data class SyncScalar<T>(
    val value: T,
    val updatedAt: String,
    val updatedBy: String
)

@Serializable
data class SyncItem<T>(
    val value: T,
    val updatedAt: String,
    val updatedBy: String,
    val deleted: Boolean = false
)

@Serializable
data class SyncSubscriptionValue(
    val id: String,
    val name: String,
    val url: String,
    val category: FilterCategory = FilterCategory.CUSTOM,
    val enabled: Boolean = true
)

@Serializable
data class SyncUserRuleValue(
    val id: String,
    val rule: String,
    val enabled: Boolean = true,
    val comment: String? = null
)

@Serializable
data class SyncDnsFilterValue(
    val id: String,
    val name: String,
    val url: String,
    val enabled: Boolean = true
)

@Serializable
data class SyncDnsUpstreamValue(
    val id: String,
    val name: String,
    val protocol: DnsProtocol,
    val endpoint: String,
    val bootstrapIp: String? = null
)

@Serializable
data class SyncSubscriptionSection(
    val items: Map<String, SyncItem<SyncSubscriptionValue>> = emptyMap()
)

@Serializable
data class SyncUserRuleSection(
    val items: Map<String, SyncItem<SyncUserRuleValue>> = emptyMap()
)

@Serializable
data class SyncAllowlistSection(
    val items: Map<String, SyncItem<String>> = emptyMap(),
    val inverted: SyncScalar<Boolean>? = null
)

@Serializable
data class SyncDnsFilterSection(
    val items: Map<String, SyncItem<SyncDnsFilterValue>> = emptyMap()
)

@Serializable
data class SyncDnsUserRuleSection(
    val items: Map<String, SyncItem<String>> = emptyMap()
)

@Serializable
data class SyncDnsUpstreamSection(
    val items: Map<String, SyncItem<SyncDnsUpstreamValue>> = emptyMap()
)

@Serializable
data class SyncStealthSection(
    val enabled: SyncScalar<Boolean>? = null,
    val blockTrackers: SyncScalar<Boolean>? = null,
    val stripTrackingParams: SyncScalar<Boolean>? = null,
    val sendDnt: SyncScalar<Boolean>? = null,
    val hideReferer: SyncScalar<Boolean>? = null,
    val blockWebrtc: SyncScalar<Boolean>? = null
)

@Serializable
data class SyncSections(
    val subscriptions: SyncSubscriptionSection = SyncSubscriptionSection(),
    val userRules: SyncUserRuleSection = SyncUserRuleSection(),
    val allowlist: SyncAllowlistSection = SyncAllowlistSection(),
    val dnsFilters: SyncDnsFilterSection = SyncDnsFilterSection(),
    val dnsUserRules: SyncDnsUserRuleSection = SyncDnsUserRuleSection(),
    val dnsUpstreams: SyncDnsUpstreamSection = SyncDnsUpstreamSection(),
    val stealth: SyncStealthSection = SyncStealthSection()
)

@Serializable
data class SyncStateDocument(
    val format: String = WebDavSyncEngine.FORMAT,
    val syncVersion: Int = WebDavSyncEngine.SYNC_VERSION,
    val revision: Long = 0L,
    val updatedAt: String = WebDavSyncEngine.EPOCH_INITIAL_TS,
    val updatedBy: String = "",
    val sourceApp: String = "android",
    val tombstoneRetentionDays: Int = WebDavSyncEngine.DEFAULT_TOMBSTONE_RETENTION_DAYS,
    val sections: SyncSections = SyncSections()
)

@Serializable
data class SyncBaselineStore(
    val remoteFingerprint: String,
    val state: SyncStateDocument,
    val syncedScope: WebDavSyncScope? = null
)

@Serializable
data class WebDavSyncResult(
    val ok: Boolean,
    val revision: Long = 0L,
    val encrypted: Boolean = false,
    val uploaded: Boolean = false,
    val appliedLocal: Boolean = false,
    val pulledChanges: Int = 0,
    val pushedChanges: Int = 0,
    val tombstonesPruned: Int = 0,
    val syncedAt: String = "",
    val remoteFileName: String = "",
    val needsPassword: Boolean = false,
    val error: String? = null
)

data class SyncMergeOutcome(
    val mergedDocument: SyncStateDocument,
    val updatedSettings: AppSettings,
    val shouldUpload: Boolean,
    val appliedLocal: Boolean,
    val pulledChanges: Int,
    val pushedChanges: Int,
    val tombstonesPruned: Int
)

/**
 * Pure Kotlin 3-way baseline + LWW-Element-Set CRDT sync engine aligned with PROTOCOL.md §11.3–§11.5.
 */
object WebDavSyncEngine {
    const val FORMAT = "adgod-sync-state"
    const val SYNC_VERSION = 1
    const val DEFAULT_TOMBSTONE_RETENTION_DAYS = 90
    const val EPOCH_INITIAL_TS = "1970-01-01T00:00:01.000Z"

    private val secureRandom = SecureRandom()
    private val UTC_MS_FORMATTER: DateTimeFormatter =
        DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'").withZone(ZoneOffset.UTC)

    val json: Json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = true
        prettyPrint = false
    }

    fun formatTimestamp(instant: Instant): String = UTC_MS_FORMATTER.format(instant)

    fun generateDeviceId(sourceApp: String = "android"): String {
        val bytes = ByteArray(4).also { secureRandom.nextBytes(it) }
        val hex = bytes.joinToString("") { String.format(Locale.US, "%02x", it) }
        return "${sourceApp.trim().lowercase()}-$hex"
    }

    fun encodeDocument(doc: SyncStateDocument): String =
        json.encodeToString(SyncStateDocument.serializer(), doc)

    fun decodeDocument(rawJson: String): SyncStateDocument {
        val clean = rawJson.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        val parsed = json.decodeFromString(SyncStateDocument.serializer(), clean)
        require(parsed.format == FORMAT) { "Unsupported sync document format: ${parsed.format}" }
        require(parsed.syncVersion == SYNC_VERSION) { "Unsupported syncVersion: ${parsed.syncVersion}" }
        return parsed
    }

    fun encodeBaseline(baseline: SyncBaselineStore): String =
        json.encodeToString(SyncBaselineStore.serializer(), baseline)

    fun decodeBaseline(rawJson: String): SyncBaselineStore {
        val clean = rawJson.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        return json.decodeFromString(SyncBaselineStore.serializer(), clean)
    }

    // ---- Canonical key rules (PROTOCOL.md §11.3) ----

    fun subscriptionKey(url: String, id: String): String {
        val cleanUrl = url.trim().lowercase()
        return cleanUrl.ifEmpty { "id:${id.trim().lowercase()}" }
    }

    fun userRuleKey(rule: String): String = rule.trim()

    fun allowlistKey(domain: String): String = domain.trim().lowercase()

    fun dnsFilterKey(url: String, id: String): String {
        val cleanUrl = url.trim().lowercase()
        return cleanUrl.ifEmpty { "id:${id.trim().lowercase()}" }
    }

    fun dnsUserRuleKey(rule: String): String = rule.trim()

    fun dnsUpstreamKey(protocol: DnsProtocol, endpoint: String): String =
        "${protocolToken(protocol)}|${endpoint.trim()}"

    private fun protocolToken(protocol: DnsProtocol): String = when (protocol) {
        DnsProtocol.DOH -> "doh"
        DnsProtocol.DOT -> "dot"
        DnsProtocol.DOQ -> "doq"
        DnsProtocol.UDP -> "udp"
        DnsProtocol.TCP -> "tcp"
    }

    // ---- Synced content fingerprint for local debounce watcher ----

    fun syncedContentFingerprint(settings: AppSettings, scope: WebDavSyncScope): String {
        val parts = StringBuilder()
        if (scope.subscriptions) {
            parts.append("SUB:")
            settings.adBlocker.subscriptions
                .map { sub ->
                    val k = subscriptionKey(sub.url, sub.id)
                    "$k|${sub.id}|${sub.name}|${sub.url}|${sub.category}|${sub.enabled}"
                }
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.userRules) {
            parts.append("UR:")
            settings.adBlocker.userRules
                .map { ur -> "${userRuleKey(ur.rule)}|${ur.id}|${ur.enabled}|${ur.comment?.trim().orEmpty()}" }
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.allowlist) {
            parts.append("AL:${settings.adBlocker.allowlistInverted}\n")
            settings.adBlocker.allowlist
                .map { allowlistKey(it) }
                .filter { it.isNotEmpty() }
                .distinct()
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.dnsFilters) {
            parts.append("DF:")
            settings.dns.dnsFilters
                .map { df -> "${dnsFilterKey(df.url, df.id)}|${df.id}|${df.name}|${df.url}|${df.enabled}" }
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.dnsUserRules) {
            parts.append("DUR:")
            settings.dns.dnsUserRules
                .map { dnsUserRuleKey(it) }
                .filter { it.isNotEmpty() }
                .distinct()
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.dnsUpstreams) {
            parts.append("DU:")
            settings.dns.servers
                .map { up ->
                    "${dnsUpstreamKey(up.protocol, up.endpoint)}|${up.id}|${up.name}|${up.bootstrapIp?.trim().orEmpty()}"
                }
                .sorted()
                .forEach { parts.append(it).append('\n') }
        }
        if (scope.stealth) {
            val st = settings.stealth
            parts.append("ST:${st.enabled}|${st.blockTrackers}|${st.stripTrackingParams}|${st.sendDnt}|${st.hideReferer}|${st.blockWebrtc}\n")
        }
        val md = MessageDigest.getInstance("SHA-256").digest(parts.toString().toByteArray(Charsets.UTF_8))
        return md.joinToString("") { String.format(Locale.US, "%02x", it) }
    }

    /**
     * Masks unchecked sections out of the persisted local baseline so passed-through remote data
     * can never be mistaken for locally-deleted entries if a section is later enabled.
     */
    fun maskBaselineForScope(doc: SyncStateDocument, scope: WebDavSyncScope): SyncStateDocument {
        val s = doc.sections
        return doc.copy(
            sections = SyncSections(
                subscriptions = if (scope.subscriptions) s.subscriptions else SyncSubscriptionSection(),
                userRules = if (scope.userRules) s.userRules else SyncUserRuleSection(),
                allowlist = if (scope.allowlist) s.allowlist else SyncAllowlistSection(),
                dnsFilters = if (scope.dnsFilters) s.dnsFilters else SyncDnsFilterSection(),
                dnsUserRules = if (scope.dnsUserRules) s.dnsUserRules else SyncDnsUserRuleSection(),
                dnsUpstreams = if (scope.dnsUpstreams) s.dnsUpstreams else SyncDnsUpstreamSection(),
                stealth = if (scope.stealth) s.stealth else SyncStealthSection()
            )
        )
    }

    // ---- Main 3-way merge entry point ----

    fun computeSync(
        localSettings: AppSettings,
        baseline: SyncStateDocument?,
        remote: SyncStateDocument?,
        scope: WebDavSyncScope,
        deviceId: String,
        now: Instant = Instant.now(),
        sourceApp: String = "android",
        tombstoneRetentionDays: Int = remote?.tombstoneRetentionDays ?: DEFAULT_TOMBSTONE_RETENTION_DAYS,
        baselineScope: WebDavSyncScope? = null
    ): SyncMergeOutcome {
        val nowIso = formatTimestamp(now)
        val retentionDays = tombstoneRetentionDays.coerceIn(1, 3650)
        val gcCutoff = now.minus(Duration.ofDays(retentionDays.toLong()))

        var prunedTotal = 0
        var pulledTotal = 0
        var pushedTotal = 0
        var remoteDiffers = false

        val localSubBuiltinKeys = localSettings.adBlocker.subscriptions
            .filter { it.builtin || it.url.startsWith("builtin://") }
            .mapTo(mutableSetOf()) { subscriptionKey(it.url, it.id) }
        val localSubsMap = extractSubscriptions(localSettings)
        val mergedSubs = if (scope.subscriptions) {
            val useBaseline = baselineScope?.subscriptions ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localSubsMap,
                baselineItems = if (useBaseline) baseline?.sections?.subscriptions?.items else null,
                remoteItems = remote?.sections?.subscriptions?.items,
                nowIso = nowIso,
                deviceId = deviceId,
                keepTombstonePredicate = { v ->
                    (v.url.startsWith("builtin://") || subscriptionKey(v.url, v.id) in localSubBuiltinKeys) && !v.enabled
                }
            )
            val (merged, pruned) = mergeItemMaps(localBuilt, remote?.sections?.subscriptions?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val stats = diffItemMaps(localBuilt, remote?.sections?.subscriptions?.items.orEmpty(), merged, pruned)
            pulledTotal += stats.pulled
            pushedTotal += stats.pushed
            if (stats.remoteChanged) remoteDiffers = true
            SyncSubscriptionSection(merged)
        } else {
            remote?.sections?.subscriptions ?: SyncSubscriptionSection()
        }

        val localRulesMap = extractUserRules(localSettings)
        val mergedRules = if (scope.userRules) {
            val useBaseline = baselineScope?.userRules ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localRulesMap,
                baselineItems = if (useBaseline) baseline?.sections?.userRules?.items else null,
                remoteItems = remote?.sections?.userRules?.items,
                nowIso = nowIso,
                deviceId = deviceId
            )
            val (merged, pruned) = mergeItemMaps(localBuilt, remote?.sections?.userRules?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val stats = diffItemMaps(localBuilt, remote?.sections?.userRules?.items.orEmpty(), merged, pruned)
            pulledTotal += stats.pulled
            pushedTotal += stats.pushed
            if (stats.remoteChanged) remoteDiffers = true
            SyncUserRuleSection(merged)
        } else {
            remote?.sections?.userRules ?: SyncUserRuleSection()
        }

        val localAllowMap = extractAllowlist(localSettings)
        val mergedAllow = if (scope.allowlist) {
            val useBaseline = baselineScope?.allowlist ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localAllowMap,
                baselineItems = if (useBaseline) baseline?.sections?.allowlist?.items else null,
                remoteItems = remote?.sections?.allowlist?.items,
                nowIso = nowIso,
                deviceId = deviceId
            )
            val (mergedItems, pruned) = mergeItemMaps(localBuilt, remote?.sections?.allowlist?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val itemStats = diffItemMaps(localBuilt, remote?.sections?.allowlist?.items.orEmpty(), mergedItems, pruned)
            pulledTotal += itemStats.pulled
            pushedTotal += itemStats.pushed
            if (itemStats.remoteChanged) remoteDiffers = true

            val localInv = buildLocalScalar(
                value = localSettings.adBlocker.allowlistInverted,
                baselineScalar = if (useBaseline) baseline?.sections?.allowlist?.inverted else null,
                hasRemote = remote != null,
                nowIso = nowIso,
                deviceId = deviceId
            )
            val mergedInv = mergeScalar(localInv, remote?.sections?.allowlist?.inverted)
            val invStats = diffScalar(localInv, remote?.sections?.allowlist?.inverted, mergedInv)
            pulledTotal += invStats.pulled
            pushedTotal += invStats.pushed
            if (invStats.remoteChanged) remoteDiffers = true

            SyncAllowlistSection(items = mergedItems, inverted = mergedInv)
        } else {
            remote?.sections?.allowlist ?: SyncAllowlistSection()
        }

        val localDnsBuiltinKeys = localSettings.dns.dnsFilters
            .filter { it.builtin || it.url.startsWith("builtin://") }
            .mapTo(mutableSetOf()) { dnsFilterKey(it.url, it.id) }
        val localDnsFiltersMap = extractDnsFilters(localSettings)
        val mergedDnsFilters = if (scope.dnsFilters) {
            val useBaseline = baselineScope?.dnsFilters ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localDnsFiltersMap,
                baselineItems = if (useBaseline) baseline?.sections?.dnsFilters?.items else null,
                remoteItems = remote?.sections?.dnsFilters?.items,
                nowIso = nowIso,
                deviceId = deviceId,
                keepTombstonePredicate = { v ->
                    (v.url.startsWith("builtin://") || dnsFilterKey(v.url, v.id) in localDnsBuiltinKeys) && !v.enabled
                }
            )
            val (merged, pruned) = mergeItemMaps(localBuilt, remote?.sections?.dnsFilters?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val stats = diffItemMaps(localBuilt, remote?.sections?.dnsFilters?.items.orEmpty(), merged, pruned)
            pulledTotal += stats.pulled
            pushedTotal += stats.pushed
            if (stats.remoteChanged) remoteDiffers = true
            SyncDnsFilterSection(merged)
        } else {
            remote?.sections?.dnsFilters ?: SyncDnsFilterSection()
        }

        val localDnsRulesMap = extractDnsUserRules(localSettings)
        val mergedDnsRules = if (scope.dnsUserRules) {
            val useBaseline = baselineScope?.dnsUserRules ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localDnsRulesMap,
                baselineItems = if (useBaseline) baseline?.sections?.dnsUserRules?.items else null,
                remoteItems = remote?.sections?.dnsUserRules?.items,
                nowIso = nowIso,
                deviceId = deviceId
            )
            val (merged, pruned) = mergeItemMaps(localBuilt, remote?.sections?.dnsUserRules?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val stats = diffItemMaps(localBuilt, remote?.sections?.dnsUserRules?.items.orEmpty(), merged, pruned)
            pulledTotal += stats.pulled
            pushedTotal += stats.pushed
            if (stats.remoteChanged) remoteDiffers = true
            SyncDnsUserRuleSection(merged)
        } else {
            remote?.sections?.dnsUserRules ?: SyncDnsUserRuleSection()
        }

        val localUpstreamsMap = extractDnsUpstreams(localSettings)
        val mergedUpstreams = if (scope.dnsUpstreams) {
            val useBaseline = baselineScope?.dnsUpstreams ?: true
            val localBuilt = buildLocalItemMap(
                localValues = localUpstreamsMap,
                baselineItems = if (useBaseline) baseline?.sections?.dnsUpstreams?.items else null,
                remoteItems = remote?.sections?.dnsUpstreams?.items,
                nowIso = nowIso,
                deviceId = deviceId
            )
            val (merged, pruned) = mergeItemMaps(localBuilt, remote?.sections?.dnsUpstreams?.items.orEmpty(), gcCutoff)
            prunedTotal += pruned
            val stats = diffItemMaps(localBuilt, remote?.sections?.dnsUpstreams?.items.orEmpty(), merged, pruned)
            pulledTotal += stats.pulled
            pushedTotal += stats.pushed
            if (stats.remoteChanged) remoteDiffers = true
            SyncDnsUpstreamSection(merged)
        } else {
            remote?.sections?.dnsUpstreams ?: SyncDnsUpstreamSection()
        }

        val mergedStealth = if (scope.stealth) {
            val useBaseline = baselineScope?.stealth ?: true
            val hasRemote = remote != null
            val b = if (useBaseline) baseline?.sections?.stealth else null
            val r = remote?.sections?.stealth
            val s = localSettings.stealth

            fun mergeBool(
                value: Boolean,
                bs: SyncScalar<Boolean>?,
                rs: SyncScalar<Boolean>?
            ): SyncScalar<Boolean> {
                val ls = buildLocalScalar(value, bs, hasRemote, nowIso, deviceId)
                val ms = mergeScalar(ls, rs)!!
                val st = diffScalar(ls, rs, ms)
                pulledTotal += st.pulled
                pushedTotal += st.pushed
                if (st.remoteChanged) remoteDiffers = true
                return ms
            }

            SyncStealthSection(
                enabled = mergeBool(s.enabled, b?.enabled, r?.enabled),
                blockTrackers = mergeBool(s.blockTrackers, b?.blockTrackers, r?.blockTrackers),
                stripTrackingParams = mergeBool(s.stripTrackingParams, b?.stripTrackingParams, r?.stripTrackingParams),
                sendDnt = mergeBool(s.sendDnt, b?.sendDnt, r?.sendDnt),
                hideReferer = mergeBool(s.hideReferer, b?.hideReferer, r?.hideReferer),
                blockWebrtc = mergeBool(s.blockWebrtc, b?.blockWebrtc, r?.blockWebrtc)
            )
        } else {
            remote?.sections?.stealth ?: SyncStealthSection()
        }

        val mergedSections = SyncSections(
            subscriptions = mergedSubs,
            userRules = mergedRules,
            allowlist = mergedAllow,
            dnsFilters = mergedDnsFilters,
            dnsUserRules = mergedDnsRules,
            dnsUpstreams = mergedUpstreams,
            stealth = mergedStealth
        )

        val shouldUpload = remote == null || remoteDiffers
        val nextRevision = if (shouldUpload) (remote?.revision ?: 0L) + 1L else (remote?.revision ?: 0L)
        val mergedDoc = SyncStateDocument(
            format = FORMAT,
            syncVersion = SYNC_VERSION,
            revision = nextRevision,
            updatedAt = if (shouldUpload) nowIso else (remote?.updatedAt ?: nowIso),
            updatedBy = if (shouldUpload) deviceId else (remote?.updatedBy ?: deviceId),
            sourceApp = if (shouldUpload) sourceApp else (remote?.sourceApp ?: sourceApp),
            tombstoneRetentionDays = retentionDays,
            sections = mergedSections
        )

        val updatedSettings = applyToLocalSettings(localSettings, mergedSections, scope)
        val appliedLocal = updatedSettings != localSettings

        return SyncMergeOutcome(
            mergedDocument = mergedDoc,
            updatedSettings = updatedSettings,
            shouldUpload = shouldUpload,
            appliedLocal = appliedLocal,
            pulledChanges = pulledTotal,
            pushedChanges = pushedTotal,
            tombstonesPruned = prunedTotal
        )
    }

    // ---- Internal extraction & normalization ----

    private fun extractSubscriptions(settings: AppSettings): Map<String, SyncSubscriptionValue> {
        val out = LinkedHashMap<String, SyncSubscriptionValue>()
        for (sub in settings.adBlocker.subscriptions) {
            val k = subscriptionKey(sub.url, sub.id)
            out.putIfAbsent(
                k,
                SyncSubscriptionValue(
                    id = sub.id.trim(),
                    name = sub.name.trim(),
                    url = sub.url.trim(),
                    category = sub.category,
                    enabled = sub.enabled
                )
            )
        }
        return out
    }

    private fun extractUserRules(settings: AppSettings): Map<String, SyncUserRuleValue> {
        val out = LinkedHashMap<String, SyncUserRuleValue>()
        for (ur in settings.adBlocker.userRules) {
            val cleanRule = ur.rule.trim()
            if (cleanRule.isEmpty()) continue
            val k = userRuleKey(cleanRule)
            out.putIfAbsent(
                k,
                SyncUserRuleValue(
                    id = ur.id.trim(),
                    rule = cleanRule,
                    enabled = ur.enabled,
                    comment = ur.comment?.trim()?.takeIf { it.isNotEmpty() }
                )
            )
        }
        return out
    }

    private fun extractAllowlist(settings: AppSettings): Map<String, String> {
        val out = LinkedHashMap<String, String>()
        for (d in settings.adBlocker.allowlist) {
            val clean = allowlistKey(d)
            if (clean.isEmpty()) continue
            out.putIfAbsent(clean, clean)
        }
        return out
    }

    private fun extractDnsFilters(settings: AppSettings): Map<String, SyncDnsFilterValue> {
        val out = LinkedHashMap<String, SyncDnsFilterValue>()
        for (df in settings.dns.dnsFilters) {
            val k = dnsFilterKey(df.url, df.id)
            out.putIfAbsent(
                k,
                SyncDnsFilterValue(
                    id = df.id.trim(),
                    name = df.name.trim(),
                    url = df.url.trim(),
                    enabled = df.enabled
                )
            )
        }
        return out
    }

    private fun extractDnsUserRules(settings: AppSettings): Map<String, String> {
        val out = LinkedHashMap<String, String>()
        for (r in settings.dns.dnsUserRules) {
            val clean = dnsUserRuleKey(r)
            if (clean.isEmpty()) continue
            out.putIfAbsent(clean, clean)
        }
        return out
    }

    private fun extractDnsUpstreams(settings: AppSettings): Map<String, SyncDnsUpstreamValue> {
        val out = LinkedHashMap<String, SyncDnsUpstreamValue>()
        for (srv in settings.dns.servers) {
            val k = dnsUpstreamKey(srv.protocol, srv.endpoint)
            out.putIfAbsent(
                k,
                SyncDnsUpstreamValue(
                    id = srv.id.trim(),
                    name = srv.name.trim(),
                    protocol = srv.protocol,
                    endpoint = srv.endpoint.trim(),
                    bootstrapIp = srv.bootstrapIp?.trim()?.takeIf { it.isNotEmpty() }
                )
            )
        }
        return out
    }

    // ---- LWW-Element-Set helpers ----

    private fun <T> buildLocalItemMap(
        localValues: Map<String, T>,
        baselineItems: Map<String, SyncItem<T>>?,
        remoteItems: Map<String, SyncItem<T>>?,
        nowIso: String,
        deviceId: String,
        keepTombstonePredicate: ((T) -> Boolean)? = null
    ): Map<String, SyncItem<T>> {
        val out = TreeMap<String, SyncItem<T>>()
        if (baselineItems == null) {
            // First sync: anti-resurrection rule per PROTOCOL.md §11.4
            for ((k, v) in localValues) {
                val existsOnRemote = remoteItems != null && remoteItems.containsKey(k)
                val ts = if (existsOnRemote) EPOCH_INITIAL_TS else nowIso
                out[k] = SyncItem(value = v, updatedAt = ts, updatedBy = deviceId, deleted = false)
            }
            return out
        }

        // Incremental 3-way diff against local baseline
        for ((k, v) in localValues) {
            val prev = baselineItems[k]
            out[k] = when {
                prev == null -> SyncItem(value = v, updatedAt = nowIso, updatedBy = deviceId, deleted = false)
                prev.deleted -> {
                    // Built-in entries degraded to enabled=false must keep their remote tombstone
                    // until the user explicitly re-enables them.
                    if (keepTombstonePredicate?.invoke(v) == true) {
                        prev
                    } else {
                        SyncItem(value = v, updatedAt = nowIso, updatedBy = deviceId, deleted = false)
                    }
                }
                prev.value == v -> prev
                else -> SyncItem(value = v, updatedAt = nowIso, updatedBy = deviceId, deleted = false)
            }
        }
        for ((k, prev) in baselineItems) {
            if (!localValues.containsKey(k)) {
                out[k] = if (prev.deleted) {
                    prev
                } else {
                    SyncItem(value = prev.value, updatedAt = nowIso, updatedBy = deviceId, deleted = true)
                }
            }
        }
        return out
    }

    private fun <T> buildLocalScalar(
        value: T,
        baselineScalar: SyncScalar<T>?,
        hasRemote: Boolean,
        nowIso: String,
        deviceId: String
    ): SyncScalar<T> {
        if (baselineScalar == null) {
            val ts = if (hasRemote) EPOCH_INITIAL_TS else nowIso
            return SyncScalar(value = value, updatedAt = ts, updatedBy = deviceId)
        }
        return if (baselineScalar.value == value) {
            baselineScalar
        } else {
            SyncScalar(value = value, updatedAt = nowIso, updatedBy = deviceId)
        }
    }

    private fun <T> mergeItemMaps(
        local: Map<String, SyncItem<T>>,
        remote: Map<String, SyncItem<T>>,
        gcCutoff: Instant
    ): Pair<Map<String, SyncItem<T>>, Int> {
        val allKeys = TreeMap<String, Boolean>()
        local.keys.forEach { allKeys[it] = true }
        remote.keys.forEach { allKeys[it] = true }

        val merged = LinkedHashMap<String, SyncItem<T>>()
        var pruned = 0
        for (k in allKeys.keys) {
            val l = local[k]
            val r = remote[k]
            val winner = when {
                l == null -> r!!
                r == null -> l
                else -> pickNewerItem(l, r)
            }
            if (winner.deleted) {
                val ts = runCatching { Instant.parse(winner.updatedAt) }.getOrNull()
                if (ts != null && ts.isBefore(gcCutoff)) {
                    pruned++
                    continue
                }
            }
            merged[k] = winner
        }
        return merged to pruned
    }

    private fun <T> pickNewerItem(a: SyncItem<T>, b: SyncItem<T>): SyncItem<T> {
        val cmpTs = a.updatedAt.compareTo(b.updatedAt)
        if (cmpTs != 0) return if (cmpTs > 0) a else b
        val cmpBy = a.updatedBy.compareTo(b.updatedBy)
        if (cmpBy != 0) return if (cmpBy > 0) a else b
        return if (a.deleted && !b.deleted) a else if (b.deleted && !a.deleted) b else a
    }

    private fun <T> mergeScalar(a: SyncScalar<T>?, b: SyncScalar<T>?): SyncScalar<T>? {
        if (a == null) return b
        if (b == null) return a
        val cmpTs = a.updatedAt.compareTo(b.updatedAt)
        if (cmpTs != 0) return if (cmpTs > 0) a else b
        val cmpBy = a.updatedBy.compareTo(b.updatedBy)
        return if (cmpBy >= 0) a else b
    }

    private data class DiffStats(val pulled: Int, val pushed: Int, val remoteChanged: Boolean)

    private fun <T> diffItemMaps(
        local: Map<String, SyncItem<T>>,
        remote: Map<String, SyncItem<T>>,
        merged: Map<String, SyncItem<T>>,
        prunedInSection: Int
    ): DiffStats {
        var pulled = 0
        var pushed = 0
        var remoteChanged = prunedInSection > 0
        val keys = (local.keys + remote.keys + merged.keys).toSet()
        for (k in keys) {
            val l = local[k]
            val r = remote[k]
            val m = merged[k]
            val lAlive = l != null && !l.deleted
            val rAlive = r != null && !r.deleted
            val mAlive = m != null && !m.deleted

            val sameLocalMerged = (lAlive == mAlive) && (!mAlive || l?.value == m?.value)
            if (!sameLocalMerged) pulled++

            val sameRemoteMerged = (rAlive == mAlive) && (!mAlive || r?.value == m?.value)
            if (!sameRemoteMerged) {
                pushed++
                remoteChanged = true
            }
            if ((r == null) != (m == null) || (r != null && m != null && (r.deleted != m.deleted || r.value != m.value))) {
                remoteChanged = true
            }
        }
        return DiffStats(pulled = pulled, pushed = pushed, remoteChanged = remoteChanged)
    }

    private fun <T> diffScalar(
        local: SyncScalar<T>,
        remote: SyncScalar<T>?,
        merged: SyncScalar<T>?
    ): DiffStats {
        val pulled = if (merged != null && merged.value != local.value) 1 else 0
        val remoteChanged = remote == null || merged == null || remote.value != merged.value
        val pushed = if (remoteChanged) 1 else 0
        return DiffStats(pulled = pulled, pushed = pushed, remoteChanged = remoteChanged)
    }

    // ---- Apply merged sections to local AppSettings with strict isolation ----

    private fun applyToLocalSettings(
        base: AppSettings,
        sections: SyncSections,
        scope: WebDavSyncScope
    ): AppSettings {
        var nextAdBlocker = base.adBlocker
        var nextDns = base.dns
        var nextStealth = base.stealth

        if (scope.subscriptions) {
            val existingByKey = base.adBlocker.subscriptions.associateBy { subscriptionKey(it.url, it.id) }
            val result = ArrayList<FilterSubscription>()
            val seenKeys = HashSet<String>()

            // Keep existing order for surviving items and enforce builtin tombstone downgrade protection.
            for (localSub in base.adBlocker.subscriptions) {
                val k = subscriptionKey(localSub.url, localSub.id)
                seenKeys.add(k)
                val item = sections.subscriptions.items[k]
                if (item == null) {
                    result.add(localSub)
                } else if (item.deleted) {
                    if (localSub.builtin || localSub.url.startsWith("builtin://")) {
                        result.add(localSub.copy(enabled = false))
                    }
                } else {
                    val v = item.value
                    result.add(
                        localSub.copy(
                            name = v.name.ifBlank { localSub.name },
                            url = v.url.ifBlank { localSub.url },
                            category = v.category,
                            enabled = v.enabled
                        )
                    )
                }
            }
            for ((k, item) in sections.subscriptions.items) {
                if (k in seenKeys || item.deleted) continue
                val v = item.value
                val prev = existingByKey[k]
                result.add(
                    FilterSubscription(
                        id = v.id.ifBlank { "sync-${k.hashCode().toUInt().toString(16)}" },
                        name = v.name.ifBlank { v.url },
                        description = prev?.description ?: "",
                        category = v.category,
                        url = v.url,
                        enabled = v.enabled,
                        builtin = prev?.builtin ?: v.url.startsWith("builtin://"),
                        ruleCount = prev?.ruleCount ?: 0,
                        lastUpdated = prev?.lastUpdated,
                        lastError = prev?.lastError
                    )
                )
            }
            nextAdBlocker = nextAdBlocker.copy(subscriptions = result)
        }

        if (scope.userRules) {
            val result = ArrayList<UserRuleEntry>()
            val seenKeys = HashSet<String>()
            for (localRule in base.adBlocker.userRules) {
                val k = userRuleKey(localRule.rule)
                if (k.isEmpty() || !seenKeys.add(k)) continue
                val item = sections.userRules.items[k]
                if (item == null) {
                    result.add(localRule)
                } else if (!item.deleted) {
                    val v = item.value
                    result.add(
                        localRule.copy(
                            id = v.id.ifBlank { localRule.id },
                            rule = v.rule.trim(),
                            enabled = v.enabled,
                            comment = v.comment?.trim()?.takeIf { it.isNotEmpty() }
                        )
                    )
                }
            }
            for ((k, item) in sections.userRules.items) {
                if (k in seenKeys || item.deleted) continue
                val v = item.value
                result.add(
                    UserRuleEntry(
                        id = v.id.ifBlank { "sync-${k.hashCode().toUInt().toString(16)}" },
                        rule = v.rule.trim(),
                        enabled = v.enabled,
                        comment = v.comment?.trim()?.takeIf { it.isNotEmpty() }
                    )
                )
            }
            nextAdBlocker = nextAdBlocker.copy(userRules = result)
        }

        if (scope.allowlist) {
            val result = ArrayList<String>()
            val seen = HashSet<String>()
            for (d in base.adBlocker.allowlist) {
                val k = allowlistKey(d)
                if (k.isEmpty() || !seen.add(k)) continue
                val item = sections.allowlist.items[k]
                if (item == null || !item.deleted) {
                    result.add(k)
                }
            }
            for ((k, item) in sections.allowlist.items) {
                if (k in seen || item.deleted) continue
                val clean = allowlistKey(item.value)
                if (clean.isNotEmpty() && seen.add(clean)) {
                    result.add(clean)
                }
            }
            nextAdBlocker = nextAdBlocker.copy(
                allowlist = result,
                allowlistInverted = sections.allowlist.inverted?.value ?: base.adBlocker.allowlistInverted
            )
        }

        if (scope.dnsFilters) {
            val existingByKey = base.dns.dnsFilters.associateBy { dnsFilterKey(it.url, it.id) }
            val result = ArrayList<DnsFilterList>()
            val seenKeys = HashSet<String>()
            for (localDf in base.dns.dnsFilters) {
                val k = dnsFilterKey(localDf.url, localDf.id)
                seenKeys.add(k)
                val item = sections.dnsFilters.items[k]
                if (item == null) {
                    result.add(localDf)
                } else if (item.deleted) {
                    if (localDf.builtin || localDf.url.startsWith("builtin://")) {
                        result.add(localDf.copy(enabled = false))
                    }
                } else {
                    val v = item.value
                    result.add(
                        localDf.copy(
                            name = v.name.ifBlank { localDf.name },
                            url = v.url.ifBlank { localDf.url },
                            enabled = v.enabled
                        )
                    )
                }
            }
            for ((k, item) in sections.dnsFilters.items) {
                if (k in seenKeys || item.deleted) continue
                val v = item.value
                val prev = existingByKey[k]
                result.add(
                    DnsFilterList(
                        id = v.id.ifBlank { "sync-${k.hashCode().toUInt().toString(16)}" },
                        name = v.name.ifBlank { v.url },
                        url = v.url,
                        enabled = v.enabled,
                        builtin = prev?.builtin ?: v.url.startsWith("builtin://"),
                        ruleCount = prev?.ruleCount ?: 0,
                        lastUpdated = prev?.lastUpdated
                    )
                )
            }
            nextDns = nextDns.copy(dnsFilters = result)
        }

        if (scope.dnsUserRules) {
            val result = ArrayList<String>()
            val seen = HashSet<String>()
            for (r in base.dns.dnsUserRules) {
                val k = dnsUserRuleKey(r)
                if (k.isEmpty() || !seen.add(k)) continue
                val item = sections.dnsUserRules.items[k]
                if (item == null || !item.deleted) {
                    result.add(k)
                }
            }
            for ((k, item) in sections.dnsUserRules.items) {
                if (k in seen || item.deleted) continue
                val clean = dnsUserRuleKey(item.value)
                if (clean.isNotEmpty() && seen.add(clean)) {
                    result.add(clean)
                }
            }
            nextDns = nextDns.copy(dnsUserRules = result)
        }

        if (scope.dnsUpstreams) {
            val existingByKey = base.dns.servers.associateBy { dnsUpstreamKey(it.protocol, it.endpoint) }
            val result = ArrayList<DnsServerPreset>()
            val seenKeys = HashSet<String>()
            for (localSrv in base.dns.servers) {
                val k = dnsUpstreamKey(localSrv.protocol, localSrv.endpoint)
                seenKeys.add(k)
                val item = sections.dnsUpstreams.items[k]
                if (item == null) {
                    result.add(localSrv)
                } else if (!item.deleted) {
                    val v = item.value
                    result.add(
                        localSrv.copy(
                            name = v.name.ifBlank { localSrv.name },
                            protocol = v.protocol,
                            endpoint = v.endpoint.trim(),
                            bootstrapIp = v.bootstrapIp?.trim()?.takeIf { it.isNotEmpty() }
                        )
                    )
                }
            }
            for ((k, item) in sections.dnsUpstreams.items) {
                if (k in seenKeys || item.deleted) continue
                val v = item.value
                val prev = existingByKey[k]
                result.add(
                    DnsServerPreset(
                        id = v.id.ifBlank { "sync-${k.hashCode().toUInt().toString(16)}" },
                        name = v.name.ifBlank { v.endpoint },
                        provider = prev?.provider ?: "Synced",
                        description = prev?.description ?: v.endpoint,
                        protocol = v.protocol,
                        endpoint = v.endpoint.trim(),
                        bootstrapIp = v.bootstrapIp?.trim()?.takeIf { it.isNotEmpty() },
                        custom = prev?.custom ?: true,
                        lastLatencyMs = prev?.lastLatencyMs,
                        allowInsecureTls = prev?.allowInsecureTls ?: false
                    )
                )
            }
            if (result.isNotEmpty()) {
                val nextSelected = base.dns.selectedServerId.takeIf { id -> result.any { it.id == id } }
                    ?: result.first().id
                nextDns = nextDns.copy(servers = result, selectedServerId = nextSelected)
            }
        }

        if (scope.stealth) {
            val st = sections.stealth
            nextStealth = nextStealth.copy(
                enabled = st.enabled?.value ?: base.stealth.enabled,
                blockTrackers = st.blockTrackers?.value ?: base.stealth.blockTrackers,
                stripTrackingParams = st.stripTrackingParams?.value ?: base.stealth.stripTrackingParams,
                sendDnt = st.sendDnt?.value ?: base.stealth.sendDnt,
                hideReferer = st.hideReferer?.value ?: base.stealth.hideReferer,
                blockWebrtc = st.blockWebrtc?.value ?: base.stealth.blockWebrtc
            )
        }

        // Strict isolation: never touch webdav, appPolicies, outboundProxy, https, general,
        // browsingSecurity, or dns.adGodHome.
        return base.copy(
            adBlocker = nextAdBlocker,
            dns = nextDns,
            stealth = nextStealth
        )
    }
}
