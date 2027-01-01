package com.adgod.android

import android.app.Application
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build
import androidx.core.content.ContextCompat
import com.adgod.android.data.AndroidSqliteExecutor
import com.adgod.android.data.InstalledAppInfo
import com.adgod.android.data.InstalledAppsRepository
import com.adgod.android.service.AdGodVpnService
import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.prefs.SettingsRepository
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.AdBlockEngine
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.DnsFilterEngine
import com.adgod.core.engine.FilterSource
import com.adgod.core.engine.FilterUpdater
import com.adgod.core.engine.KotlinAdBlockEngine
import com.adgod.core.engine.KotlinDnsFilterEngine
import com.adgod.core.model.AppSettings
import com.adgod.core.model.CrossPlatformConfigCodec
import com.adgod.core.model.FilterCategory
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.model.StatKind
import com.adgod.core.model.StatRange
import com.adgod.core.model.StatisticsBundle
import com.adgod.core.model.WebDavSettings
import com.adgod.core.model.WebDavPaths
import com.adgod.core.model.WebDavSyncEngine
import com.adgod.core.model.WebDavSyncResult
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.dns.DnsCache
import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.dns.DnsUpstreamClient
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.proxy.OutboundDialer
import com.adgod.core.net.proxy.TcpConnectionHandler
import com.adgod.core.net.webdav.WebDavClient
import com.adgod.core.net.webdav.WebDavCrypto
import com.adgod.core.net.webdav.WebDavSyncClient
import com.adgod.core.net.webdav.WebDavUploadResult
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext
import java.io.File
import java.lang.ref.WeakReference
import java.net.DatagramSocket
import java.net.Socket
import java.time.Duration
import java.time.Instant
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

enum class EngineStatus {
    STOPPED,
    STARTING,
    RUNNING,
    LOCAL_PROXY_RUNNING
}

data class ProtectionRuntimeState(
    val status: EngineStatus = EngineStatus.STOPPED,
    val adRuleCount: Int = 0,
    val dnsRuleCount: Int = 0,
    val threatCount: Int = 0,
    val dnsCacheSize: Int = 0,
    val stats24h: StatisticsBundle = StatisticsBundle(),
    val detectedProxyApps: List<InstalledAppInfo> = emptyList(),
    val isUpdatingFilters: Boolean = false,
    val lastError: String? = null
)

class AppContainer(val context: Context) {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    val settingsRepository = SettingsRepository(File(context.filesDir, "settings.json"))
    val statsExecutor = AndroidSqliteExecutor(context)
    val statsStore = StatsSqlStore(statsExecutor)
    val logBus = FilteringLogBus(maxEntries = 2500)

    // Bounded async writer keeps SQLite disk transactions off packet/DNS hot paths.
    private val statsWriteExecutor = ThreadPoolExecutor(
        1,
        1,
        0L,
        TimeUnit.MILLISECONDS,
        ArrayBlockingQueue(2048),
        { r -> Thread(r, "adgod-stats-writer").apply { isDaemon = true } },
        ThreadPoolExecutor.DiscardOldestPolicy()
    )

    private val asyncStatsRecorder: (StatKind, String, String, String, String, String, Long) -> Unit =
        { kind, company, category, appName, pkg, domain, bytesSaved ->
            runCatching {
                statsWriteExecutor.execute {
                    runCatching { statsStore.record(kind, company, category, appName, pkg, domain, bytesSaved) }
                }
            }
        }

    val adBlockEngine: AdBlockEngine = KotlinAdBlockEngine()
    val dnsFilterEngine: DnsFilterEngine = KotlinDnsFilterEngine()
    val browsingSecurityEngine = BrowsingSecurityEngine()
    val filterUpdater = FilterUpdater(File(context.filesDir, "filters"))

    val caManager = RootCaManager(context.filesDir)
    val leafCertCache = LeafCertCache(caManager)
    val pinnedBypassStore = PinnedBypassStore(File(context.filesDir, "pinned_bypass.json"))
    val dnsCache = DnsCache(maxSize = settingsRepository.current().dns.cacheSize)

    val installedAppsRepo = InstalledAppsRepository(context)

    @Volatile
    var vpnSocketProtector: SocketProtector = SocketProtector.NOOP

