import Foundation

/// Cross-process App Group shared storage for AdGod main app, SafariContentBlocker, and PacketTunnel.
public final class AppGroupStore: @unchecked Sendable {
    public static let shared = AppGroupStore()

    private let baseURL: URL
    private let privateURL: URL
    private let queue = DispatchQueue(label: "com.adgod.ios.appgroupstore", qos: .utility)

    public init(baseDirectory: URL? = nil, privateDirectory: URL? = nil) {
        if let customBase = baseDirectory {
            self.baseURL = customBase
        } else if let groupURL = FileManager.default.containerURL(
            forSecurityApplicationGroupIdentifier: AdGodConstants.appGroupIdentifier
        ) {
            self.baseURL = groupURL
        } else {
            let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
                ?? FileManager.default.temporaryDirectory
            self.baseURL = appSupport.appendingPathComponent("AdGodShared", isDirectory: true)
        }

        if let customPrivate = privateDirectory {
            self.privateURL = customPrivate
        } else {
            let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
                ?? FileManager.default.temporaryDirectory
            self.privateURL = appSupport.appendingPathComponent("AdGodPrivate", isDirectory: true)
        }

        try? FileManager.default.createDirectory(at: self.baseURL, withIntermediateDirectories: true)
        try? FileManager.default.createDirectory(at: self.privateURL, withIntermediateDirectories: true)
        try? FileManager.default.createDirectory(at: self.filterCacheDirectory, withIntermediateDirectories: true)
    }

    public var settingsURL: URL {
        baseURL.appendingPathComponent("settings.json")
    }

    public var blockerListURL: URL {
        baseURL.appendingPathComponent("blockerList.json")
    }

    public var statsURL: URL {
        baseURL.appendingPathComponent("stats_snapshot.json")
    }

    public var filterCacheDirectory: URL {
        baseURL.appendingPathComponent("filter_cache", isDirectory: true)
    }

    /// Private baseline file (strictly kept outside backup/export payloads per PROTOCOL §11.4).
    public var syncBaselineURL: URL {
        privateURL.appendingPathComponent("webdav_sync_baseline.json")
    }

    // MARK: - Settings

    public func loadSettings() -> AppSettings {
        queue.sync {
            guard let data = try? Data(contentsOf: settingsURL),
                  let decoded = try? JSONDecoder().decode(AppSettings.self, from: data)
            else {
                return AppSettings.makeDefault()
            }
            return decoded
        }
    }

    public func saveSettings(_ settings: AppSettings) throws {
        try queue.sync {
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            let data = try encoder.encode(settings)
            try data.write(to: settingsURL, options: [.atomic])
        }
    }

    // MARK: - Safari Blocker JSON

    public func saveBlockerListJson(_ data: Data) throws {
        try queue.sync {
            try data.write(to: blockerListURL, options: [.atomic])
        }
    }

    public func loadBlockerListJson() -> Data? {
        queue.sync {
            try? Data(contentsOf: blockerListURL)
        }
    }

    // MARK: - Filter Cache

    public func cachedFilterText(for id: String) -> String? {
        let safeName = sanitizeFilename(id) + ".txt"
        let url = filterCacheDirectory.appendingPathComponent(safeName)
        return queue.sync {
            try? String(contentsOf: url, encoding: .utf8)
        }
    }

    public func saveCachedFilterText(_ text: String, for id: String) throws {
        let safeName = sanitizeFilename(id) + ".txt"
        let url = filterCacheDirectory.appendingPathComponent(safeName)
        try queue.sync {
            try FileManager.default.createDirectory(at: filterCacheDirectory, withIntermediateDirectories: true)
            try Data(text.utf8).write(to: url, options: [.atomic])
        }
    }

    // MARK: - Statistics & Filtering Logs

    public func loadStats() -> StatsStorageSnapshot {
        queue.sync {
            loadStatsUnlocked()
        }
    }

    public func saveStats(_ snapshot: StatsStorageSnapshot) throws {
        try queue.sync {
            try saveStatsUnlocked(snapshot)
        }
    }

    public func recordEvent(
        domain: String,
        queryType: String = "A",
        action: FilteringAction,
        matchedRule: String? = nil,
        latencyMs: Int = 0,
        bytesSaved: Int64? = nil,
        at date: Date = Date()
    ) {
        queue.sync {
            var snapshot = loadStatsUnlocked()
            snapshot.record(
                domain: domain,
                queryType: queryType,
                action: action,
                matchedRule: matchedRule,
                latencyMs: latencyMs,
                bytesSaved: bytesSaved,
                at: date
            )
            try? saveStatsUnlocked(snapshot)
        }
    }

    public func clearStats() {
        queue.sync {
            var snapshot = loadStatsUnlocked()
            snapshot.clear()
            try? saveStatsUnlocked(snapshot)
        }
    }

    // MARK: - Private Sync Baseline

    public func loadSyncBaselineData() -> Data? {
        queue.sync {
            try? Data(contentsOf: syncBaselineURL)
        }
    }

    public func saveSyncBaselineData(_ data: Data) throws {
        try queue.sync {
            try FileManager.default.createDirectory(at: privateURL, withIntermediateDirectories: true)
            try data.write(to: syncBaselineURL, options: [.atomic])
        }
    }

    public func deleteSyncBaseline() {
        queue.sync {
            try? FileManager.default.removeItem(at: syncBaselineURL)
        }
    }

    // MARK: - Helpers

    private func loadStatsUnlocked() -> StatsStorageSnapshot {
        guard let data = try? Data(contentsOf: statsURL),
              let decoded = try? JSONDecoder().decode(StatsStorageSnapshot.self, from: data)
        else {
            return StatsStorageSnapshot()
        }
        return decoded
    }

    private func saveStatsUnlocked(_ snapshot: StatsStorageSnapshot) throws {
        let data = try JSONEncoder().encode(snapshot)
        try data.write(to: statsURL, options: [.atomic])
    }

    private func sanitizeFilename(_ raw: String) -> String {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-_"))
        let cleaned = raw.unicodeScalars.map { allowed.contains($0) ? Character($0) : "_" }
        let str = String(cleaned)
        return str.isEmpty ? "filter" : str
    }
}
