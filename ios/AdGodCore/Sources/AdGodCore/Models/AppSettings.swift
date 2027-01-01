import Foundation

public enum AdGodConstants {
    public static let appName = "AdGod"
    public static let productName = "AdGod for iOS"
    public static let appVersion = "1.0.2"
    public static let buildNumber = "10002"
    public static let sourceApp = "ios"
    public static let appGroupIdentifier = "group.com.adgod.ios"
    public static let safariBlockerBundleId = "com.adgod.ios.SafariContentBlocker"
    public static let packetTunnelBundleId = "com.adgod.ios.PacketTunnel"
    public static let primaryAccentHex = "#67B279"
}

public enum ThemeMode: String, Codable, CaseIterable, Sendable, Equatable {
    case system
    case light
    case dark
}

public enum AppLanguage: String, Codable, CaseIterable, Sendable, Equatable {
    case zhCN = "zh-CN"
    case enUS = "en-US"
}

public struct GeneralSettings: Codable, Equatable, Sendable {
    public var protectionEnabled: Bool
    public var theme: ThemeMode
    public var language: AppLanguage
    public var browsingSecurityEnabled: Bool

    public init(
        protectionEnabled: Bool = true,
        theme: ThemeMode = .system,
        language: AppLanguage = .zhCN,
        browsingSecurityEnabled: Bool = true
    ) {
        self.protectionEnabled = protectionEnabled
        self.theme = theme
        self.language = language
        self.browsingSecurityEnabled = browsingSecurityEnabled
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.protectionEnabled = try c.decodeIfPresent(Bool.self, forKey: .protectionEnabled) ?? true
        self.theme = try c.decodeIfPresent(ThemeMode.self, forKey: .theme) ?? .system
        self.language = try c.decodeIfPresent(AppLanguage.self, forKey: .language) ?? .zhCN
        self.browsingSecurityEnabled = try c.decodeIfPresent(Bool.self, forKey: .browsingSecurityEnabled) ?? true
    }
}

public struct FilterSubscription: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var name: String
    public var url: String
    public var category: String
    public var enabled: Bool
    public var ruleCount: Int
    public var lastUpdatedAt: String?
    public var builtin: Bool

    public init(
        id: String,
        name: String,
        url: String,
        category: String = "ads",
        enabled: Bool = true,
        ruleCount: Int = 0,
        lastUpdatedAt: String? = nil,
        builtin: Bool = false
    ) {
        self.id = id
        self.name = name
        self.url = url
        self.category = category
        self.enabled = enabled
        self.ruleCount = ruleCount
        self.lastUpdatedAt = lastUpdatedAt
        self.builtin = builtin
    }

    public var isBuiltin: Bool {
        builtin || url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased().hasPrefix("builtin://")
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        self.url = try c.decodeIfPresent(String.self, forKey: .url) ?? ""
        self.category = try c.decodeIfPresent(String.self, forKey: .category) ?? "custom"
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.ruleCount = try c.decodeIfPresent(Int.self, forKey: .ruleCount) ?? 0
        self.lastUpdatedAt = try c.decodeIfPresent(String.self, forKey: .lastUpdatedAt)
        let explicitBuiltin = try c.decodeIfPresent(Bool.self, forKey: .builtin) ?? false
        self.builtin = explicitBuiltin || self.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased().hasPrefix("builtin://")
    }
}

public struct UserRule: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var rule: String
    public var enabled: Bool
    public var comment: String?

    public init(
        id: String = UUID().uuidString,
        rule: String,
        enabled: Bool = true,
        comment: String? = nil
    ) {
        self.id = id
        self.rule = rule
        self.enabled = enabled
        self.comment = comment
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.rule = try c.decodeIfPresent(String.self, forKey: .rule) ?? ""
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.comment = try c.decodeIfPresent(String.self, forKey: .comment)
    }
}