    @Volatile
    var activeVpnService: WeakReference<AdGodVpnService>? = null

    @Volatile
    var networkState: Triple<Boolean, Boolean, Boolean> = Triple(true, false, true)

    @Volatile
    var systemFallbackDnsIps: List<String> = emptyList()

    private val delegatingProtector = object : SocketProtector {
        override fun protect(socket: Socket): Boolean = vpnSocketProtector.protect(socket)
        override fun protect(datagram: DatagramSocket): Boolean = vpnSocketProtector.protect(datagram)
    }

    val dnsUpstreamClient = DnsUpstreamClient(delegatingProtector)
    val outboundDialer = OutboundDialer(delegatingProtector)
    val webDavClient = WebDavClient(delegatingProtector)
    val webDavSyncClient = WebDavSyncClient(webDavClient)
    private val syncBaselineFile = File(context.filesDir, "webdav_sync_baseline.json")
    private val webDavBackupMutex = Mutex()

    @Volatile
    private var lastAutoBackupAttemptMs: Long = 0L

    @Volatile
    private var nextAutoSyncAllowedMs: Long = 0L

    @Volatile
    private var lastObservedSyncFingerprint: String = ""

    @Volatile
    private var syncDebounceJob: Job? = null

    val dnsPipeline = DnsPipeline(
        settingsProvider = { settingsRepository.current() },
        dnsFilterEngine = dnsFilterEngine,
        browsingSecurityEngine = browsingSecurityEngine,
        dnsCache = dnsCache,
        upstreamClient = dnsUpstreamClient,
        statsStore = statsStore,
        logBus = logBus,
        fallbackServersProvider = {
            val sys = systemFallbackDnsIps.mapIndexed { idx, ip ->
                val endpoint = if (ip.contains(':')) "[$ip]:53" else "$ip:53"
                com.adgod.core.model.DnsServerPreset(
                    id = "system-dns-$idx",
                    name = "System DNS ($ip)",
                    provider = "System",
                    protocol = com.adgod.core.model.DnsProtocol.UDP,
                    endpoint = endpoint,
                    bootstrapIp = ip
                )
            }
            sys + DnsPipeline.defaultFallbackServers()
        },
        statsRecorder = asyncStatsRecorder
    )

    val tcpConnectionHandler = TcpConnectionHandler(
        settingsProvider = { settingsRepository.current() },
        adBlockEngine = adBlockEngine,
        browsingSecurityEngine = browsingSecurityEngine,
        leafCertCache = leafCertCache,
        pinnedBypassStore = pinnedBypassStore,
        outboundDialer = outboundDialer,
        statsStore = statsStore,
        logBus = logBus,
        caInstalledProvider = { caManager.certFile.isFile },
        networkStateProvider = { networkState },
        statsRecorder = asyncStatsRecorder
    )

    private val _runtime = MutableStateFlow(ProtectionRuntimeState())
    val runtime: StateFlow<ProtectionRuntimeState> = _runtime.asStateFlow()

    init {
        scope.launch {
            reloadAllEngines()
            refreshDetectedProxyApps()
            refreshStatsLoop()
        }
        scope.launch {
            autoBackupLoop()
        }
        scope.launch {
            autoSyncLoop()
        }
        scope.launch {
            observeLocalChangesForSync()
        }
    }

    fun readAssetText(name: String): String = runCatching {
        context.assets.open(name).bufferedReader().use { it.readText() }
    }.getOrDefault("")

