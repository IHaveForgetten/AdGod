import Foundation

public enum WebDavError: Error, LocalizedError, Equatable, Sendable {
    case invalidServerUrl(String)
    case invalidRemoteDir(String)
    case invalidFileName(String)
    case passwordRequired(String)
    case decryptionFailed(String)
    case encryptionFailed(String)
    case httpError(statusCode: Int, message: String)
    case preconditionFailed
    case notImplemented
    case responseTooLarge(Int)
    case xmlParseError(String)
    case networkError(String)

    public var isPasswordError: Bool {
        switch self {
        case .passwordRequired, .decryptionFailed:
            return true
        default:
            return false
        }
    }

    public var errorDescription: String? {
        switch self {
        case .invalidServerUrl(let msg):
            return "Invalid WebDAV server URL: \(msg)"
        case .invalidRemoteDir(let msg):
            return "Invalid WebDAV remote directory: \(msg)"
        case .invalidFileName(let name):
            return "Invalid WebDAV file name: \(name)"
        case .passwordRequired(let msg):
            return "ENCRYPTED_PASSWORD_REQUIRED: \(msg)"
        case .decryptionFailed(let msg):
            return "ENCRYPTED_PASSWORD_REQUIRED: Decryption failed (\(msg))"
        case .encryptionFailed(let msg):
            return "Encryption failed: \(msg)"
        case .httpError(let status, let msg):
            return "WebDAV HTTP \(status): \(msg)"
        case .preconditionFailed:
            return "WebDAV HTTP 412: Precondition Failed (ETag mismatch)"
        case .notImplemented:
            return "WebDAV HTTP 501: Conditional request not supported"
        case .responseTooLarge(let limit):
            return "WebDAV response exceeded maximum allowed size (\(limit) bytes)"
        case .xmlParseError(let msg):
            return "Failed to parse WebDAV XML response: \(msg)"
        case .networkError(let msg):
            return "WebDAV network error: \(msg)"
        }
    }
}

public struct WebDavBackupEntry: Codable, Equatable, Identifiable, Sendable {
    public let fileName: String
    public let sourceApp: String
    public let encrypted: Bool
    public let sizeBytes: Int64
    public let lastModified: String?

    public var id: String { fileName }

    public init(
        fileName: String,
        sourceApp: String,
        encrypted: Bool,
        sizeBytes: Int64,
        lastModified: String? = nil
    ) {
        self.fileName = fileName
        self.sourceApp = sourceApp
        self.encrypted = encrypted
        self.sizeBytes = sizeBytes
        self.lastModified = lastModified
    }
}

public struct WebDavSyncResult: Codable, Equatable, Sendable {
    public let ok: Bool
    public let revision: Int64
    public let encrypted: Bool
    public let uploaded: Bool
    public let appliedLocal: Bool
    public let pulledChanges: Int
    public let pushedChanges: Int
    public let tombstonesPruned: Int
    public let syncedAt: String
    public let remoteFileName: String
    public let needsPassword: Bool
    public let error: String?

    public init(
        ok: Bool,
        revision: Int64,
        encrypted: Bool,
        uploaded: Bool,
        appliedLocal: Bool,
        pulledChanges: Int,
        pushedChanges: Int,
        tombstonesPruned: Int,
        syncedAt: String,
        remoteFileName: String,
        needsPassword: Bool,
        error: String?
    ) {
        self.ok = ok
        self.revision = revision
        self.encrypted = encrypted
        self.uploaded = uploaded
        self.appliedLocal = appliedLocal
        self.pulledChanges = pulledChanges
        self.pushedChanges = pushedChanges
        self.tombstonesPruned = tombstonesPruned
        self.syncedAt = syncedAt
        self.remoteFileName = remoteFileName
        self.needsPassword = needsPassword
        self.error = error
    }
}

public struct WebDavDownloadedFile: Equatable, Sendable {
    public let data: Data
    public let etag: String?

    public init(data: Data, etag: String?) {
        self.data = data
        self.etag = etag
    }
}

public enum WebDavPaths {
    public static let plainSyncFileName = "adgod-sync-state.json"
    public static let encryptedSyncFileName = "adgod-sync-state.adgod.enc.json"
    public static let maxDownloadBytes = 32 * 1024 * 1024 // 32 MB per PROTOCOL §11.6

    private static let backupRegexPattern =
        #"^adgod-backup-(desktop|macos|android|ios|home)-[0-9]{8}-[0-9]{6}(\.adgod\.enc)?\.json$"#

    private static let backupRegex: NSRegularExpression? = {
        try? NSRegularExpression(pattern: backupRegexPattern, options: [])
    }()

