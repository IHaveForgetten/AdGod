import Foundation

public struct CrossPlatformSubscription: Codable, Equatable, Sendable {
    public var id: String
    public var name: String
    public var url: String
    public var category: String
    public var enabled: Bool

    public init(id: String, name: String, url: String, category: String, enabled: Bool) {
        self.id = id
        self.name = name
        self.url = url
        self.category = category
        self.enabled = enabled
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        self.url = try c.decodeIfPresent(String.self, forKey: .url) ?? ""
        self.category = try c.decodeIfPresent(String.self, forKey: .category) ?? "custom"
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
    }
}

public struct CrossPlatformDnsFilter: Codable, Equatable, Sendable {
    public var id: String
    public var name: String
    public var url: String
    public var enabled: Bool

    public init(id: String, name: String, url: String, enabled: Bool) {
        self.id = id
        self.name = name
        self.url = url
        self.enabled = enabled
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        self.url = try c.decodeIfPresent(String.self, forKey: .url) ?? ""
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
    }
}

public struct CrossPlatformDnsConfig: Codable, Equatable, Sendable {
    public var upstreams: [DnsUpstream]
    public var dnsFilters: [CrossPlatformDnsFilter]
    public var dnsUserRules: [String]

    public init(
        upstreams: [DnsUpstream] = [],
        dnsFilters: [CrossPlatformDnsFilter] = [],
        dnsUserRules: [String] = []
    ) {
        self.upstreams = upstreams
        self.dnsFilters = dnsFilters
        self.dnsUserRules = dnsUserRules
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.upstreams = try c.decodeIfPresent([DnsUpstream].self, forKey: .upstreams) ?? []
        self.dnsFilters = try c.decodeIfPresent([CrossPlatformDnsFilter].self, forKey: .dnsFilters) ?? []
        self.dnsUserRules = try c.decodeIfPresent([String].self, forKey: .dnsUserRules) ?? []
    }
}

/// Non-sensitive iOS platform extension section stored in Schema v1 / WebDAV backups.
/// Strictly excludes WebDAV credentials, syncDeviceId, AdGod Home API tokens, and system VPN/DNS profile internals.
public struct IosExtensionConfig: Codable, Equatable, Sendable {
    public var theme: ThemeMode
    public var language: AppLanguage
    public var browsingSecurityEnabled: Bool
    public var dnsBlockingMode: DnsBlockingMode
    public var safariEnabled: Bool

    public init(
        theme: ThemeMode = .system,
        language: AppLanguage = .zhCN,
        browsingSecurityEnabled: Bool = true,
        dnsBlockingMode: DnsBlockingMode = .nullIp,
        safariEnabled: Bool = true
    ) {
        self.theme = theme
        self.language = language
        self.browsingSecurityEnabled = browsingSecurityEnabled
        self.dnsBlockingMode = dnsBlockingMode
        self.safariEnabled = safariEnabled
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.theme = try c.decodeIfPresent(ThemeMode.self, forKey: .theme) ?? .system
        self.language = try c.decodeIfPresent(AppLanguage.self, forKey: .language) ?? .zhCN
        self.browsingSecurityEnabled = try c.decodeIfPresent(Bool.self, forKey: .browsingSecurityEnabled) ?? true
        self.dnsBlockingMode = try c.decodeIfPresent(DnsBlockingMode.self, forKey: .dnsBlockingMode) ?? .nullIp
        self.safariEnabled = try c.decodeIfPresent(Bool.self, forKey: .safariEnabled) ?? true
    }
}

public enum CrossPlatformConfigError: Error, LocalizedError, Equatable, Sendable {
    case unsupportedSchemaVersion(Int)
    case invalidJson(String)

    public var errorDescription: String? {
        switch self {
        case .unsupportedSchemaVersion(let v):
            return "Unsupported configuration schemaVersion: \(v)"
        case .invalidJson(let msg):
            return "Invalid configuration JSON: \(msg)"
        }
    }
}