    suspend fun reloadAllEngines() = withContext(Dispatchers.Default) {
        val cfg = settingsRepository.current()
        val adSources = ArrayList<FilterSource>()
        for (sub in cfg.adBlocker.subscriptions) {
            if (!sub.enabled) continue
            val content = if (sub.builtin || sub.url.startsWith("builtin://")) {
                readAssetText("starter_filters.txt")
            } else {
                filterUpdater.readCachedFilter(sub.id).orEmpty()
            }
            if (content.isNotBlank()) {
                adSources.add(FilterSource(sub.id, sub.name, sub.category, content))
            }
        }
        val adCount = if (cfg.adBlocker.enabled) {
            adBlockEngine.reload(
                sources = adSources,
                userRules = cfg.adBlocker.userRules,
                allowlist = cfg.adBlocker.allowlist,
                allowlistInverted = cfg.adBlocker.allowlistInverted
            )
        } else {
            adBlockEngine.reload(emptyList(), emptyList(), emptyList(), false)
        }

        val dnsSources = ArrayList<Pair<String, String>>()
        for (df in cfg.dns.dnsFilters) {
            if (!df.enabled) continue
            val content = if (df.builtin || df.url.startsWith("builtin://")) {
                readAssetText("starter_dns_filters.txt")
            } else {
                filterUpdater.readCachedDnsFilter(df.id).orEmpty()
            }
            if (content.isNotBlank()) {
                dnsSources.add(df.name to content)
            }
        }
        val dnsCount = dnsFilterEngine.reload(dnsSources, cfg.dns.dnsUserRules)
        val threatCount = browsingSecurityEngine.reload(
            builtinContent = readAssetText("starter_threats.txt"),
            remoteContent = filterUpdater.readCachedThreats()
        )

        // Update builtin rule counts in state snapshot for display
        val stats24 = runCatching { statsStore.queryBundle(StatRange.H24) }.getOrDefault(StatisticsBundle())
        _runtime.value = _runtime.value.copy(
            adRuleCount = adCount,
            dnsRuleCount = dnsCount,
            threatCount = threatCount,
            dnsCacheSize = dnsCache.size(),
            stats24h = stats24
        )
    }

    suspend fun refreshDetectedProxyApps() {
        val apps = installedAppsRepo.loadAllApps()
        _runtime.value = _runtime.value.copy(detectedProxyApps = apps.filter { it.isKnownProxy })
    }

    suspend fun updateAllSubscriptions() {
        if (_runtime.value.isUpdatingFilters) return
        _runtime.value = _runtime.value.copy(isUpdatingFilters = true, lastError = null)
        try {
            val cfg = settingsRepository.current()
            val updatedSubs = cfg.adBlocker.subscriptions.map { sub ->
                if (!sub.enabled || sub.builtin) sub
                else {
                    val res = filterUpdater.updateSubscription(sub)
                    if (res.success) {
                        sub.copy(ruleCount = res.ruleCount, lastUpdated = res.updatedAt, lastError = null)
                    } else {
                        sub.copy(lastError = res.error)
                    }
                }
            }
            val updatedDns = cfg.dns.dnsFilters.map { df ->
                if (!df.enabled || df.builtin) df
                else {
                    val res = filterUpdater.updateDnsFilter(df)
                    if (res.success) df.copy(ruleCount = res.ruleCount, lastUpdated = res.updatedAt) else df
                }
            }
            val threatRes = filterUpdater.updateThreatList(cfg.browsingSecurity.threatListUrl)
            settingsRepository.update { cur ->
                cur.copy(
                    adBlocker = cur.adBlocker.copy(subscriptions = updatedSubs),
                    dns = cur.dns.copy(dnsFilters = updatedDns),
                    browsingSecurity = if (threatRes.success) {
                        cur.browsingSecurity.copy(
                            lastUpdated = threatRes.updatedAt,
                            threatCount = threatRes.ruleCount
                        )
                    } else cur.browsingSecurity
                )
            }
            reloadAllEngines()
        } catch (e: Exception) {
            _runtime.value = _runtime.value.copy(lastError = e.message)
        } finally {
            _runtime.value = _runtime.value.copy(isUpdatingFilters = false)
        }
    }

    fun addQuickRule(rule: String, comment: String? = null) {
        val clean = rule.trim()
        if (clean.isEmpty()) return
        settingsRepository.update { cur ->
            if (cur.adBlocker.userRules.any { it.rule == clean }) cur
            else cur.copy(
                adBlocker = cur.adBlocker.copy(
                    userRules = listOf(
                        com.adgod.core.model.UserRuleEntry(
                            id = java.util.UUID.randomUUID().toString(),
                            rule = clean,
                            enabled = true,
                            comment = comment
                        )
                    ) + cur.adBlocker.userRules
                )
            )
        }
        scope.launch { reloadAllEngines() }
    }

    fun allowDomain(domain: String) {
        val clean = com.adgod.core.engine.DomainUtils.normalizeHost(domain)
        if (clean.isEmpty()) return
        settingsRepository.update { cur ->
            val nextAllow = (cur.adBlocker.allowlist + clean).distinct()
            cur.copy(adBlocker = cur.adBlocker.copy(allowlist = nextAllow))
        }
        scope.launch { reloadAllEngines() }
    }

