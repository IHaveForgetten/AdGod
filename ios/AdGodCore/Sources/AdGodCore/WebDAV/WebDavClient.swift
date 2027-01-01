import Foundation

/// Transport protocol enabling deterministic offline unit tests for WebDavSyncEngine.
public protocol WebDavRemoteTransport: Sendable {
    func ensureRemoteDirectory(config: WebDavSettings) async throws
    func getFile(config: WebDavSettings, fileName: String) async throws -> WebDavDownloadedFile?
    func putFile(config: WebDavSettings, fileName: String, data: Data, ifMatchEtag: String?) async throws -> String?
    func deleteFile(config: WebDavSettings, fileName: String) async throws
}

/// Native Apple URLSession WebDAV client supporting PROPFIND, recursive MKCOL, PUT, GET, DELETE,
/// Basic Auth, scoped self-signed TLS trust (`allowInsecureTls`), ETag/If-Match, and 32 MB download cap.
public final class WebDavClient: WebDavRemoteTransport, @unchecked Sendable {
    private let timeoutSeconds: TimeInterval

    public init(timeoutSeconds: TimeInterval = 30) {
        self.timeoutSeconds = timeoutSeconds
    }

    // MARK: - Connection & Directory Management

    public func testConnection(config: WebDavSettings) async throws {
        try await ensureRemoteDirectory(config: config)
        _ = try await listBackups(config: config)
    }

    public func ensureRemoteDirectory(config: WebDavSettings) async throws {
        let normUrl = try WebDavPaths.normalizeServerUrl(config.serverUrl)
        let normDir = try WebDavPaths.normalizeRemoteDir(config.remoteDir)
        let segments = WebDavPaths.directorySegments(of: normDir)
        guard !segments.isEmpty else { return }

        var currentPath = ""
        for segment in segments {
            currentPath += "/\(WebDavPaths.encodePathSegment(segment))"
            guard let url = URL(string: normUrl + currentPath + "/") else {
                throw WebDavError.invalidRemoteDir(normDir)
            }
            var req = makeRequest(url: url, method: "MKCOL", config: config)
            req.httpBody = nil
            let (_, response) = try await perform(request: req, config: config)
            let code = response.statusCode
            // 200/201/204/301/405/409 all signify directory created or already exists across Nutstore/Nextcloud/Synology/Alist/Nginx
            if ![200, 201, 204, 301, 405, 409].contains(code) {
                throw WebDavError.httpError(statusCode: code, message: "MKCOL \(currentPath) failed")
            }
        }
    }

    // MARK: - Snapshot Backup Operations (§10)

    public func listBackups(config: WebDavSettings) async throws -> [WebDavBackupEntry] {
        let dirUrl = try WebDavPaths.buildDirectoryURL(serverUrl: config.serverUrl, remoteDir: config.remoteDir)
        var req = makeRequest(url: dirUrl, method: "PROPFIND", config: config)
        req.setValue("1", forHTTPHeaderField: "Depth")
        req.setValue("application/xml; charset=utf-8", forHTTPHeaderField: "Content-Type")
        let propfindBody = """
        <?xml version="1.0" encoding="utf-8" ?>
        <D:propfind xmlns:D="DAV:">
          <D:prop>
            <D:resourcetype/>
            <D:getcontentlength/>
            <D:getlastmodified/>
          </D:prop>
        </D:propfind>
        """
        req.httpBody = Data(propfindBody.utf8)

        let (data, response) = try await perform(request: req, config: config)
        let code = response.statusCode
        if code == 404 {
            return []
        }
        guard (200...299).contains(code) else {
            throw WebDavError.httpError(statusCode: code, message: "PROPFIND failed")
        }
        return try WebDavXmlParser.parseBackupEntries(xmlData: data, remoteDir: config.remoteDir)
    }

    public func uploadBackup(
        config: WebDavSettings,
        settings: AppSettings,
        now: Date = Date()
    ) async throws -> (fileName: String, deletedOldCount: Int) {
        try await ensureRemoteDirectory(config: config)

        let exported = CrossPlatformConfigV1.export(from: settings, exportedAt: IsoTimestamp.nowUtcSeconds(now))
        let plainData = try exported.encodePrettyJson()
        let encPassword = config.encryptionPassword.trimmingCharacters(in: .whitespacesAndNewlines)
        let encrypted = !encPassword.isEmpty

        let payload: Data
        if encrypted {
            payload = try WebDavCrypto.encrypt(
                plaintext: plainData,
                password: encPassword,
                sourceApp: AdGodConstants.sourceApp,
                exportedAt: exported.exportedAt
            )
        } else {
            payload = plainData
        }

        let fileName = WebDavPaths.makeBackupFileName(
            sourceApp: AdGodConstants.sourceApp,
            encrypted: encrypted,
            date: now
        )
        _ = try await putFile(config: config, fileName: fileName, data: payload, ifMatchEtag: nil)

        // Retention policy (§10.2): ONLY prune backups belonging to this platform (`sourceApp == "ios"`).
        var deletedCount = 0
        if config.maxRemoteBackups > 0 {
            let allEntries = (try? await listBackups(config: config)) ?? []
            let samePlatform = allEntries
                .filter { $0.sourceApp == AdGodConstants.sourceApp }
                .sorted { $0.fileName > $1.fileName }
            if samePlatform.count > config.maxRemoteBackups {
                for stale in samePlatform.dropFirst(config.maxRemoteBackups) {
                    if (try? await deleteFile(config: config, fileName: stale.fileName)) != nil {
                        deletedCount += 1
                    }
                }
            }
        }

        return (fileName, deletedCount)
    }