public struct CrossPlatformConfigV1: Codable, Equatable, Sendable {
    public var schemaVersion: Int
    public var exportedAt: String
    public var sourceApp: String
    public var subscriptions: [CrossPlatformSubscription]
    public var userRules: [UserRule]
    public var allowlist: [String]
    public var allowlistInverted: Bool
    public var dns: CrossPlatformDnsConfig
    public var stealth: StealthSettings
    public var ios: IosExtensionConfig?

    public init(
        schemaVersion: Int = 1,
        exportedAt: String = IsoTimestamp.nowUtcSeconds(),
        sourceApp: String = AdGodConstants.sourceApp,
        subscriptions: [CrossPlatformSubscription] = [],
        userRules: [UserRule] = [],
        allowlist: [String] = [],
        allowlistInverted: Bool = false,
        dns: CrossPlatformDnsConfig = CrossPlatformDnsConfig(),
        stealth: StealthSettings = StealthSettings(),
        ios: IosExtensionConfig? = nil
    ) {
        self.schemaVersion = schemaVersion
        self.exportedAt = exportedAt
        self.sourceApp = sourceApp
        self.subscriptions = subscriptions
        self.userRules = userRules
        self.allowlist = allowlist
        self.allowlistInverted = allowlistInverted
        self.dns = dns
        self.stealth = stealth
        self.ios = ios
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let version = try c.decodeIfPresent(Int.self, forKey: .schemaVersion) ?? 1
        guard version == 1 else {
            throw CrossPlatformConfigError.unsupportedSchemaVersion(version)
        }
        self.schemaVersion = version
        self.exportedAt = try c.decodeIfPresent(String.self, forKey: .exportedAt) ?? IsoTimestamp.nowUtcSeconds()
        self.sourceApp = try c.decodeIfPresent(String.self, forKey: .sourceApp) ?? "unknown"
        self.subscriptions = try c.decodeIfPresent([CrossPlatformSubscription].self, forKey: .subscriptions) ?? []
        self.userRules = try c.decodeIfPresent([UserRule].self, forKey: .userRules) ?? []
        self.allowlist = try c.decodeIfPresent([String].self, forKey: .allowlist) ?? []
        self.allowlistInverted = try c.decodeIfPresent(Bool.self, forKey: .allowlistInverted) ?? false
        self.dns = try c.decodeIfPresent(CrossPlatformDnsConfig.self, forKey: .dns) ?? CrossPlatformDnsConfig()
        self.stealth = try c.decodeIfPresent(StealthSettings.self, forKey: .stealth) ?? StealthSettings()
        self.ios = try c.decodeIfPresent(IosExtensionConfig.self, forKey: .ios)
    }

    /// Exports AppSettings into Schema v1 without any sensitive credentials (no WebDAV password/token, no Home API token).
    public static func export(from settings: AppSettings, exportedAt: String = IsoTimestamp.nowUtcSeconds()) -> CrossPlatformConfigV1 {
        let subs = settings.adBlocker.subscriptions.map {
            CrossPlatformSubscription(
                id: $0.id,
                name: $0.name,
                url: $0.url,
                category: $0.category,
                enabled: $0.enabled
            )
        }
        let dnsFilters = settings.dns.dnsFilters.map {
            CrossPlatformDnsFilter(
                id: $0.id,
                name: $0.name,
                url: $0.url,
                enabled: $0.enabled
            )
        }
        let iosExt = IosExtensionConfig(
            theme: settings.general.theme,
            language: settings.general.language,
            browsingSecurityEnabled: settings.general.browsingSecurityEnabled,
            dnsBlockingMode: settings.dns.blockingMode,
            safariEnabled: settings.safari.enabled
        )
        return CrossPlatformConfigV1(
            schemaVersion: 1,
            exportedAt: exportedAt,
            sourceApp: AdGodConstants.sourceApp,
            subscriptions: subs,
            userRules: settings.adBlocker.userRules,
            allowlist: settings.adBlocker.allowlist,
            allowlistInverted: settings.adBlocker.allowlistInverted,
            dns: CrossPlatformDnsConfig(
                upstreams: settings.dns.upstreams,
                dnsFilters: dnsFilters,
                dnsUserRules: settings.dns.dnsUserRules
            ),
            stealth: settings.stealth,
            ios: iosExt
        )
    }