    fun updateEngineStatus(status: EngineStatus, error: String? = null) {
        _runtime.value = _runtime.value.copy(status = status, lastError = error)
    }

    fun updateSettingsAndReload(transform: (AppSettings) -> AppSettings) {
        settingsRepository.update(transform)
        scope.launch {
            runCatching { reloadAllEngines() }
            if (settingsRepository.current().protectionEnabled) {
                refreshVpnNotificationInProcess()
            }
        }
    }

    fun refreshVpnNotificationInProcess() {
        runCatching { activeVpnService?.get()?.refreshNotificationFromProcess() }
    }

    fun requestStartProtection(needsVpnPermissionCallback: (Intent) -> Unit): Boolean {
        val cfg = settingsRepository.current()
        if (cfg.outboundProxy.conflictMode != ProxyConflictMode.LOCAL_PROXY_ONLY) {
            val prep = runCatching { VpnService.prepare(context) }.getOrNull()
            if (prep != null) {
                needsVpnPermissionCallback(prep)
                return false
            }
        }
        startProtectionService()
        return true
    }

    fun startProtectionService() {
        settingsRepository.update { it.copy(protectionEnabled = true) }
        updateEngineStatus(EngineStatus.STARTING)
        val intent = Intent(context, AdGodVpnService::class.java).apply {
            action = AdGodVpnService.ACTION_START
        }
        runCatching {
            ContextCompat.startForegroundService(context, intent)
        }.onFailure { err ->
            settingsRepository.update { it.copy(protectionEnabled = false) }
            updateEngineStatus(EngineStatus.STOPPED, err.message ?: "Unable to start protection service")
        }
    }

    fun stopProtectionService() {
        settingsRepository.update { it.copy(protectionEnabled = false) }
        val svc = activeVpnService?.get()
        if (svc != null) {
            runCatching { svc.stopProtectionFromProcess() }
        } else {
            runCatching { context.stopService(Intent(context, AdGodVpnService::class.java)) }
        }
        updateEngineStatus(EngineStatus.STOPPED)
    }

    fun refreshStatsNow() {
        val stats24 = runCatching { statsStore.queryBundle(StatRange.H24) }.getOrDefault(StatisticsBundle())
        _runtime.value = _runtime.value.copy(stats24h = stats24, dnsCacheSize = dnsCache.size())
    }

    private suspend fun refreshStatsLoop() {
        while (scope.isActive) {
            refreshStatsNow()
            delay(2500L)
        }
    }

    suspend fun performWebDavBackup(draftSettings: WebDavSettings? = null): Result<WebDavUploadResult> {
        if (!webDavBackupMutex.tryLock()) {
            return Result.failure(IllegalStateException("WebDAV backup already in progress"))
        }
        return try {
            val currentSettings = settingsRepository.current()
            val effectiveWebDav = draftSettings ?: currentSettings.webdav
            val payload = CrossPlatformConfigCodec.exportForBackupSchemaV1(currentSettings)
            val result = webDavClient.uploadBackup(
                settings = effectiveWebDav,
                plaintextPayloadJson = payload,
                sourceApp = "android"
            )
            result.fold(
                onSuccess = { uploaded ->
                    settingsRepository.update { cur ->
                        cur.copy(
                            webdav = cur.webdav.copy(
                                lastBackupAt = uploaded.uploadedAt,
                                lastBackupStatus = "ok",
                                lastBackupError = null
                            )
                        )
                    }
                },
                onFailure = { err ->
                    settingsRepository.update { cur ->
                        cur.copy(
                            webdav = cur.webdav.copy(
                                lastBackupStatus = "error",
                                lastBackupError = err.message ?: "Backup failed"
                            )
                        )
                    }
                }
            )
            result
        } finally {
            webDavBackupMutex.unlock()
        }
    }