public struct AdBlockerSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var subscriptions: [FilterSubscription]
    public var userRules: [UserRule]
    public var allowlist: [String]
    public var allowlistInverted: Bool

    public init(
        enabled: Bool = true,
        subscriptions: [FilterSubscription] = AdBlockerSettings.defaultSubscriptions(),
        userRules: [UserRule] = [],
        allowlist: [String] = [],
        allowlistInverted: Bool = false
    ) {
        self.enabled = enabled
        self.subscriptions = subscriptions
        self.userRules = userRules
        self.allowlist = allowlist
        self.allowlistInverted = allowlistInverted
    }

    public static func defaultSubscriptions() -> [FilterSubscription] {
        [
            FilterSubscription(
                id: "builtin-starter",
                name: "AdGod Built-in Starter Filter",
                url: "builtin://starter_filters.txt",
                category: "ads",
                enabled: true,
                ruleCount: 0,
                lastUpdatedAt: nil,
                builtin: true
            ),
            FilterSubscription(
                id: "easylist",
                name: "EasyList",
                url: "https://easylist.to/easylist/easylist.txt",
                category: "ads",
                enabled: false,
                builtin: false
            ),
            FilterSubscription(
                id: "easyprivacy",
                name: "EasyPrivacy",
                url: "https://easylist.to/easylist/easyprivacy.txt",
                category: "privacy",
                enabled: false,
                builtin: false
            ),
            FilterSubscription(
                id: "easylist-china",
                name: "EasyList China",
                url: "https://filters.adtidy.org/extension/safari/filters/224.txt",
                category: "regional",
                enabled: false,
                builtin: false
            ),
        ]
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.subscriptions = try c.decodeIfPresent([FilterSubscription].self, forKey: .subscriptions) ?? Self.defaultSubscriptions()
        self.userRules = try c.decodeIfPresent([UserRule].self, forKey: .userRules) ?? []
        self.allowlist = try c.decodeIfPresent([String].self, forKey: .allowlist) ?? []
        self.allowlistInverted = try c.decodeIfPresent(Bool.self, forKey: .allowlistInverted) ?? false
    }
}

public struct SafariBlockerSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var compiledRuleCount: Int
    public var lastCompiledAt: String?
    public var lastReloadError: String?

    public init(
        enabled: Bool = true,
        compiledRuleCount: Int = 0,
        lastCompiledAt: String? = nil,
        lastReloadError: String? = nil
    ) {
        self.enabled = enabled
        self.compiledRuleCount = compiledRuleCount
        self.lastCompiledAt = lastCompiledAt
        self.lastReloadError = lastReloadError
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.compiledRuleCount = try c.decodeIfPresent(Int.self, forKey: .compiledRuleCount) ?? 0
        self.lastCompiledAt = try c.decodeIfPresent(String.self, forKey: .lastCompiledAt)
        self.lastReloadError = try c.decodeIfPresent(String.self, forKey: .lastReloadError)
    }
}

public enum DnsBlockingMode: String, Codable, CaseIterable, Sendable, Equatable {
    case nullIp = "null_ip"
    case nxdomain = "nxdomain"
}

public struct DnsUpstream: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var name: String
    public var proto: String
    public var endpoint: String
    public var bootstrapIp: String?

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case proto = "protocol"
        case endpoint
        case bootstrapIp
    }

    public init(
        id: String,
        name: String,
        proto: String,
        endpoint: String,
        bootstrapIp: String? = nil
    ) {
        self.id = id
        self.name = name
        self.proto = proto.lowercased()
        self.endpoint = endpoint
        self.bootstrapIp = bootstrapIp
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        self.proto = (try c.decodeIfPresent(String.self, forKey: .proto) ?? "doh").lowercased()
        self.endpoint = try c.decodeIfPresent(String.self, forKey: .endpoint) ?? ""
        self.bootstrapIp = try c.decodeIfPresent(String.self, forKey: .bootstrapIp)
    }
}

public struct DnsFilter: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var name: String
    public var url: String
    public var enabled: Bool
    public var builtin: Bool

    public init(
        id: String,
        name: String,
        url: String,
        enabled: Bool = true,
        builtin: Bool = false
    ) {
        self.id = id
        self.name = name
        self.url = url
        self.enabled = enabled
        self.builtin = builtin
    }

    public var isBuiltin: Bool {
        builtin || url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased().hasPrefix("builtin://")
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        self.url = try c.decodeIfPresent(String.self, forKey: .url) ?? ""
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        let explicitBuiltin = try c.decodeIfPresent(Bool.self, forKey: .builtin) ?? false
        self.builtin = explicitBuiltin || self.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased().hasPrefix("builtin://")
    }
}