    /// Applies an imported Schema v1 payload onto existing AppSettings while strictly preserving isolated local settings:
    /// WebDAV credentials & sync config, VPN/DNS tunnel toggles, AdGod Home connection & token.
    public func apply(to current: AppSettings, samePlatformRestore: Bool = true) -> AppSettings {
        var next = current

        // Subscriptions: preserve builtin definitions if omitted
        var mergedSubs: [FilterSubscription] = []
        var seenSubKeys = Set<String>()
        for sub in self.subscriptions {
            let key = sub.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let dedupKey = key.isEmpty ? "id:\(sub.id.lowercased())" : key
            if seenSubKeys.insert(dedupKey).inserted {
                let existing = current.adBlocker.subscriptions.first(where: {
                    $0.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == key && !key.isEmpty || $0.id == sub.id
                })
                mergedSubs.append(FilterSubscription(
                    id: sub.id,
                    name: sub.name,
                    url: sub.url,
                    category: sub.category,
                    enabled: sub.enabled,
                    ruleCount: existing?.ruleCount ?? 0,
                    lastUpdatedAt: existing?.lastUpdatedAt,
                    builtin: existing?.isBuiltin ?? sub.url.lowercased().hasPrefix("builtin://")
                ))
            }
        }
        // Keep any built-in subscriptions not present in imported config (downgraded to disabled)
        for builtinSub in current.adBlocker.subscriptions where builtinSub.isBuiltin {
            let key = builtinSub.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if !seenSubKeys.contains(key) {
                var disabled = builtinSub
                disabled.enabled = false
                mergedSubs.append(disabled)
            }
        }
        if !mergedSubs.isEmpty {
            next.adBlocker.subscriptions = mergedSubs
        }

        // User rules (deduplicate by trimmed rule)
        var seenRules = Set<String>()
        var dedupedRules: [UserRule] = []
        for r in self.userRules {
            let trimmed = r.rule.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { continue }
            if seenRules.insert(trimmed).inserted {
                dedupedRules.append(UserRule(id: r.id, rule: trimmed, enabled: r.enabled, comment: r.comment))
            }
        }
        next.adBlocker.userRules = dedupedRules

        // Allowlist
        var seenDomains = Set<String>()
        var cleanAllowlist: [String] = []
        for d in self.allowlist {
            let norm = d.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            guard !norm.isEmpty else { continue }
            if seenDomains.insert(norm).inserted {
                cleanAllowlist.append(norm)
            }
        }
        next.adBlocker.allowlist = cleanAllowlist
        next.adBlocker.allowlistInverted = self.allowlistInverted

        // DNS upstreams: iOS supports doh / dot / udp; skip unsupported protocols like doq gracefully
        let supportedUpstreams = self.dns.upstreams.filter { upstream in
            let p = upstream.proto.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            return p == "doh" || p == "dot" || p == "udp"
        }
        if !supportedUpstreams.isEmpty {
            next.dns.upstreams = supportedUpstreams
            if !supportedUpstreams.contains(where: { $0.id == next.dns.activeUpstreamId }) {
                next.dns.activeUpstreamId = supportedUpstreams[0].id
            }
        }

        // DNS filters: preserve built-in definitions if omitted
        var mergedDnsFilters: [DnsFilter] = []
        var seenDnsFilterKeys = Set<String>()
        for df in self.dns.dnsFilters {
            let key = df.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let dedupKey = key.isEmpty ? "id:\(df.id.lowercased())" : key
            if seenDnsFilterKeys.insert(dedupKey).inserted {
                mergedDnsFilters.append(DnsFilter(
                    id: df.id,
                    name: df.name,
                    url: df.url,
                    enabled: df.enabled,
                    builtin: df.url.lowercased().hasPrefix("builtin://")
                ))
            }
        }
        for builtinFilter in current.dns.dnsFilters where builtinFilter.isBuiltin {
            let key = builtinFilter.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if !seenDnsFilterKeys.contains(key) {
                var disabled = builtinFilter
                disabled.enabled = false
                mergedDnsFilters.append(disabled)
            }
        }
        if !mergedDnsFilters.isEmpty {
            next.dns.dnsFilters = mergedDnsFilters
        }

        // DNS user rules
        var seenDnsRules = Set<String>()
        var cleanDnsRules: [String] = []
        for rule in self.dns.dnsUserRules {
            let trimmed = rule.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { continue }
            if seenDnsRules.insert(trimmed).inserted {
                cleanDnsRules.append(trimmed)
            }
        }
        next.dns.dnsUserRules = cleanDnsRules

        // Stealth
        next.stealth = self.stealth

        // Same-platform iOS non-sensitive extension restoration
        if samePlatformRestore, self.sourceApp == AdGodConstants.sourceApp, let iosExt = self.ios {
            next.general.theme = iosExt.theme
            next.general.language = iosExt.language
            next.general.browsingSecurityEnabled = iosExt.browsingSecurityEnabled
            next.dns.blockingMode = iosExt.dnsBlockingMode
            next.safari.enabled = iosExt.safariEnabled
        }

        // Strictly isolated local fields remain untouched:
        next.webdav = current.webdav
        next.adGodHome = current.adGodHome
        next.dns.tunnelEnabled = current.dns.tunnelEnabled
        next.dns.systemDnsProfileEnabled = current.dns.systemDnsProfileEnabled
        next.dns.allowInsecureTls = current.dns.allowInsecureTls

        return next
    }