    public static func normalizeServerUrl(_ raw: String) throws -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            throw WebDavError.invalidServerUrl("Server URL is empty")
        }
        guard let comps = URLComponents(string: trimmed),
              let scheme = comps.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              let host = comps.host, !host.isEmpty
        else {
            throw WebDavError.invalidServerUrl("Only http:// or https:// URLs with valid host are allowed")
        }
        var out = trimmed
        while out.hasSuffix("/") {
            out.removeLast()
        }
        return out
    }

    public static func normalizeRemoteDir(_ raw: String) throws -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.contains("\\") {
            throw WebDavError.invalidRemoteDir("Backslashes are not allowed")
        }
        if trimmed.isEmpty || trimmed == "/" {
            return "/"
        }
        let segments = trimmed.split(separator: "/", omittingEmptySubsequences: true)
        var clean: [String] = []
        for seg in segments {
            let s = String(seg)
            if s == ".." || s == "." {
                throw WebDavError.invalidRemoteDir("Path traversal segments are not allowed")
            }
            if s.contains("\0") {
                throw WebDavError.invalidRemoteDir("Null bytes are not allowed")
            }
            clean.append(s)
        }
        if clean.isEmpty {
            return "/"
        }
        return "/" + clean.joined(separator: "/")
    }

    public static func directorySegments(of normalizedDir: String) -> [String] {
        normalizedDir.split(separator: "/", omittingEmptySubsequences: true).map(String.init)
    }

    public static func remoteFingerprint(serverUrl: String, remoteDir: String) throws -> String {
        let normUrl = try normalizeServerUrl(serverUrl)
        let normDir = try normalizeRemoteDir(remoteDir)
        return "\(normUrl)|\(normDir)"
    }

    public static func makeBackupFileName(
        sourceApp: String = AdGodConstants.sourceApp,
        encrypted: Bool,
        date: Date = Date()
    ) -> String {
        let stamp = IsoTimestamp.formatBackupFileStamp(date)
        let ext = encrypted ? ".adgod.enc.json" : ".json"
        return "adgod-backup-\(sourceApp)-\(stamp)\(ext)"
    }

    public static func parseBackupFileName(_ fileName: String) -> (sourceApp: String, encrypted: Bool)? {
        guard isSafePureFileName(fileName), let regex = backupRegex else {
            return nil
        }
        let range = NSRange(fileName.startIndex..<fileName.endIndex, in: fileName)
        guard let match = regex.firstMatch(in: fileName, options: [], range: range),
              match.numberOfRanges >= 3,
              let sourceRange = Range(match.range(at: 1), in: fileName)
        else {
            return nil
        }
        let sourceApp = String(fileName[sourceRange])
        let encrypted = match.range(at: 2).location != NSNotFound
        return (sourceApp, encrypted)
    }

    public static func validateBackupFileName(_ fileName: String) throws {
        guard parseBackupFileName(fileName) != nil else {
            throw WebDavError.invalidFileName(fileName)
        }
    }

    public static func isSafePureFileName(_ name: String) -> Bool {
        guard !name.isEmpty,
              !name.contains("/"),
              !name.contains("\\"),
              !name.contains(".."),
              !name.contains("\0")
        else {
            return false
        }
        return true
    }

    public static func buildDirectoryURL(serverUrl: String, remoteDir: String) throws -> URL {
        let normUrl = try normalizeServerUrl(serverUrl)
        let normDir = try normalizeRemoteDir(remoteDir)
        let segments = directorySegments(of: normDir)
        let encodedPath: String
        if segments.isEmpty {
            encodedPath = "/"
        } else {
            let encoded = segments.map { encodePathSegment($0) }.joined(separator: "/")
            encodedPath = "/\(encoded)/"
        }
        guard let url = URL(string: normUrl + encodedPath) else {
            throw WebDavError.invalidServerUrl("Unable to construct directory URL")
        }
        return url
    }

    public static func buildFileURL(serverUrl: String, remoteDir: String, fileName: String) throws -> URL {
        guard isSafePureFileName(fileName) else {
            throw WebDavError.invalidFileName(fileName)
        }
        let dirURL = try buildDirectoryURL(serverUrl: serverUrl, remoteDir: remoteDir)
        let encodedName = encodePathSegment(fileName)
        guard let url = URL(string: dirURL.absoluteString + encodedName) else {
            throw WebDavError.invalidFileName(fileName)
        }
        return url
    }

    public static func encodePathSegment(_ segment: String) -> String {
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove(charactersIn: "/?&=#%")
        return segment.addingPercentEncoding(withAllowedCharacters: allowed) ?? segment
    }
}