public struct DnsSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var tunnelEnabled: Bool
    public var systemDnsProfileEnabled: Bool
    public var blockingMode: DnsBlockingMode
    public var activeUpstreamId: String
    public var upstreams: [DnsUpstream]
    public var dnsFilters: [DnsFilter]
    public var dnsUserRules: [String]
    public var allowInsecureTls: Bool

    public init(
        enabled: Bool = true,
        tunnelEnabled: Bool = false,
        systemDnsProfileEnabled: Bool = false,
        blockingMode: DnsBlockingMode = .nullIp,
        activeUpstreamId: String = "alidns-doh",
        upstreams: [DnsUpstream] = DnsSettings.defaultUpstreams(),
        dnsFilters: [DnsFilter] = DnsSettings.defaultDnsFilters(),
        dnsUserRules: [String] = [],
        allowInsecureTls: Bool = false
    ) {
        self.enabled = enabled
        self.tunnelEnabled = tunnelEnabled
        self.systemDnsProfileEnabled = systemDnsProfileEnabled
        self.blockingMode = blockingMode
        self.activeUpstreamId = activeUpstreamId
        self.upstreams = upstreams
        self.dnsFilters = dnsFilters
        self.dnsUserRules = dnsUserRules
        self.allowInsecureTls = allowInsecureTls
    }

    public var activeUpstream: DnsUpstream? {
        upstreams.first(where: { $0.id == activeUpstreamId }) ?? upstreams.first
    }

    public static func defaultUpstreams() -> [DnsUpstream] {
        [
            DnsUpstream(
                id: "alidns-doh",
                name: "AliDNS DoH",
                proto: "doh",
                endpoint: "https://dns.alidns.com/dns-query",
                bootstrapIp: "223.5.5.5"
            ),
            DnsUpstream(
                id: "dnspod-doh",
                name: "DNSPod DoH",
                proto: "doh",
                endpoint: "https://doh.pub/dns-query",
                bootstrapIp: "119.29.29.29"
            ),
            DnsUpstream(
                id: "cloudflare-doh",
                name: "Cloudflare DoH",
                proto: "doh",
                endpoint: "https://cloudflare-dns.com/dns-query",
                bootstrapIp: "1.1.1.1"
            ),
            DnsUpstream(
                id: "cloudflare-dot",
                name: "Cloudflare DoT",
                proto: "dot",
                endpoint: "tls://1dot1dot1dot1.cloudflare-dns.com:853",
                bootstrapIp: "1.1.1.1"
            ),
        ]
    }

    public static func defaultDnsFilters() -> [DnsFilter] {
        [
            DnsFilter(
                id: "builtin-dns",
                name: "AdGod Built-in DNS Filter",
                url: "builtin://starter_dns_filters.txt",
                enabled: true,
                builtin: true
            ),
            DnsFilter(
                id: "builtin-threats",
                name: "AdGod Built-in Threats Filter",
                url: "builtin://starter_threats.txt",
                enabled: true,
                builtin: true
            ),
        ]
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.tunnelEnabled = try c.decodeIfPresent(Bool.self, forKey: .tunnelEnabled) ?? false
        self.systemDnsProfileEnabled = try c.decodeIfPresent(Bool.self, forKey: .systemDnsProfileEnabled) ?? false
        self.blockingMode = try c.decodeIfPresent(DnsBlockingMode.self, forKey: .blockingMode) ?? .nullIp
        self.upstreams = try c.decodeIfPresent([DnsUpstream].self, forKey: .upstreams) ?? Self.defaultUpstreams()
        self.activeUpstreamId = try c.decodeIfPresent(String.self, forKey: .activeUpstreamId) ?? self.upstreams.first?.id ?? "alidns-doh"
        self.dnsFilters = try c.decodeIfPresent([DnsFilter].self, forKey: .dnsFilters) ?? Self.defaultDnsFilters()
        self.dnsUserRules = try c.decodeIfPresent([String].self, forKey: .dnsUserRules) ?? []
        self.allowInsecureTls = try c.decodeIfPresent(Bool.self, forKey: .allowInsecureTls) ?? false
    }
}

