import AdGodCore
import Combine
import Foundation
import NetworkExtension
import SwiftUI
import UniformTypeIdentifiers

enum MainTab: Int, CaseIterable, Identifiable {
    case home = 0
    case protection = 1
    case activity = 2
    case statistics = 3
    case settings = 4

    var id: Int { rawValue }
}

struct PendingHomeImportWrapper: Identifiable {
    let id = UUID()
    let profile: AdGodHomeImportProfile
}

struct PendingConfigImportWrapper: Identifiable {
    let id = UUID()
    let config: CrossPlatformConfigV1
}

struct AdGodJsonDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.json] }
    var data: Data

    init(data: Data) {
        self.data = data
    }

    init(configuration: ReadConfiguration) throws {
        self.data = configuration.file.regularFileContents ?? Data()
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}

@MainActor
final class AppState: ObservableObject {
    @Published var selectedTab: MainTab = .home
    @Published var settings: AppSettings
    @Published var statsRange: StatsRange = .h24
    @Published var statsBundle: StatisticsBundle
    @Published var stats24h: StatisticsBundle
    @Published var recentLogs: [FilteringLogEntry] = []

    @Published var safariExtensionEnabled: Bool = false
    @Published var tunnelStatus: NEVPNStatus = .disconnected
    @Published var systemDnsProfileActive: Bool = false
    @Published var isReloadingSafari: Bool = false
    @Published var isUpdatingFilters: Bool = false

    @Published var webdavBackups: [WebDavBackupEntry] = []
    @Published var isWebDavBusy: Bool = false
    @Published var webdavNeedsPasswordForSync: Bool = false

    @Published var pendingHomeImport: PendingHomeImportWrapper?
    @Published var pendingConfigImport: PendingConfigImportWrapper?

    @Published var toastMessage: String?
    @Published var toastIsError: Bool = false

    let store: AppGroupStore
    let safariCoordinator: SafariBlockerCoordinator
    let dnsProfileCoordinator: DnsProfileCoordinator
    let tunnelCoordinator: TunnelCoordinator
    let webdavCoordinator: WebDavCoordinator

    private let resources = AppLifetimeResources()

    var strings: AppStrings {
        AppStrings(language: settings.general.language)
    }

    init(store: AppGroupStore = .shared) {
        self.store = store
        self.safariCoordinator = SafariBlockerCoordinator(store: store)
        self.dnsProfileCoordinator = DnsProfileCoordinator()
        self.tunnelCoordinator = TunnelCoordinator()
        self.webdavCoordinator = WebDavCoordinator(store: store)

        let loadedSettings = store.loadSettings()
        self.settings = loadedSettings

        let stats = store.loadStats()
        self.stats24h = stats.buildBundle(range: .h24)
        self.statsBundle = self.stats24h
        self.recentLogs = stats.recentLogs

        observeVpnStatus()
        startPeriodicLoop()

        Task {
            await refreshRuntimeStatus()
            await reloadSafariBlocker(showToast: false)
        }
    }

    // MARK: - Persistence & Runtime Sync

