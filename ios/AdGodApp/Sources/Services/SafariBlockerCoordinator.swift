import AdGodCore
import Foundation
import SafariServices

struct SafariReloadOutcome: Sendable {
    let compiledRuleCount: Int
    let truncatedCount: Int
    let extensionEnabled: Bool
    let errorMessage: String?
}

final class SafariBlockerCoordinator: @unchecked Sendable {
    private let store: AppGroupStore

    init(store: AppGroupStore = .shared) {
        self.store = store
    }

    func queryExtensionEnabledState() async -> Bool {
        await withCheckedContinuation { continuation in
            SFContentBlockerManager.getStateOfContentBlocker(
                withIdentifier: AdGodConstants.safariBlockerBundleId
            ) { state, _ in
                continuation.resume(returning: state?.isEnabled ?? false)
            }
        }
    }

    func compileAndReload(settings: AppSettings) async -> SafariReloadOutcome {
        let compiled = ContentBlockerConverter.compile(settings: settings) { [store] filterId in
            store.cachedFilterText(for: filterId)
        }

        let validationErrors = ContentBlockerConverter.validateBlockerJson(compiled.jsonData)
        let dataToSave = validationErrors.isEmpty
            ? compiled.jsonData
            : ContentBlockerConverter.fallbackNoopJsonData()

        do {
            try store.saveBlockerListJson(dataToSave)
        } catch {
            let enabled = await queryExtensionEnabledState()
            return SafariReloadOutcome(
                compiledRuleCount: compiled.rules.count,
                truncatedCount: compiled.truncatedCount,
                extensionEnabled: enabled,
                errorMessage: error.localizedDescription
            )
        }

        let reloadError: String? = await withCheckedContinuation { continuation in
            SFContentBlockerManager.reloadContentBlocker(
                withIdentifier: AdGodConstants.safariBlockerBundleId
            ) { error in
                continuation.resume(returning: error?.localizedDescription)
            }
        }

        let isEnabled = await queryExtensionEnabledState()
        return SafariReloadOutcome(
            compiledRuleCount: compiled.rules.count,
            truncatedCount: compiled.truncatedCount,
            extensionEnabled: isEnabled,
            errorMessage: reloadError
        )
    }

    /// Downloads remote HTTP(S) filter subscriptions and DNS filter lists into the App Group cache.
    func updateRemoteFilterLists(settings: AppSettings) async -> (updatedCount: Int, ruleCounts: [String: Int]) {
        var updatedCount = 0
        var ruleCounts: [String: Int] = [:]

        let sessionConfig = URLSessionConfiguration.ephemeral
        sessionConfig.timeoutIntervalForRequest = 20
        let session = URLSession(configuration: sessionConfig)
        defer { session.finishTasksAndInvalidate() }

        for sub in settings.adBlocker.subscriptions where sub.enabled && !sub.isBuiltin {
            guard let url = URL(string: sub.url),
                  let scheme = url.scheme?.lowercased(),
                  scheme == "http" || scheme == "https"
            else {
                continue
            }
            if let (data, response) = try? await session.data(from: url),
               let http = response as? HTTPURLResponse,
               (200...299).contains(http.statusCode),
               data.count <= 16 * 1024 * 1024,
               let text = String(data: data, encoding: .utf8)
            {
                try? store.saveCachedFilterText(text, for: sub.id)
                let lines = text.split(separator: "\n").filter {
                    let t = $0.trimmingCharacters(in: .whitespaces)
                    return !t.isEmpty && !t.hasPrefix("!") && !t.hasPrefix("[")
                }
                ruleCounts[sub.id] = lines.count
                updatedCount += 1
            }
        }

        for df in settings.dns.dnsFilters where df.enabled && !df.isBuiltin {
            guard let url = URL(string: df.url),
                  let scheme = url.scheme?.lowercased(),
                  scheme == "http" || scheme == "https"
            else {
                continue
            }
            if let (data, response) = try? await session.data(from: url),
               let http = response as? HTTPURLResponse,
               (200...299).contains(http.statusCode),
               data.count <= 16 * 1024 * 1024,
               let text = String(data: data, encoding: .utf8)
            {
                try? store.saveCachedFilterText(text, for: df.id)
                updatedCount += 1
            }
        }

        return (updatedCount, ruleCounts)
    }
}