public struct StealthSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var blockTrackers: Bool
    public var stripTrackingParams: Bool
    public var sendDnt: Bool
    public var hideReferer: Bool
    public var blockWebrtc: Bool

    public init(
        enabled: Bool = true,
        blockTrackers: Bool = true,
        stripTrackingParams: Bool = true,
        sendDnt: Bool = true,
        hideReferer: Bool = false,
        blockWebrtc: Bool = false
    ) {
        self.enabled = enabled
        self.blockTrackers = blockTrackers
        self.stripTrackingParams = stripTrackingParams
        self.sendDnt = sendDnt
        self.hideReferer = hideReferer
        self.blockWebrtc = blockWebrtc
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        self.blockTrackers = try c.decodeIfPresent(Bool.self, forKey: .blockTrackers) ?? true
        self.stripTrackingParams = try c.decodeIfPresent(Bool.self, forKey: .stripTrackingParams) ?? true
        self.sendDnt = try c.decodeIfPresent(Bool.self, forKey: .sendDnt) ?? true
        self.hideReferer = try c.decodeIfPresent(Bool.self, forKey: .hideReferer) ?? false
        self.blockWebrtc = try c.decodeIfPresent(Bool.self, forKey: .blockWebrtc) ?? false
    }
}

public struct AdGodHomeSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var name: String
    public var host: String
    public var apiUrl: String
    public var preferredProtocol: String
    public var dohUrl: String
    public var dotUrl: String
    public var doqUrl: String
    public var udpEndpoint: String
    public var clientId: String
    public var allowInsecureTls: Bool
    public var apiToken: String?
    public var connectedAt: String?

    public init(
        enabled: Bool = false,
        name: String = "AdGod Home",
        host: String = "",
        apiUrl: String = "",
        preferredProtocol: String = "doh",
        dohUrl: String = "",
        dotUrl: String = "",
        doqUrl: String = "",
        udpEndpoint: String = "",
        clientId: String = "ios-device",
        allowInsecureTls: Bool = false,
        apiToken: String? = nil,
        connectedAt: String? = nil
    ) {
        self.enabled = enabled
        self.name = name
        self.host = host
        self.apiUrl = apiUrl
        self.preferredProtocol = preferredProtocol
        self.dohUrl = dohUrl
        self.dotUrl = dotUrl
        self.doqUrl = doqUrl
        self.udpEndpoint = udpEndpoint
        self.clientId = clientId
        self.allowInsecureTls = allowInsecureTls
        self.apiToken = apiToken
        self.connectedAt = connectedAt
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? false
        self.name = try c.decodeIfPresent(String.self, forKey: .name) ?? "AdGod Home"
        self.host = try c.decodeIfPresent(String.self, forKey: .host) ?? ""
        self.apiUrl = try c.decodeIfPresent(String.self, forKey: .apiUrl) ?? ""
        self.preferredProtocol = try c.decodeIfPresent(String.self, forKey: .preferredProtocol) ?? "doh"
        self.dohUrl = try c.decodeIfPresent(String.self, forKey: .dohUrl) ?? ""
        self.dotUrl = try c.decodeIfPresent(String.self, forKey: .dotUrl) ?? ""
        self.doqUrl = try c.decodeIfPresent(String.self, forKey: .doqUrl) ?? ""
        self.udpEndpoint = try c.decodeIfPresent(String.self, forKey: .udpEndpoint) ?? ""
        self.clientId = try c.decodeIfPresent(String.self, forKey: .clientId) ?? "ios-device"
        self.allowInsecureTls = try c.decodeIfPresent(Bool.self, forKey: .allowInsecureTls) ?? false
        self.apiToken = try c.decodeIfPresent(String.self, forKey: .apiToken)
        self.connectedAt = try c.decodeIfPresent(String.self, forKey: .connectedAt)
    }
}

public struct WebDavSyncScope: Codable, Equatable, Sendable {
    public var subscriptions: Bool
    public var userRules: Bool
    public var allowlist: Bool
    public var dnsFilters: Bool
    public var dnsUserRules: Bool
    public var dnsUpstreams: Bool
    public var stealth: Bool

    public init(
        subscriptions: Bool = true,
        userRules: Bool = true,
        allowlist: Bool = true,
        dnsFilters: Bool = true,
        dnsUserRules: Bool = true,
        dnsUpstreams: Bool = false,
        stealth: Bool = true
    ) {
        self.subscriptions = subscriptions
        self.userRules = userRules
        self.allowlist = allowlist
        self.dnsFilters = dnsFilters
        self.dnsUserRules = dnsUserRules
        self.dnsUpstreams = dnsUpstreams
        self.stealth = stealth
    }

