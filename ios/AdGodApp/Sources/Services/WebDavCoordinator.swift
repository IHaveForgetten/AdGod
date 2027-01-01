import AdGodCore
import Foundation

/// Single unified WebDAV re-entrancy gate shared by snapshot backups (§10.4) and smart sync (§11.6).
actor WebDavCoordinator {
    private let client = WebDavClient()
    private let store: AppGroupStore
    private var isOperationRunning = false
    private var backoffUntil: Date?

    init(store: AppGroupStore = .shared) {
        self.store = store
    }

    func testConnection(config: WebDavSettings) async throws {
        try await client.testConnection(config: config)
    }

    func listBackups(config: WebDavSettings) async throws -> [WebDavBackupEntry] {
        try await client.listBackups(config: config)
    }

    func backupNow(settings: AppSettings) async throws -> (fileName: String, deletedOldCount: Int, updatedSettings: AppSettings) {
        guard !isOperationRunning else {
            throw WebDavError.networkError("Another WebDAV operation is already in progress")
        }
        isOperationRunning = true
        defer { isOperationRunning = false }

        var next = settings
        let now = Date()
        let nowIso = IsoTimestamp.nowUtcSeconds(now)

        do {
            let (fileName, deletedCount) = try await client.uploadBackup(
                config: settings.webdav,
                settings: settings,
                now: now
            )
            next.webdav.lastBackupAt = nowIso
            next.webdav.lastBackupStatus = "ok"
            next.webdav.lastBackupError = nil
            return (fileName, deletedCount, next)
        } catch {
            next.webdav.lastBackupAt = nowIso
            next.webdav.lastBackupStatus = "error"
            next.webdav.lastBackupError = error.localizedDescription
            throw error
        }
    }

    func restoreBackup(
        settings: AppSettings,
        fileName: String,
        overrideEncryptionPassword: String? = nil
    ) async throws -> AppSettings {
        guard !isOperationRunning else {
            throw WebDavError.networkError("Another WebDAV operation is already in progress")
        }
        isOperationRunning = true
        defer { isOperationRunning = false }

        let config = try await client.downloadBackup(
            config: settings.webdav,
            fileName: fileName,
            overrideEncryptionPassword: overrideEncryptionPassword
        )
        return config.apply(to: settings, samePlatformRestore: true)
    }

    func deleteBackup(config: WebDavSettings, fileName: String) async throws {
        guard !isOperationRunning else {
            throw WebDavError.networkError("Another WebDAV operation is already in progress")
        }
        isOperationRunning = true
        defer { isOperationRunning = false }

        try await client.deleteBackup(config: config, fileName: fileName)
    }

    func syncNow(
        settings: AppSettings,
        overrideEncryptionPassword: String? = nil,
        isAutomatic: Bool = false
    ) async -> SyncExecutionOutcome? {
        if isAutomatic, let until = backoffUntil, Date() < until {
            return nil
        }
        guard !isOperationRunning else {
            return nil
        }
        isOperationRunning = true
        defer { isOperationRunning = false }

        let baseline = loadBaseline()
        let outcome = await WebDavSyncEngine.performSync(
            transport: client,
            settings: settings,
            baseline: baseline,
            overrideEncryptionPassword: overrideEncryptionPassword
        )

        if outcome.result.ok {
            backoffUntil = nil
            if let nextBaseline = outcome.updatedBaseline {
                saveBaseline(nextBaseline)
            }
        } else if outcome.result.needsPassword {
            // 15-minute backoff on missing/wrong password error per PROTOCOL §11.6
            backoffUntil = Date().addingTimeInterval(15 * 60)
        } else {
            // 5-minute backoff on ordinary error per PROTOCOL §11.6
            backoffUntil = Date().addingTimeInterval(5 * 60)
        }

        return outcome
    }

    func resetSyncBaseline() {
        store.deleteSyncBaseline()
        backoffUntil = nil
    }

    func shouldRunScheduledBackup(settings: AppSettings, now: Date = Date()) -> Bool {
        guard settings.webdav.enabled,
              settings.webdav.autoBackupEnabled,
              settings.webdav.autoBackupIntervalHours > 0,
              !settings.webdav.serverUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else {
            return false
        }
        guard let lastStr = settings.webdav.lastBackupAt,
              let lastDate = IsoTimestamp.parse(lastStr)
        else {
            return true
        }
        let elapsed = now.timeIntervalSince(lastDate)
        return elapsed >= Double(settings.webdav.autoBackupIntervalHours) * 3600.0
    }

    func shouldRunScheduledSync(settings: AppSettings, now: Date = Date()) -> Bool {
        guard settings.webdav.enabled,
              settings.webdav.syncEnabled,
              !settings.webdav.serverUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else {
            return false
        }
        if let until = backoffUntil, now < until {
            return false
        }
        guard let lastStr = settings.webdav.lastSyncAt,
              let lastDate = IsoTimestamp.parse(lastStr)
        else {
            return true
        }
        let interval = Double(min(max(5, settings.webdav.syncIntervalMinutes), 1440)) * 60.0
        return now.timeIntervalSince(lastDate) >= interval
    }

    private func loadBaseline() -> WebDavSyncBaseline? {
        guard let data = store.loadSyncBaselineData() else { return nil }
        return try? JSONDecoder().decode(WebDavSyncBaseline.self, from: data)
    }

    private func saveBaseline(_ baseline: WebDavSyncBaseline) {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? encoder.encode(baseline) {
            try? store.saveSyncBaselineData(data)
        }
    }
}