    func saveSettings(triggerDebouncedSync: Bool = false) {
        do {
            try store.saveSettings(settings)
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
        Task {
            await tunnelCoordinator.notifyTunnelReload()
        }
        if triggerDebouncedSync {
            scheduleDebouncedAutoSync()
        }
    }

    func refreshRuntimeStatus() async {
        safariExtensionEnabled = await safariCoordinator.queryExtensionEnabledState()
        tunnelStatus = await tunnelCoordinator.currentStatus()
        systemDnsProfileActive = await dnsProfileCoordinator.isProfileEnabled()
        refreshStats()
    }

    func refreshStats() {
        let snapshot = store.loadStats()
        stats24h = snapshot.buildBundle(range: .h24)
        statsBundle = snapshot.buildBundle(range: statsRange)
        recentLogs = snapshot.recentLogs
    }

    func setStatsRange(_ range: StatsRange) {
        statsRange = range
        let snapshot = store.loadStats()
        statsBundle = snapshot.buildBundle(range: range)
    }

    func clearStatistics() {
        store.clearStats()
        refreshStats()
        showToast(strings.isZh ? "统计与过滤日志已清空" : "Statistics and logs cleared")
    }

    // MARK: - Protection Master & Modules

    func toggleMasterProtection() {
        settings.general.protectionEnabled.toggle()
        saveSettings(triggerDebouncedSync: false)
        Task {
            await reloadSafariBlocker(showToast: false)
            if settings.dns.tunnelEnabled {
                await applyTunnelToggle(settings.general.protectionEnabled)
            }
            if settings.dns.systemDnsProfileEnabled {
                await applySystemDnsProfile(showToast: false)
            }
        }
    }

    func reloadSafariBlocker(showToast shouldToast: Bool = true) async {
        isReloadingSafari = true
        defer { isReloadingSafari = false }

        let outcome = await safariCoordinator.compileAndReload(settings: settings)
        safariExtensionEnabled = outcome.extensionEnabled
        settings.safari.compiledRuleCount = outcome.compiledRuleCount
        settings.safari.lastCompiledAt = IsoTimestamp.nowUtcSeconds()
        settings.safari.lastReloadError = outcome.errorMessage
        saveSettings(triggerDebouncedSync: false)

        if shouldToast {
            if let err = outcome.errorMessage {
                showToast(err, isError: true)
            } else {
                let msg = strings.isZh
                    ? "已编译并重载 Safari 规则（\(outcome.compiledRuleCount) 条）"
                    : "Compiled & reloaded Safari blocker (\(outcome.compiledRuleCount) rules)"
                showToast(msg)
            }
        }
    }

    func updateRemoteFilters() async {
        isUpdatingFilters = true
        defer { isUpdatingFilters = false }

        let (updatedCount, counts) = await safariCoordinator.updateRemoteFilterLists(settings: settings)
        let nowIso = IsoTimestamp.nowUtcSeconds()
        for idx in settings.adBlocker.subscriptions.indices {
            let id = settings.adBlocker.subscriptions[idx].id
            if let c = counts[id] {
                settings.adBlocker.subscriptions[idx].ruleCount = c
                settings.adBlocker.subscriptions[idx].lastUpdatedAt = nowIso
            }
        }
        saveSettings(triggerDebouncedSync: false)
        await reloadSafariBlocker(showToast: false)
        await tunnelCoordinator.notifyTunnelReload()

        let msg = strings.isZh
            ? "已更新 \(updatedCount) 个远程过滤列表并重载引擎"
            : "Updated \(updatedCount) remote filter list(s) and reloaded engines"
        showToast(msg)
    }

    func applyTunnelToggle(_ enabled: Bool) async {
        settings.dns.tunnelEnabled = enabled
        saveSettings(triggerDebouncedSync: false)
        do {
            let status = try await tunnelCoordinator.setTunnelEnabled(enabled && settings.general.protectionEnabled)
            tunnelStatus = status
        } catch {
            settings.dns.tunnelEnabled = false
            saveSettings(triggerDebouncedSync: false)
            showToast(error.localizedDescription, isError: true)
        }
    }

    func applySystemDnsProfile(showToast shouldToast: Bool = true) async {
        saveSettings(triggerDebouncedSync: false)
        do {
            try await dnsProfileCoordinator.applySystemDnsProfile(settings: settings)
            systemDnsProfileActive = await dnsProfileCoordinator.isProfileEnabled()
            if shouldToast {
                let msg = settings.dns.systemDnsProfileEnabled
                    ? (strings.isZh ? "系统加密 DNS 已配置，请在 iOS 设置 → VPN 与设备管理 → DNS 中确认启用" : "System Encrypted DNS saved. Verify in iOS Settings → VPN & Device Management → DNS.")
                    : (strings.isZh ? "系统加密 DNS 配置已移除" : "System Encrypted DNS profile removed")
                showToast(msg)
            }
        } catch {
            settings.dns.systemDnsProfileEnabled = false
            saveSettings(triggerDebouncedSync: false)
            if shouldToast {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    // MARK: - Quick Filtering Log Actions

    func quickBlockDomain(_ domain: String) {
        let clean = domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !clean.isEmpty else { return }
        let rule = "||\(clean)^"
        if !settings.dns.dnsUserRules.contains(rule) {
            settings.dns.dnsUserRules.insert(rule, at: 0)
        }
        if !settings.adBlocker.userRules.contains(where: { $0.rule == rule }) {
            settings.adBlocker.userRules.insert(UserRule(rule: rule, enabled: true, comment: "Quick block"), at: 0)
        }
        saveSettings(triggerDebouncedSync: true)
        Task {
            await reloadSafariBlocker(showToast: false)
        }
        showToast(strings.isZh ? "已屏蔽 \(clean)" : "Blocked \(clean)")
    }

    func quickAllowDomain(_ domain: String) {
        let clean = domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !clean.isEmpty else { return }
        let rule = "@@||\(clean)^"
        if !settings.dns.dnsUserRules.contains(rule) {
            settings.dns.dnsUserRules.insert(rule, at: 0)
        }
        if !settings.adBlocker.allowlist.contains(clean) {
            settings.adBlocker.allowlist.append(clean)
        }
        saveSettings(triggerDebouncedSync: true)
        Task {
            await reloadSafariBlocker(showToast: false)
        }
        showToast(strings.isZh ? "已放行 \(clean)" : "Allowed \(clean)")
    }

    // MARK: - Deep Link & JSON Import (Strictly Never Silent!)

    func handleIncomingURL(_ url: URL) {
        if url.scheme?.lowercased() == "adgod" {
            handleDeepLinkString(url.absoluteString)
            return
        }
        if url.isFileURL {
            handleImportedFileURL(url)
        }
    }

    func handleDeepLinkString(_ raw: String) {
        do {
            let profile = try AdGodHomeImportParser.parseDeepLink(raw)
            pendingHomeImport = PendingHomeImportWrapper(profile: profile)
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func handleImportedFileURL(_ url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed { url.stopAccessingSecurityScopedResource() }
        }
        do {
            let data = try Data(contentsOf: url)
            let doc = try AdGodHomeImportParser.parseJsonDocument(data)
            switch doc {
            case .homeProfile(let profile):
                pendingHomeImport = PendingHomeImportWrapper(profile: profile)
            case .crossPlatformConfig(let config):
                pendingConfigImport = PendingConfigImportWrapper(config: config)
            }
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func confirmHomeImport(profile: AdGodHomeImportProfile, syncRules: Bool) async {
        pendingHomeImport = nil
        var next = AdGodHomeImportParser.apply(profile: profile, to: settings)

        if syncRules, let apiUrl = profile.apiUrl, !apiUrl.isEmpty {
            if let remoteCfg = await fetchHomeConfigV1(
                apiUrl: apiUrl,
                token: profile.apiToken,
                allowInsecureTls: profile.allowInsecureTls
            ) {
                next = remoteCfg.apply(to: next, samePlatformRestore: false)
            }
        }

        settings = next
        saveSettings(triggerDebouncedSync: false)
        await reloadSafariBlocker(showToast: false)
        if settings.dns.systemDnsProfileEnabled {
            await applySystemDnsProfile(showToast: false)
        }
        await tunnelCoordinator.notifyTunnelReload()

        let msg = strings.isZh
            ? "已应用 AdGod Home（\(profile.name) · \(profile.effectiveProtocol.uppercased())）"
            : "Applied AdGod Home (\(profile.name) · \(profile.effectiveProtocol.uppercased()))"
        showToast(msg)
    }

    func confirmSchemaV1Import(config: CrossPlatformConfigV1) async {
        pendingConfigImport = nil
        settings = config.apply(to: settings, samePlatformRestore: config.sourceApp == AdGodConstants.sourceApp)
        saveSettings(triggerDebouncedSync: true)
        await reloadSafariBlocker(showToast: false)
        showToast(strings.isZh ? "已导入跨端配置（来源：\(config.sourceApp)）" : "Imported config from \(config.sourceApp)")
    }

    func disconnectAdGodHome() {
        settings.adGodHome.enabled = false
        settings.adGodHome.apiToken = nil
        settings.dns.upstreams.removeAll(where: { $0.id == "adgod-home" })
        if settings.dns.activeUpstreamId == "adgod-home" {
            settings.dns.activeUpstreamId = settings.dns.upstreams.first?.id ?? "alidns-doh"
        }
        saveSettings(triggerDebouncedSync: false)
        showToast(strings.isZh ? "已断开 AdGod Home" : "Disconnected AdGod Home")
    }

    func makeExportJsonDocument() -> AdGodJsonDocument {
        let exported = CrossPlatformConfigV1.export(from: settings)
        let data = (try? exported.encodePrettyJson()) ?? Data("{}".utf8)
        return AdGodJsonDocument(data: data)
    }

    // MARK: - WebDAV Operations (§10 & §11)

    func webdavTestConnection() async {
        isWebDavBusy = true
        defer { isWebDavBusy = false }
        saveSettings(triggerDebouncedSync: false)
        do {
            try await webdavCoordinator.testConnection(config: settings.webdav)
            showToast(strings.isZh ? "WebDAV 连接成功" : "WebDAV connection succeeded")
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func webdavRefreshBackups() async {
        isWebDavBusy = true
        defer { isWebDavBusy = false }
        saveSettings(triggerDebouncedSync: false)
        do {
            webdavBackups = try await webdavCoordinator.listBackups(config: settings.webdav)
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func webdavBackupNow() async {
        isWebDavBusy = true
        defer { isWebDavBusy = false }
        saveSettings(triggerDebouncedSync: false)
        do {
            let (fileName, deletedOld, updated) = try await webdavCoordinator.backupNow(settings: settings)
            settings = updated
            saveSettings(triggerDebouncedSync: false)
            webdavBackups = (try? await webdavCoordinator.listBackups(config: settings.webdav)) ?? webdavBackups
            let msg = strings.isZh
                ? "备份成功：\(fileName)" + (deletedOld > 0 ? "（清理 \(deletedOld) 份旧备份）" : "")
                : "Backup uploaded: \(fileName)"
            showToast(msg)
        } catch {
            settings.webdav.lastBackupStatus = "error"
            settings.webdav.lastBackupError = error.localizedDescription
            saveSettings(triggerDebouncedSync: false)
            showToast(error.localizedDescription, isError: true)
        }
    }

    func webdavRestoreBackup(fileName: String, overridePassword: String? = nil) async -> Bool {
        isWebDavBusy = true
        defer { isWebDavBusy = false }
        do {
            let restored = try await webdavCoordinator.restoreBackup(
                settings: settings,
                fileName: fileName,
                overrideEncryptionPassword: overridePassword
            )
            settings = restored
            saveSettings(triggerDebouncedSync: false)
            await reloadSafariBlocker(showToast: false)
            showToast(strings.isZh ? "已恢复备份：\(fileName)" : "Restored backup: \(fileName)")
            return true
        } catch {
            showToast(error.localizedDescription, isError: true)
            return false
        }
    }

    func webdavDeleteBackup(fileName: String) async {
        isWebDavBusy = true
        defer { isWebDavBusy = false }
        do {
            try await webdavCoordinator.deleteBackup(config: settings.webdav, fileName: fileName)
            webdavBackups.removeAll(where: { $0.fileName == fileName })
            showToast(strings.isZh ? "已删除远端备份：\(fileName)" : "Deleted backup: \(fileName)")
        } catch {
            showToast(error.localizedDescription, isError: true)
        }
    }

    func webdavSyncNow(overridePassword: String? = nil, isAutomatic: Bool = false) async {
        if !isAutomatic {
            isWebDavBusy = true
        }
        defer {
            if !isAutomatic { isWebDavBusy = false }
        }
        saveSettings(triggerDebouncedSync: false)

        guard let outcome = await webdavCoordinator.syncNow(
            settings: settings,
            overrideEncryptionPassword: overridePassword,
            isAutomatic: isAutomatic
        ) else {
            return
        }

        settings = outcome.updatedSettings
        saveSettings(triggerDebouncedSync: false)

        if outcome.result.ok {
            webdavNeedsPasswordForSync = false
            if outcome.result.appliedLocal {
                await reloadSafariBlocker(showToast: false)
                await tunnelCoordinator.notifyTunnelReload()
            }
            if !isAutomatic {
                let r = outcome.result
                let msg = strings.isZh
                    ? "同步完成（版本 r\(r.revision)，拉取 \(r.pulledChanges) 项，推送 \(r.pushedChanges) 项）"
                    : "Sync complete (r\(r.revision), pulled \(r.pulledChanges), pushed \(r.pushedChanges))"
                showToast(msg)
            }
        } else if outcome.result.needsPassword {
            if !isAutomatic {
                webdavNeedsPasswordForSync = true
            }
        } else if !isAutomatic {
            showToast(outcome.result.error ?? "Sync failed", isError: true)
        }
    }

    func webdavResetSyncBaseline() async {
        await webdavCoordinator.resetSyncBaseline()
        settings.webdav.lastSyncRevision = 0
        settings.webdav.lastSyncEtag = nil
        settings.webdav.lastSyncStatus = nil
        settings.webdav.lastSyncError = nil
        saveSettings(triggerDebouncedSync: false)
        showToast(strings.isZh ? "本地同步基线已重置" : "Local sync baseline reset")
    }

    // MARK: - Toast & Background Schedulers

    func showToast(_ message: String, isError: Bool = false) {
        resources.toastDismissTask?.cancel()
        toastMessage = message
        toastIsError = isError
        resources.toastDismissTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 3_500_000_000)
            guard !Task.isCancelled else { return }
            self?.toastMessage = nil
        }
    }

    private func scheduleDebouncedAutoSync() {
        guard settings.webdav.enabled,
              settings.webdav.syncEnabled,
              !settings.webdav.serverUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else {
            return
        }
        resources.debounceSyncTask?.cancel()
        resources.debounceSyncTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 12_000_000_000) // 12s debounce per PROTOCOL §11.6
            guard !Task.isCancelled, let self else { return }
            await self.webdavSyncNow(isAutomatic: true)
        }
    }

    private func startPeriodicLoop() {
        resources.periodicTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 60_000_000_000)
                guard !Task.isCancelled, let self else { break }
                self.refreshStats()
                if await self.webdavCoordinator.shouldRunScheduledSync(settings: self.settings) {
                    await self.webdavSyncNow(isAutomatic: true)
                }
                if await self.webdavCoordinator.shouldRunScheduledBackup(settings: self.settings) {
                    if let (_, _, updated) = try? await self.webdavCoordinator.backupNow(settings: self.settings) {
                        self.settings = updated
                        self.saveSettings(triggerDebouncedSync: false)
                    }
                }
            }
        }
    }

    private func observeVpnStatus() {
        resources.vpnObserver = NotificationCenter.default.addObserver(
            forName: .NEVPNStatusDidChange,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard let connection = notification.object as? NEVPNConnection else { return }
            let status = connection.status
            Task { @MainActor [weak self] in
                self?.tunnelStatus = status
            }
        }
    }

    private func fetchHomeConfigV1(
        apiUrl: String,
        token: String?,
        allowInsecureTls: Bool
    ) async -> CrossPlatformConfigV1? {
        guard let url = URL(string: apiUrl + "/api/v1/config/export") else { return nil }
        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 10)
        req.httpMethod = "GET"
        if let t = token, !t.isEmpty {
            req.setValue("Bearer \(t)", forHTTPHeaderField: "Authorization")
        }
        let cfg = URLSessionConfiguration.ephemeral
        let delegate = HomeFetchTlsDelegate(allowInsecureTls: allowInsecureTls)
        let session = URLSession(configuration: cfg, delegate: delegate, delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }

        guard let (data, resp) = try? await session.data(for: req),
              let http = resp as? HTTPURLResponse,
              (200...299).contains(http.statusCode)
        else {
            return nil
        }
        return try? CrossPlatformConfigV1.decode(from: data)
    }
}

private final class AppLifetimeResources: @unchecked Sendable {
    var vpnObserver: NSObjectProtocol?
    var periodicTask: Task<Void, Never>?
    var debounceSyncTask: Task<Void, Never>?
    var toastDismissTask: Task<Void, Never>?

    deinit {
        if let vpnObserver {
            NotificationCenter.default.removeObserver(vpnObserver)
        }
        periodicTask?.cancel()
        debounceSyncTask?.cancel()
        toastDismissTask?.cancel()
    }
}

private final class HomeFetchTlsDelegate: NSObject, URLSessionDelegate, @unchecked Sendable {
    private let allowInsecureTls: Bool

    init(allowInsecureTls: Bool) {
        self.allowInsecureTls = allowInsecureTls
    }

    func urlSession(
        _ session: URLSession,
        didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        if allowInsecureTls,
           challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
           let trust = challenge.protectionSpace.serverTrust
        {
            completionHandler(.useCredential, URLCredential(trust: trust))
            return
        }
        completionHandler(.performDefaultHandling, nil)
    }
}