    public static let none = WebDavSyncScope(
        subscriptions: false,
        userRules: false,
        allowlist: false,
        dnsFilters: false,
        dnsUserRules: false,
        dnsUpstreams: false,
        stealth: false
    )

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.subscriptions = try c.decodeIfPresent(Bool.self, forKey: .subscriptions) ?? true
        self.userRules = try c.decodeIfPresent(Bool.self, forKey: .userRules) ?? true
        self.allowlist = try c.decodeIfPresent(Bool.self, forKey: .allowlist) ?? true
        self.dnsFilters = try c.decodeIfPresent(Bool.self, forKey: .dnsFilters) ?? true
        self.dnsUserRules = try c.decodeIfPresent(Bool.self, forKey: .dnsUserRules) ?? true
        self.dnsUpstreams = try c.decodeIfPresent(Bool.self, forKey: .dnsUpstreams) ?? false
        self.stealth = try c.decodeIfPresent(Bool.self, forKey: .stealth) ?? true
    }
}

public struct WebDavSettings: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var serverUrl: String
    public var username: String
    public var password: String
    public var remoteDir: String
    public var allowInsecureTls: Bool
    public var encryptionPassword: String
    public var autoBackupEnabled: Bool
    public var autoBackupIntervalHours: Int
    public var maxRemoteBackups: Int
    public var lastBackupAt: String?
    public var lastBackupStatus: String?
    public var lastBackupError: String?

    // §11 Smart Sync extension fields
    public var syncEnabled: Bool
    public var syncIntervalMinutes: Int
    public var syncDeviceId: String
    public var syncScope: WebDavSyncScope
    public var lastSyncAt: String?
    public var lastSyncStatus: String?
    public var lastSyncError: String?
    public var lastSyncRevision: Int64
    public var lastSyncEtag: String?

    public init(
        enabled: Bool = false,
        serverUrl: String = "",
        username: String = "",
        password: String = "",
        remoteDir: String = "/AdGod",
        allowInsecureTls: Bool = false,
        encryptionPassword: String = "",
        autoBackupEnabled: Bool = false,
        autoBackupIntervalHours: Int = 24,
        maxRemoteBackups: Int = 10,
        lastBackupAt: String? = nil,
        lastBackupStatus: String? = nil,
        lastBackupError: String? = nil,
        syncEnabled: Bool = false,
        syncIntervalMinutes: Int = 15,
        syncDeviceId: String = "",
        syncScope: WebDavSyncScope = WebDavSyncScope(),
        lastSyncAt: String? = nil,
        lastSyncStatus: String? = nil,
        lastSyncError: String? = nil,
        lastSyncRevision: Int64 = 0,
        lastSyncEtag: String? = nil
    ) {
        self.enabled = enabled
        self.serverUrl = serverUrl
        self.username = username
        self.password = password
        self.remoteDir = remoteDir
        self.allowInsecureTls = allowInsecureTls
        self.encryptionPassword = encryptionPassword
        self.autoBackupEnabled = autoBackupEnabled
        self.autoBackupIntervalHours = max(1, autoBackupIntervalHours)
        self.maxRemoteBackups = min(max(0, maxRemoteBackups), 100)
        self.lastBackupAt = lastBackupAt
        self.lastBackupStatus = lastBackupStatus
        self.lastBackupError = lastBackupError
        self.syncEnabled = syncEnabled
        self.syncIntervalMinutes = min(max(5, syncIntervalMinutes), 1440)
        self.syncDeviceId = syncDeviceId
        self.syncScope = syncScope
        self.lastSyncAt = lastSyncAt
        self.lastSyncStatus = lastSyncStatus
        self.lastSyncError = lastSyncError
        self.lastSyncRevision = lastSyncRevision
        self.lastSyncEtag = lastSyncEtag
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? false
        self.serverUrl = try c.decodeIfPresent(String.self, forKey: .serverUrl) ?? ""
        self.username = try c.decodeIfPresent(String.self, forKey: .username) ?? ""
        self.password = try c.decodeIfPresent(String.self, forKey: .password) ?? ""
        self.remoteDir = try c.decodeIfPresent(String.self, forKey: .remoteDir) ?? "/AdGod"
        self.allowInsecureTls = try c.decodeIfPresent(Bool.self, forKey: .allowInsecureTls) ?? false
        self.encryptionPassword = try c.decodeIfPresent(String.self, forKey: .encryptionPassword) ?? ""
        self.autoBackupEnabled = try c.decodeIfPresent(Bool.self, forKey: .autoBackupEnabled) ?? false
        self.autoBackupIntervalHours = max(1, try c.decodeIfPresent(Int.self, forKey: .autoBackupIntervalHours) ?? 24)
        self.maxRemoteBackups = min(max(0, try c.decodeIfPresent(Int.self, forKey: .maxRemoteBackups) ?? 10), 100)
        self.lastBackupAt = try c.decodeIfPresent(String.self, forKey: .lastBackupAt)
        self.lastBackupStatus = try c.decodeIfPresent(String.self, forKey: .lastBackupStatus)
        self.lastBackupError = try c.decodeIfPresent(String.self, forKey: .lastBackupError)
        self.syncEnabled = try c.decodeIfPresent(Bool.self, forKey: .syncEnabled) ?? false
        self.syncIntervalMinutes = min(max(5, try c.decodeIfPresent(Int.self, forKey: .syncIntervalMinutes) ?? 15), 1440)
        self.syncDeviceId = try c.decodeIfPresent(String.self, forKey: .syncDeviceId) ?? ""
        self.syncScope = try c.decodeIfPresent(WebDavSyncScope.self, forKey: .syncScope) ?? WebDavSyncScope()
        self.lastSyncAt = try c.decodeIfPresent(String.self, forKey: .lastSyncAt)
        self.lastSyncStatus = try c.decodeIfPresent(String.self, forKey: .lastSyncStatus)
        self.lastSyncError = try c.decodeIfPresent(String.self, forKey: .lastSyncError)
        self.lastSyncRevision = try c.decodeIfPresent(Int64.self, forKey: .lastSyncRevision) ?? 0
        self.lastSyncEtag = try c.decodeIfPresent(String.self, forKey: .lastSyncEtag)
    }

    public mutating func ensureSyncDeviceId() -> String {
        let trimmed = syncDeviceId.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmed.isEmpty {
            return trimmed
        }
        var rng = SystemRandomNumberGenerator()
        let value = UInt32.random(in: 0...UInt32.max, using: &rng)
        let generated = "\(AdGodConstants.sourceApp)-" + String(format: "%08x", value)
        syncDeviceId = generated
        return generated
    }
}