    public func downloadBackup(
        config: WebDavSettings,
        fileName: String,
        overrideEncryptionPassword: String? = nil
    ) async throws -> CrossPlatformConfigV1 {
        try WebDavPaths.validateBackupFileName(fileName)
        guard let downloaded = try await getFile(config: config, fileName: fileName) else {
            throw WebDavError.httpError(statusCode: 404, message: "Backup file not found: \(fileName)")
        }

        let plainData: Data
        if fileName.hasSuffix(".adgod.enc.json") || WebDavCrypto.isEncryptedEnvelope(downloaded.data) {
            let pwd = (overrideEncryptionPassword ?? config.encryptionPassword)
                .trimmingCharacters(in: .whitespacesAndNewlines)
            guard !pwd.isEmpty else {
                throw WebDavError.passwordRequired("Encryption password required to restore \(fileName)")
            }
            plainData = try WebDavCrypto.decrypt(envelopeData: downloaded.data, password: pwd)
        } else {
            plainData = downloaded.data
        }

        return try CrossPlatformConfigV1.decode(from: plainData)
    }

    public func deleteBackup(config: WebDavSettings, fileName: String) async throws {
        try WebDavPaths.validateBackupFileName(fileName)
        try await deleteFile(config: config, fileName: fileName)
    }

    // MARK: - Low-Level Transport Primitives (§11)

    public func getFile(config: WebDavSettings, fileName: String) async throws -> WebDavDownloadedFile? {
        let url = try WebDavPaths.buildFileURL(
            serverUrl: config.serverUrl,
            remoteDir: config.remoteDir,
            fileName: fileName
        )
        let req = makeRequest(url: url, method: "GET", config: config)
        let (data, response) = try await perform(request: req, config: config)
        let code = response.statusCode
        if code == 404 {
            return nil
        }
        guard (200...299).contains(code) else {
            throw WebDavError.httpError(statusCode: code, message: "GET \(fileName) failed")
        }
        let etag = extractHeader(response: response, name: "ETag")
        return WebDavDownloadedFile(data: data, etag: etag)
    }

    public func putFile(
        config: WebDavSettings,
        fileName: String,
        data: Data,
        ifMatchEtag: String?
    ) async throws -> String? {
        let url = try WebDavPaths.buildFileURL(
            serverUrl: config.serverUrl,
            remoteDir: config.remoteDir,
            fileName: fileName
        )
        var req = makeRequest(url: url, method: "PUT", config: config)
        req.setValue("application/json; charset=utf-8", forHTTPHeaderField: "Content-Type")
        if let etag = ifMatchEtag, !etag.isEmpty {
            req.setValue(etag, forHTTPHeaderField: "If-Match")
        }
        req.httpBody = data

        let (_, response) = try await perform(request: req, config: config)
        let code = response.statusCode
        if code == 412 {
            throw WebDavError.preconditionFailed
        }
        if code == 501 {
            throw WebDavError.notImplemented
        }
        guard (200...299).contains(code) else {
            throw WebDavError.httpError(statusCode: code, message: "PUT \(fileName) failed")
        }
        return extractHeader(response: response, name: "ETag")
    }

    public func deleteFile(config: WebDavSettings, fileName: String) async throws {
        let url = try WebDavPaths.buildFileURL(
            serverUrl: config.serverUrl,
            remoteDir: config.remoteDir,
            fileName: fileName
        )
        let req = makeRequest(url: url, method: "DELETE", config: config)
        let (_, response) = try await perform(request: req, config: config)
        let code = response.statusCode
        if code == 404 {
            return
        }
        guard (200...299).contains(code) else {
            throw WebDavError.httpError(statusCode: code, message: "DELETE \(fileName) failed")
        }
    }

    // MARK: - URLSession Helpers

    private func makeRequest(url: URL, method: String, config: WebDavSettings) -> URLRequest {
        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: timeoutSeconds)
        req.httpMethod = method
        req.setValue("AdGod-iOS/\(AdGodConstants.appVersion)", forHTTPHeaderField: "User-Agent")
        if !config.username.isEmpty || !config.password.isEmpty {
            let creds = "\(config.username):\(config.password)"
            let b64 = Data(creds.utf8).base64EncodedString()
            req.setValue("Basic \(b64)", forHTTPHeaderField: "Authorization")
        }
        return req
    }

    private func perform(request: URLRequest, config: WebDavSettings) async throws -> (Data, HTTPURLResponse) {
        let sessionConfig = URLSessionConfiguration.ephemeral
        sessionConfig.timeoutIntervalForRequest = timeoutSeconds
        sessionConfig.timeoutIntervalForResource = timeoutSeconds * 2
        let delegate = ScopedTlsDelegate(allowInsecureTls: config.allowInsecureTls)
        let session = URLSession(configuration: sessionConfig, delegate: delegate, delegateQueue: nil)
        defer {
            session.finishTasksAndInvalidate()
        }

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: request)
        } catch {
            throw WebDavError.networkError(error.localizedDescription)
        }

        guard let http = response as? HTTPURLResponse else {
            throw WebDavError.networkError("Non-HTTP response received")
        }
        if data.count > WebDavPaths.maxDownloadBytes {
            throw WebDavError.responseTooLarge(WebDavPaths.maxDownloadBytes)
        }
        return (data, http)
    }

    private func extractHeader(response: HTTPURLResponse, name: String) -> String? {
        for (k, v) in response.allHeaderFields {
            if String(describing: k).caseInsensitiveCompare(name) == .orderedSame {
                return String(describing: v)
            }
        }
        return nil
    }
}

private final class ScopedTlsDelegate: NSObject, URLSessionDelegate, @unchecked Sendable {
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