    suspend fun restoreWebDavBackup(
        fileName: String,
        decryptionPassword: String?,
        draftSettings: WebDavSettings? = null
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val cfg = draftSettings ?: settingsRepository.current().webdav
            val raw = webDavClient.downloadBackup(cfg, fileName).getOrThrow()
            val isEncrypted = fileName.endsWith(".adgod.enc.json", ignoreCase = true) ||
                WebDavCrypto.isEncryptedEnvelope(raw)
            val plainJson = if (isEncrypted) {
                val pwd = decryptionPassword?.takeIf { it.isNotEmpty() }
                    ?: cfg.encryptionPassword.takeIf { it.isNotEmpty() }
                    ?: error("Decryption password is required")
                WebDavCrypto.decrypt(raw, pwd).getOrThrow()
            } else {
                raw
            }
            val parsed = CrossPlatformConfigCodec.parseSchemaV1(plainJson)
            settingsRepository.update { cur ->
                CrossPlatformConfigCodec.importFromBackupSchemaV1(plainJson, cur)
            }
            reloadAllEngines()
            if (settingsRepository.current().protectionEnabled) {
                refreshVpnNotificationInProcess()
            }
            parsed.sourceApp
        }
    }

    suspend fun performWebDavSync(
        draftSettings: WebDavSettings? = null,
        passwordOverride: String? = null
    ): WebDavSyncResult {
        if (!webDavBackupMutex.tryLock()) {
            return WebDavSyncResult(
                ok = false,
                syncedAt = WebDavSyncEngine.formatTimestamp(Instant.now()),
                error = "WebDAV operation already in progress"
            )
        }
        return try {
            val currentSettings = settingsRepository.current()
            val effectiveWebDav = draftSettings ?: currentSettings.webdav
            val baseline = withContext(Dispatchers.IO) { readSyncBaseline() }
            val outcome = webDavSyncClient.executeSync(
                settings = effectiveWebDav,
                currentAppSettings = currentSettings,
                baselineStore = baseline,
                passwordOverride = passwordOverride,
                sourceApp = "android"
            )
            val res = outcome.result
            if (res.ok) {
                nextAutoSyncAllowedMs = System.currentTimeMillis() +
                    WebDavPaths.clampSyncIntervalMinutes(effectiveWebDav.syncIntervalMinutes) * 60_000L
                outcome.newBaseline?.let { nb ->
                    withContext(Dispatchers.IO) { writeSyncBaseline(nb) }
                }
                settingsRepository.update { cur ->
                    val baseAfterApply = outcome.updatedSettings ?: cur
                    val nextWebDav = cur.webdav.copy(
                        syncDeviceId = outcome.deviceId,
                        lastSyncAt = res.syncedAt,
                        lastSyncStatus = "ok",
                        lastSyncError = null,
                        lastSyncRevision = res.revision,
                        lastSyncEtag = outcome.newEtag
                    )
                    val merged = baseAfterApply.copy(webdav = nextWebDav)
                    // Update fingerprint BEFORE publishing so remote applies do not re-trigger debounce.
                    lastObservedSyncFingerprint = WebDavSyncEngine.syncedContentFingerprint(merged, nextWebDav.syncScope)
                    merged
                }
                if (outcome.updatedSettings != null) {
                    runCatching { reloadAllEngines() }
                    if (settingsRepository.current().protectionEnabled) {
                        refreshVpnNotificationInProcess()
                    }
                }
            } else {
                val backoffMs = if (res.needsPassword) 15L * 60_000L else 5L * 60_000L
                nextAutoSyncAllowedMs = System.currentTimeMillis() + backoffMs
                settingsRepository.update { cur ->
                    cur.copy(
                        webdav = cur.webdav.copy(
                            syncDeviceId = outcome.deviceId,
                            lastSyncAt = res.syncedAt,
                            lastSyncStatus = if (res.needsPassword) "needs_password" else "error",
                            lastSyncError = res.error ?: "Sync failed"
                        )
                    )
                }
            }
            res
        } finally {
            webDavBackupMutex.unlock()
        }
    }

    suspend fun resetWebDavSyncBaseline() = withContext(Dispatchers.IO) {
        runCatching {
            if (syncBaselineFile.exists()) syncBaselineFile.delete()
        }
        nextAutoSyncAllowedMs = 0L
        settingsRepository.update { cur ->
            cur.copy(
                webdav = cur.webdav.copy(
                    lastSyncAt = null,
                    lastSyncStatus = null,
                    lastSyncError = null,
                    lastSyncRevision = 0L,
                    lastSyncEtag = null
                )
            )
        }
    }

    private fun readSyncBaseline(): com.adgod.core.model.SyncBaselineStore? {
        if (!syncBaselineFile.isFile) return null
        return runCatching {
            WebDavSyncEngine.decodeBaseline(syncBaselineFile.readText(Charsets.UTF_8))
        }.getOrNull()
    }

    private fun writeSyncBaseline(baseline: com.adgod.core.model.SyncBaselineStore) {
        runCatching {
            syncBaselineFile.parentFile?.mkdirs()
            val tmp = File(syncBaselineFile.parentFile, "${syncBaselineFile.name}.tmp")
            tmp.writeText(WebDavSyncEngine.encodeBaseline(baseline), Charsets.UTF_8)
            if (!tmp.renameTo(syncBaselineFile)) {
                syncBaselineFile.writeText(tmp.readText(Charsets.UTF_8), Charsets.UTF_8)
                tmp.delete()
            }
        }
    }

    private suspend fun autoSyncLoop() {
        delay(20_000L)
        while (scope.isActive) {
            runCatching {
                val cfg = settingsRepository.current().webdav
                val nowMs = System.currentTimeMillis()
                if (cfg.enabled && cfg.syncEnabled && cfg.serverUrl.isNotBlank() && nowMs >= nextAutoSyncAllowedMs) {
                    val intervalMs = WebDavPaths.clampSyncIntervalMinutes(cfg.syncIntervalMinutes) * 60_000L
                    val lastInstant = cfg.lastSyncAt?.trim()?.takeIf { it.isNotEmpty() }?.let {
                        runCatching { Instant.parse(it) }.getOrNull()
                    }
                    val due = lastInstant == null ||
                        Duration.between(lastInstant, Instant.now()) >= Duration.ofMillis(intervalMs)
                    if (due) {
                        performWebDavSync(cfg)
                    }
                }
            }
            delay(60_000L)
        }
    }

    private suspend fun observeLocalChangesForSync() {
        val initial = settingsRepository.current()
        lastObservedSyncFingerprint = WebDavSyncEngine.syncedContentFingerprint(initial, initial.webdav.syncScope)
        settingsRepository.settings.collect { next ->
            val fp = WebDavSyncEngine.syncedContentFingerprint(next, next.webdav.syncScope)
            if (fp == lastObservedSyncFingerprint) return@collect
            lastObservedSyncFingerprint = fp
            val wd = next.webdav
            if (!wd.enabled || !wd.syncEnabled || wd.serverUrl.isBlank()) return@collect
            syncDebounceJob?.cancel()
            syncDebounceJob = scope.launch {
                delay(12_000L)
                val latest = settingsRepository.current().webdav
                if (latest.enabled && latest.syncEnabled && latest.serverUrl.isNotBlank() &&
                    System.currentTimeMillis() >= nextAutoSyncAllowedMs
                ) {
                    performWebDavSync(latest)
                }
            }
        }
    }

    private suspend fun autoBackupLoop() {
        delay(15_000L)
        while (scope.isActive) {
            runCatching {
                val cfg = settingsRepository.current().webdav
                val now = Instant.now()
                val nowMs = System.currentTimeMillis()
                val cooldownOk = nowMs - lastAutoBackupAttemptMs >= 30L * 60L * 1000L
                if (cooldownOk && isAutoBackupDue(cfg, now)) {
                    lastAutoBackupAttemptMs = nowMs
                    performWebDavBackup(cfg)
                }
            }
            delay(10L * 60L * 1000L)
        }
    }

    private fun isAutoBackupDue(webdav: WebDavSettings, now: Instant): Boolean {
        if (!webdav.enabled || !webdav.autoBackupEnabled || webdav.autoBackupIntervalHours <= 0) {
            return false
        }
        if (webdav.serverUrl.isBlank()) return false
        val lastAt = webdav.lastBackupAt?.trim()?.takeIf { it.isNotEmpty() } ?: return true
        val lastInstant = runCatching { Instant.parse(lastAt) }.getOrNull() ?: return true
        return Duration.between(lastInstant, now) >= Duration.ofHours(webdav.autoBackupIntervalHours.toLong())
    }

    fun needsNotificationPermission(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
}

class AdGodApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
    }
}