public struct AppSettings: Codable, Equatable, Sendable {
    public var general: GeneralSettings
    public var adBlocker: AdBlockerSettings
    public var safari: SafariBlockerSettings
    public var dns: DnsSettings
    public var stealth: StealthSettings
    public var adGodHome: AdGodHomeSettings
    public var webdav: WebDavSettings

    public init(
        general: GeneralSettings = GeneralSettings(),
        adBlocker: AdBlockerSettings = AdBlockerSettings(),
        safari: SafariBlockerSettings = SafariBlockerSettings(),
        dns: DnsSettings = DnsSettings(),
        stealth: StealthSettings = StealthSettings(),
        adGodHome: AdGodHomeSettings = AdGodHomeSettings(),
        webdav: WebDavSettings = WebDavSettings()
    ) {
        self.general = general
        self.adBlocker = adBlocker
        self.safari = safari
        self.dns = dns
        self.stealth = stealth
        self.adGodHome = adGodHome
        self.webdav = webdav
    }

    public static func makeDefault() -> AppSettings {
        AppSettings()
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.general = try c.decodeIfPresent(GeneralSettings.self, forKey: .general) ?? GeneralSettings()
        self.adBlocker = try c.decodeIfPresent(AdBlockerSettings.self, forKey: .adBlocker) ?? AdBlockerSettings()
        self.safari = try c.decodeIfPresent(SafariBlockerSettings.self, forKey: .safari) ?? SafariBlockerSettings()
        self.dns = try c.decodeIfPresent(DnsSettings.self, forKey: .dns) ?? DnsSettings()
        self.stealth = try c.decodeIfPresent(StealthSettings.self, forKey: .stealth) ?? StealthSettings()
        self.adGodHome = try c.decodeIfPresent(AdGodHomeSettings.self, forKey: .adGodHome) ?? AdGodHomeSettings()
        self.webdav = try c.decodeIfPresent(WebDavSettings.self, forKey: .webdav) ?? WebDavSettings()
    }
}