    public func encodePrettyJson() throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
        return try encoder.encode(self)
    }

    public static func decode(from data: Data) throws -> CrossPlatformConfigV1 {
        let decoder = JSONDecoder()
        do {
            return try decoder.decode(CrossPlatformConfigV1.self, from: data)
        } catch let error as CrossPlatformConfigError {
            throw error
        } catch {
            throw CrossPlatformConfigError.invalidJson(error.localizedDescription)
        }
    }
}

public enum IsoTimestamp {
    /// Fixed-width UTC milliseconds RFC3339 timestamp: `YYYY-MM-DDTHH:MM:SS.sssZ`
    public static func formatUtcMillis(_ date: Date = Date()) -> String {
        let calendar = utcCalendar
        let comps = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second, .nanosecond], from: date)
        let millis = max(0, min(999, (comps.nanosecond ?? 0) / 1_000_000))
        return String(
            format: "%04d-%02d-%02dT%02d:%02d:%02d.%03dZ",
            Int32(comps.year ?? 1970),
            Int32(comps.month ?? 1),
            Int32(comps.day ?? 1),
            Int32(comps.hour ?? 0),
            Int32(comps.minute ?? 0),
            Int32(comps.second ?? 0),
            Int32(millis)
        )
    }

    /// Standard UTC seconds RFC3339 timestamp: `YYYY-MM-DDTHH:MM:SSZ`
    public static func nowUtcSeconds(_ date: Date = Date()) -> String {
        let calendar = utcCalendar
        let comps = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
        return String(
            format: "%04d-%02d-%02dT%02d:%02d:%02dZ",
            Int32(comps.year ?? 1970),
            Int32(comps.month ?? 1),
            Int32(comps.day ?? 1),
            Int32(comps.hour ?? 0),
            Int32(comps.minute ?? 0),
            Int32(comps.second ?? 0)
        )
    }

    /// Compact UTC backup filename timestamp: `YYYYMMDD-HHMMSS`
    public static func formatBackupFileStamp(_ date: Date = Date()) -> String {
        let calendar = utcCalendar
        let comps = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
        return String(
            format: "%04d%02d%02d-%02d%02d%02d",
            Int32(comps.year ?? 1970),
            Int32(comps.month ?? 1),
            Int32(comps.day ?? 1),
            Int32(comps.hour ?? 0),
            Int32(comps.minute ?? 0),
            Int32(comps.second ?? 0)
        )
    }

    /// Parses RFC3339 with or without fractional seconds.
    public static func parse(_ string: String) -> Date? {
        let trimmed = string.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let withFrac = ISO8601DateFormatter()
        withFrac.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let d = withFrac.date(from: trimmed) {
            return d
        }
        let noFrac = ISO8601DateFormatter()
        noFrac.formatOptions = [.withInternetDateTime]
        return noFrac.date(from: trimmed)
    }

    private static var utcCalendar: Calendar {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(secondsFromGMT: 0)!
        return cal
    }
}
