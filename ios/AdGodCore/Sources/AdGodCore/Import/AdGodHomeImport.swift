import Foundation

public enum AdGodHomeImportError: Error, LocalizedError, Equatable, Sendable {
    case invalidScheme
    case invalidHostPath
    case unsupportedVersion(Int)
    case missingEndpoint
    case invalidUrl(field: String, value: String)
    case invalidClientId(String)
    case invalidProtocol(String)
    case invalidJson(String)
    case unsupportedJsonFormat

    public var errorDescription: String? {
        switch self {
        case .invalidScheme:
            return "Invalid URI scheme; expected adgod://home"
        case .invalidHostPath:
            return "Invalid URI target; expected adgod://home"
        case .unsupportedVersion(let v):
            return "Unsupported AdGod Home import version \(v); please update AdGod for iOS."
        case .missingEndpoint:
            return "Profile must include at least one of api, host, or DNS endpoint."
        case .invalidUrl(let field, let value):
            return "Invalid or disallowed \(field) value: \(value)"
        case .invalidClientId(let cid):
            return "Invalid clientId '\(cid)'; only [A-Za-z0-9._-] up to 64 characters allowed."
        case .invalidProtocol(let proto):
            return "Unsupported DNS protocol '\(proto)'."
        case .invalidJson(let msg):
            return "Failed to parse JSON: \(msg)"
        case .unsupportedJsonFormat:
            return "Unrecognized JSON file; expected AdGod Home profile or Schema v1 config."
        }
    }
}

public enum ImportedJsonDocument: Equatable, Sendable {
    case homeProfile(AdGodHomeImportProfile)
    case crossPlatformConfig(CrossPlatformConfigV1)
}

public struct AdGodHomeImportProfile: Equatable, Sendable {
    public let profileVersion: Int
    public let name: String
    public let host: String
    public let apiUrl: String?
    public let requestedProtocol: String
    public let effectiveProtocol: String
    public let protocolDowngraded: Bool
    public let downgradeMessage: String?
    public let dohBaseUrl: String?
    public let effectiveDohUrl: String?
    public let dotUrl: String?
    public let doqUrl: String?
    public let udpEndpoint: String?
    public let clientId: String
    public let allowInsecureTls: Bool
    public let apiToken: String?
    public let syncConfig: Bool
    public let targetHint: String?

    public init(
        profileVersion: Int,
        name: String,
        host: String,
        apiUrl: String?,
        requestedProtocol: String,
        effectiveProtocol: String,
        protocolDowngraded: Bool,
        downgradeMessage: String?,
        dohBaseUrl: String?,
        effectiveDohUrl: String?,
        dotUrl: String?,
        doqUrl: String?,
        udpEndpoint: String?,
        clientId: String,
        allowInsecureTls: Bool,
        apiToken: String?,
        syncConfig: Bool,
        targetHint: String?
    ) {
        self.profileVersion = profileVersion
        self.name = name
        self.host = host
        self.apiUrl = apiUrl
        self.requestedProtocol = requestedProtocol
        self.effectiveProtocol = effectiveProtocol
        self.protocolDowngraded = protocolDowngraded
        self.downgradeMessage = downgradeMessage
        self.dohBaseUrl = dohBaseUrl
        self.effectiveDohUrl = effectiveDohUrl
        self.dotUrl = dotUrl
        self.doqUrl = doqUrl
        self.udpEndpoint = udpEndpoint
        self.clientId = clientId
        self.allowInsecureTls = allowInsecureTls
        self.apiToken = apiToken
        self.syncConfig = syncConfig
        self.targetHint = targetHint
    }

    public var hasApiToken: Bool {
        guard let token = apiToken else { return false }
        return !token.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    public var maskedApiToken: String? {
        Self.redactToken(apiToken)
    }

    /// Effective DNS upstream endpoint chosen for iOS (`doh`, `dot`, or `udp`).
    public var effectiveEndpoint: String {
        switch effectiveProtocol {
        case "doh":
            return effectiveDohUrl ?? dohBaseUrl ?? ""
        case "dot":
            return dotUrl ?? ""
        case "udp":
            return udpEndpoint ?? (host.isEmpty ? "" : "\(host):53")
        default:
            return effectiveDohUrl ?? dotUrl ?? udpEndpoint ?? ""
        }
    }

    public static func redactToken(_ token: String?) -> String? {
        guard let raw = token?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return nil
        }
        if raw.count <= 8 {
            return "****"
        }
        let prefix = raw.prefix(4)
        let suffix = raw.suffix(4)
        return "\(prefix)••••\(suffix)"
    }
}

public enum AdGodHomeImportParser {
    private static let allowedProtocols: Set<String> = ["doh", "dot", "doq", "udp"]
    private static let blockedSchemes: [String] = ["javascript:", "file:", "data:", "vbscript:", "ftp:"]

    /// Auto-detects whether a `.json` file is an `.adgod-home.json` connect profile or a Schema v1 config.
    public static func parseJsonDocument(_ data: Data) throws -> ImportedJsonDocument {
        guard let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw AdGodHomeImportError.invalidJson("Root element is not a JSON object")
        }
        if let typeStr = obj["type"] as? String, typeStr == "adgod-home-connect" {
            let profile = try parseOfflineProfileJson(data)
            return .homeProfile(profile)
        }
        if obj["schemaVersion"] != nil {
            do {
                let config = try CrossPlatformConfigV1.decode(from: data)
                return .crossPlatformConfig(config)
            } catch {
                throw AdGodHomeImportError.invalidJson(error.localizedDescription)
            }
        }
        throw AdGodHomeImportError.unsupportedJsonFormat
    }

    /// Parses an `adgod://home?...` deep link strictly per PROTOCOL §6.3.
    public static func parseDeepLink(_ rawUri: String) throws -> AdGodHomeImportProfile {
        let trimmed = rawUri.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let components = URLComponents(string: trimmed) else {
            throw AdGodHomeImportError.invalidScheme
        }
        guard (components.scheme ?? "").lowercased() == "adgod" else {
            throw AdGodHomeImportError.invalidScheme
        }
        guard (components.host ?? "").lowercased() == "home" else {
            throw AdGodHomeImportError.invalidHostPath
        }

        var params: [String: String] = [:]
        for item in components.queryItems ?? [] {
            if let value = item.value {
                params[item.name.lowercased()] = value
            }
        }

        let version: Int
        if let vStr = params["v"], !vStr.isEmpty {
            guard let parsed = Int(vStr), parsed >= 1 else {
                throw AdGodHomeImportError.unsupportedVersion(0)
            }
            if parsed > 1 {
                throw AdGodHomeImportError.unsupportedVersion(parsed)
            }
            version = parsed
        } else {
            version = 1
        }

        return try buildValidatedProfile(
            version: version,
            name: params["name"],
            host: params["host"],
            api: params["api"],
            proto: params["proto"],
            doh: params["doh"],
            dot: params["dot"],
            doq: params["doq"],
            udp: params["udp"],
            cid: params["cid"],
            insecure: parseBoolFlag(params["insecure"]),
            token: params["token"],
            sync: parseBoolFlag(params["sync"]),
            target: params["target"]
        )
    }

    /// Parses an offline `.adgod-home.json` file strictly per PROTOCOL §6.3.
    public static func parseOfflineProfileJson(_ data: Data) throws -> AdGodHomeImportProfile {
        struct RawDnsAddresses: Decodable {
            let udp: String?
            let tcp: String?
            let doh: String?
            let dot: String?
            let doq: String?
        }
        struct RawProfile: Decodable {
            let profileVersion: Int?
            let type: String?
            let name: String?
            let host: String?
            let apiUrl: String?
            let preferredProtocol: String?
            let dnsAddresses: RawDnsAddresses?
            let clientId: String?
            let allowInsecureTls: Bool?
            let apiToken: String?
            let syncConfig: Bool?
            let target: String?
        }

        let raw: RawProfile
        do {
            raw = try JSONDecoder().decode(RawProfile.self, from: data)
        } catch {
            throw AdGodHomeImportError.invalidJson(error.localizedDescription)
        }

        if let typeStr = raw.type, typeStr != "adgod-home-connect" {
            throw AdGodHomeImportError.unsupportedJsonFormat
        }
        let version = raw.profileVersion ?? 1
        if version < 1 || version > 1 {
            throw AdGodHomeImportError.unsupportedVersion(version)
        }

        return try buildValidatedProfile(
            version: version,
            name: raw.name,
            host: raw.host,
            api: raw.apiUrl,
            proto: raw.preferredProtocol,
            doh: raw.dnsAddresses?.doh,
            dot: raw.dnsAddresses?.dot,
            doq: raw.dnsAddresses?.doq,
            udp: raw.dnsAddresses?.udp,
            cid: raw.clientId,
            insecure: raw.allowInsecureTls ?? false,
            token: raw.apiToken,
            sync: raw.syncConfig ?? false,
            target: raw.target
        )
    }

    /// Appends `/<urlEncoded(clientId)>` to a DoH URL ending with `/dns-query` without duplicating.
    public static func buildEffectiveDohUrl(baseDoh: String, clientId: String) -> String {
        let trimmedBase = baseDoh.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedCid = clientId.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedBase.isEmpty, !trimmedCid.isEmpty else {
            return trimmedBase
        }
        guard var comps = URLComponents(string: trimmedBase) else {
            return trimmedBase
        }

        var path = comps.percentEncodedPath
        while path.hasSuffix("/") && path.count > 1 {
            path.removeLast()
        }

        let allowed = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._-")
        let encodedCid = trimmedCid.addingPercentEncoding(withAllowedCharacters: allowed) ?? trimmedCid

        if path.hasSuffix("/dns-query/\(encodedCid)") || path.hasSuffix("/dns-query/\(trimmedCid)") {
            comps.percentEncodedPath = path
            return comps.string ?? trimmedBase
        }

        if path.hasSuffix("/dns-query") {
            comps.percentEncodedPath = "\(path)/\(encodedCid)"
            return comps.string ?? trimmedBase
        }

        return trimmedBase
    }

    /// Applies a user-confirmed profile onto AppSettings.
    public static func apply(profile: AdGodHomeImportProfile, to current: AppSettings) -> AppSettings {
        var next = current
        next.adGodHome = AdGodHomeSettings(
            enabled: true,
            name: profile.name,
            host: profile.host,
            apiUrl: profile.apiUrl ?? "",
            preferredProtocol: profile.effectiveProtocol,
            dohUrl: profile.effectiveDohUrl ?? profile.dohBaseUrl ?? "",
            dotUrl: profile.dotUrl ?? "",
            doqUrl: profile.doqUrl ?? "",
            udpEndpoint: profile.udpEndpoint ?? "",
            clientId: profile.clientId,
            allowInsecureTls: profile.allowInsecureTls,
            apiToken: profile.apiToken,
            connectedAt: IsoTimestamp.nowUtcSeconds()
        )

        let endpoint = profile.effectiveEndpoint
        if !endpoint.isEmpty {
            let upstreamId = "adgod-home"
            let bootstrap: String? = isIpLiteral(profile.host) ? profile.host : nil
            let upstream = DnsUpstream(
                id: upstreamId,
                name: profile.name,
                proto: profile.effectiveProtocol,
                endpoint: endpoint,
                bootstrapIp: bootstrap
            )
            if let idx = next.dns.upstreams.firstIndex(where: { $0.id == upstreamId }) {
                next.dns.upstreams[idx] = upstream
            } else {
                next.dns.upstreams.insert(upstream, at: 0)
            }
            next.dns.activeUpstreamId = upstreamId
        }

        next.dns.enabled = true
        next.dns.allowInsecureTls = profile.allowInsecureTls
        return next
    }

    // MARK: - Validation Internals

    private static func buildValidatedProfile(
        version: Int,
        name: String?,
        host rawHost: String?,
        api rawApi: String?,
        proto rawProto: String?,
        doh rawDoh: String?,
        dot rawDot: String?,
        doq rawDoq: String?,
        udp rawUdp: String?,
        cid rawCid: String?,
        insecure: Bool,
        token rawToken: String?,
        sync: Bool,
        target: String?
    ) throws -> AdGodHomeImportProfile {
        let displayName = {
            let t = (name ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            return t.isEmpty ? "AdGod Home" : t
        }()

        // Validate clientId (`[A-Za-z0-9._-]`, <= 64 chars)
        let cidTrimmed = (rawCid ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let finalClientId: String
        if cidTrimmed.isEmpty {
            finalClientId = "ios-device"
        } else {
            guard isValidClientId(cidTrimmed) else {
                throw AdGodHomeImportError.invalidClientId(cidTrimmed)
            }
            finalClientId = cidTrimmed
        }

        // Validate HTTP(S) URLs: `api` and `doh`
        let validatedApi = try validateHttpUrl(rawApi, field: "api", stripTrailingSlash: true)
        let validatedDoh = try validateHttpUrl(rawDoh, field: "doh", stripTrailingSlash: false)

        // Validate `dot` (`tls://host:port` or `host:port`)
        let validatedDot = try validateHostPortOrScheme(rawDot, expectedScheme: "tls", defaultPort: 853, field: "dot")

        // Validate `doq` (`quic://host:port` or `host:port`)
        let validatedDoq = try validateHostPortOrScheme(rawDoq, expectedScheme: "quic", defaultPort: 853, field: "doq")

        // Derive host from explicit host or available endpoints
        let explicitHost = try validateHostString(rawHost)
        let resolvedHost = explicitHost
            ?? extractHost(fromUrl: validatedApi)
            ?? extractHost(fromUrl: validatedDoh)
            ?? extractHost(fromUrl: validatedDot)
            ?? extractHost(fromUrl: validatedDoq)
            ?? extractHostFromUdp(rawUdp)
            ?? ""

        // Validate `udp` (`udp://host:port`, `host:port`, or pure port combined with resolvedHost)
        let validatedUdp = try validateUdpEndpoint(rawUdp, fallbackHost: resolvedHost)

        // Must have at least one endpoint or host
        if validatedApi == nil && resolvedHost.isEmpty && validatedDoh == nil && validatedDot == nil && validatedDoq == nil && validatedUdp == nil {
            throw AdGodHomeImportError.missingEndpoint
        }

        // Determine requested protocol
        let requestedProto: String
        if let p = rawProto?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(), !p.isEmpty {
            guard allowedProtocols.contains(p) else {
                throw AdGodHomeImportError.invalidProtocol(p)
            }
            requestedProto = p
        } else if validatedDoh != nil {
            requestedProto = "doh"
        } else if validatedDot != nil {
            requestedProto = "dot"
        } else if validatedDoq != nil {
            requestedProto = "doq"
        } else {
            requestedProto = "udp"
        }

        // Auto-downgrade DoQ on iOS (`doh -> dot -> udp`) per PROTOCOL §6.3
        let effectiveProto: String
        let downgraded: Bool
        let downgradeNotice: String?
        let finalUdp: String?

        if requestedProto == "doq" {
            if validatedDoh != nil {
                effectiveProto = "doh"
                finalUdp = validatedUdp
            } else if validatedDot != nil {
                effectiveProto = "dot"
                finalUdp = validatedUdp
            } else if validatedUdp != nil {
                effectiveProto = "udp"
                finalUdp = validatedUdp
            } else if !resolvedHost.isEmpty {
                effectiveProto = "udp"
                finalUdp = "\(resolvedHost):53"
            } else {
                throw AdGodHomeImportError.missingEndpoint
            }
            downgraded = true
            downgradeNotice = "AdGod for iOS does not support native DoQ; automatically switched from DoQ to \(effectiveProto.uppercased())."
        } else {
            effectiveProto = requestedProto
            downgraded = false
            downgradeNotice = nil
            if requestedProto == "udp" && validatedUdp == nil && !resolvedHost.isEmpty {
                finalUdp = "\(resolvedHost):53"
            } else {
                finalUdp = validatedUdp
            }
        }

        let effectiveDoh = validatedDoh.map { buildEffectiveDohUrl(baseDoh: $0, clientId: finalClientId) }

        let cleanToken: String? = {
            guard let t = rawToken?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else {
                return nil
            }
            return t
        }()

        return AdGodHomeImportProfile(
            profileVersion: version,
            name: displayName,
            host: resolvedHost,
            apiUrl: validatedApi,
            requestedProtocol: requestedProto,
            effectiveProtocol: effectiveProto,
            protocolDowngraded: downgraded,
            downgradeMessage: downgradeNotice,
            dohBaseUrl: validatedDoh,
            effectiveDohUrl: effectiveDoh,
            dotUrl: validatedDot,
            doqUrl: validatedDoq,
            udpEndpoint: finalUdp,
            clientId: finalClientId,
            allowInsecureTls: insecure,
            apiToken: cleanToken,
            syncConfig: sync,
            targetHint: target?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        )
    }

    private static func validateHttpUrl(_ raw: String?, field: String, stripTrailingSlash: Bool) throws -> String? {
        guard let str = raw?.trimmingCharacters(in: .whitespacesAndNewlines), !str.isEmpty else {
            return nil
        }
        let lower = str.lowercased()
        for bad in blockedSchemes where lower.hasPrefix(bad) {
            throw AdGodHomeImportError.invalidUrl(field: field, value: str)
        }
        guard let comps = URLComponents(string: str),
              let scheme = comps.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              let host = comps.host, !host.isEmpty
        else {
            throw AdGodHomeImportError.invalidUrl(field: field, value: str)
        }
        var out = str
        if stripTrailingSlash {
            while out.hasSuffix("/") {
                out.removeLast()
            }
        }
        return out
    }

    private static func validateHostPortOrScheme(
        _ raw: String?,
        expectedScheme: String,
        defaultPort: Int,
        field: String
    ) throws -> String? {
        guard let str = raw?.trimmingCharacters(in: .whitespacesAndNewlines), !str.isEmpty else {
            return nil
        }
        let lower = str.lowercased()
        for bad in blockedSchemes where lower.hasPrefix(bad) {
            throw AdGodHomeImportError.invalidUrl(field: field, value: str)
        }
        let candidate: String
        if str.contains("://") {
            guard lower.hasPrefix("\(expectedScheme)://") else {
                throw AdGodHomeImportError.invalidUrl(field: field, value: str)
            }
            candidate = str
        } else {
            candidate = "\(expectedScheme)://\(str)"
        }
        guard let comps = URLComponents(string: candidate),
              let host = comps.host, !host.isEmpty
        else {
            throw AdGodHomeImportError.invalidUrl(field: field, value: str)
        }
        let port = comps.port ?? defaultPort
        guard (1...65535).contains(port) else {
            throw AdGodHomeImportError.invalidUrl(field: field, value: str)
        }
        return "\(expectedScheme)://\(formatHost(host)):\(port)"
    }

    private static func validateUdpEndpoint(_ raw: String?, fallbackHost: String) throws -> String? {
        guard let str = raw?.trimmingCharacters(in: .whitespacesAndNewlines), !str.isEmpty else {
            return nil
        }
        let lower = str.lowercased()
        for bad in blockedSchemes where lower.hasPrefix(bad) {
            throw AdGodHomeImportError.invalidUrl(field: "udp", value: str)
        }
        // Pure port number combined with host
        if let port = Int(str), (1...65535).contains(port) {
            guard !fallbackHost.isEmpty else {
                throw AdGodHomeImportError.invalidUrl(field: "udp", value: str)
            }
            return "\(formatHost(fallbackHost)):\(port)"
        }

        let candidate: String
        if str.contains("://") {
            guard lower.hasPrefix("udp://") else {
                throw AdGodHomeImportError.invalidUrl(field: "udp", value: str)
            }
            candidate = str
        } else {
            candidate = "udp://\(str)"
        }

        guard let comps = URLComponents(string: candidate),
              let host = comps.host, !host.isEmpty
        else {
            throw AdGodHomeImportError.invalidUrl(field: "udp", value: str)
        }
        let port = comps.port ?? 53
        guard (1...65535).contains(port) else {
            throw AdGodHomeImportError.invalidUrl(field: "udp", value: str)
        }
        return "\(formatHost(host)):\(port)"
    }

    private static func validateHostString(_ raw: String?) throws -> String? {
        guard let str = raw?.trimmingCharacters(in: .whitespacesAndNewlines), !str.isEmpty else {
            return nil
        }
        let lower = str.lowercased()
        for bad in blockedSchemes where lower.hasPrefix(bad) {
            throw AdGodHomeImportError.invalidUrl(field: "host", value: str)
        }
        if str.contains("/") || str.contains(" ") || str.contains("\\") {
            throw AdGodHomeImportError.invalidUrl(field: "host", value: str)
        }
        return str
    }

    private static func extractHost(fromUrl urlString: String?) -> String? {
        guard let str = urlString, let comps = URLComponents(string: str) else { return nil }
        return comps.host
    }

    private static func extractHostFromUdp(_ raw: String?) -> String? {
        guard let str = raw?.trimmingCharacters(in: .whitespacesAndNewlines), !str.isEmpty else { return nil }
        if Int(str) != nil { return nil }
        let candidate = str.contains("://") ? str : "udp://\(str)"
        return URLComponents(string: candidate)?.host
    }

    private static func isValidClientId(_ cid: String) -> Bool {
        guard !cid.isEmpty, cid.count <= 64 else { return false }
        for scalar in cid.unicodeScalars {
            let v = scalar.value
            let ok = (v >= 65 && v <= 90)
                || (v >= 97 && v <= 122)
                || (v >= 48 && v <= 57)
                || v == 46 || v == 95 || v == 45
            if !ok { return false }
        }
        return true
    }

    private static func parseBoolFlag(_ raw: String?) -> Bool {
        guard let s = raw?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() else {
            return false
        }
        return s == "1" || s == "true" || s == "yes"
    }

    private static func formatHost(_ host: String) -> String {
        if host.contains(":") && !host.hasPrefix("[") {
            return "[\(host)]"
        }
        return host
    }

    private static func isIpLiteral(_ host: String) -> Bool {
        let clean = host.trimmingCharacters(in: CharacterSet(charactersIn: "[]"))
        let parts = clean.split(separator: ".")
        if parts.count == 4 && parts.allSatisfy({ Int($0).map { (0...255).contains($0) } ?? false }) {
            return true
        }
        return clean.contains(":")
    }
}
