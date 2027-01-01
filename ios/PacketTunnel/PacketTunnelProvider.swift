import AdGodCore
import Darwin
import Foundation
import Network
import NetworkExtension
import Security

/// Lightweight pure-DNS local VPN PacketTunnelProvider.
/// Routes ONLY the virtual DNS IP (`10.111.222.2/32`) through the tunnel so all regular app traffic
/// stays on the native iOS network stack with zero throughput penalty and minimal battery usage.
final class PacketTunnelProvider: NEPacketTunnelProvider {
    private static let tunnelAddress = "10.111.222.1"
    private static let tunnelSubnetMask = "255.255.255.0"
    private static let virtualDnsServer = "10.111.222.2"

    private let store = AppGroupStore.shared
    private let stateLock = NSLock()
    private var settings: AppSettings = AppSettings.makeDefault()
    private var filterEngine = DnsFilterEngine()
    private var lastSettingsMtime: Date?
    private var isStopping = false
    private let forwardQueue = DispatchQueue(label: "com.adgod.ios.packettunnel.dns", attributes: .concurrent)

    override func startTunnel(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        isStopping = false
        reloadConfiguration(force: true)

        let networkSettings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: Self.virtualDnsServer)
        networkSettings.mtu = 1500

        let ipv4 = NEIPv4Settings(
            addresses: [Self.tunnelAddress],
            subnetMasks: [Self.tunnelSubnetMask]
        )
        // Route ONLY virtual DNS IP into packetFlow so normal TCP/UDP app connections bypass the tunnel completely.
        ipv4.includedRoutes = [
            NEIPv4Route(destinationAddress: Self.virtualDnsServer, subnetMask: "255.255.255.255"),
        ]
        networkSettings.ipv4Settings = ipv4

        let dnsSettings = NEDNSSettings(servers: [Self.virtualDnsServer])
        dnsSettings.matchDomains = [""]
        networkSettings.dnsSettings = dnsSettings

        setTunnelNetworkSettings(networkSettings) { [weak self] error in
            if let error {
                completionHandler(error)
                return
            }
            self?.beginPacketReadLoop()
            completionHandler(nil)
        }
    }

    override func stopTunnel(
        with reason: NEProviderStopReason,
        completionHandler: @escaping () -> Void
    ) {
        stateLock.lock()
        isStopping = true
        stateLock.unlock()
        completionHandler()
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)?) {
        if let command = String(data: messageData, encoding: .utf8), command == "reload" {
            reloadConfiguration(force: true)
            completionHandler?(Data("ok".utf8))
            return
        }
        completionHandler?(nil)
    }

    // MARK: - Configuration Hot Reload

    private func reloadConfiguration(force: Bool) {
        let attrs = try? FileManager.default.attributesOfItem(atPath: store.settingsURL.path)
        let mtime = attrs?[.modificationDate] as? Date

        stateLock.lock()
        let needsReload = force || (mtime != nil && mtime != lastSettingsMtime)
        stateLock.unlock()

        guard needsReload else { return }

        let loaded = store.loadSettings()
        let newEngine = DnsFilterEngine()
        newEngine.configure(settings: loaded) { [store] filterId in
            store.cachedFilterText(for: filterId)
        }

        stateLock.lock()
        self.settings = loaded
        self.filterEngine = newEngine
        self.lastSettingsMtime = mtime
        stateLock.unlock()
    }

    private func snapshotState() -> (settings: AppSettings, engine: DnsFilterEngine, stopping: Bool) {
        stateLock.lock()
        defer { stateLock.unlock() }
        return (settings, filterEngine, isStopping)
    }

    // MARK: - Packet Flow Loop

    private func beginPacketReadLoop() {
        packetFlow.readPackets { [weak self] packets, protocols in
            guard let self else { return }
            let state = self.snapshotState()
            guard !state.stopping else { return }

            self.reloadConfiguration(force: false)

            for (index, packet) in packets.enumerated() {
                let proto = index < protocols.count ? protocols[index].int32Value : AF_INET
                guard proto == AF_INET else { continue }
                self.handleIPv4Packet(packet)
            }

            self.beginPacketReadLoop()
        }
    }

    private func handleIPv4Packet(_ packet: Data) {
        guard let parsed = DnsPacketCodec.parseIPv4UdpDnsQuery(packet: packet) else {
            return
        }

        let startTime = Date()
        let snapshot = snapshotState()
        let currentSettings = snapshot.settings
        let engine = snapshot.engine

        // Check bootstrap hostname bypass so DoH/DoT upstream hostname itself never deadlocks or gets blocked
        let upstream = currentSettings.dns.activeUpstream
        let upstreamHost = extractHost(from: upstream)

        if let uHost = upstreamHost, !uHost.isEmpty, parsed.domain.caseInsensitiveCompare(uHost) == .orderedSame {
            let bootstrapIp = upstream?.bootstrapIp ?? "223.5.5.5"
            forwardQueue.async { [weak self] in
                Task {
                    let reply = await self?.forwardViaUdp(
                        queryPayload: parsed.dnsPayload,
                        host: bootstrapIp,
                        port: 53
                    )
                    if let reply, let wrapped = DnsPacketCodec.wrapIPv4UdpResponse(original: parsed, dnsResponsePayload: reply) {
                        self?.packetFlow.writePackets([wrapped], withProtocols: [NSNumber(value: AF_INET)])
                    }
                }
            }
            return
        }

        // Run DNS filter engine
        let evaluation = engine.evaluate(domain: parsed.domain)
        if evaluation.isBlocked {
            let blockedPayload = DnsPacketCodec.buildBlockedDnsResponse(
                for: parsed,
                mode: currentSettings.dns.blockingMode
            )
            if let wrapped = DnsPacketCodec.wrapIPv4UdpResponse(original: parsed, dnsResponsePayload: blockedPayload) {
                packetFlow.writePackets([wrapped], withProtocols: [NSNumber(value: AF_INET)])
            }
            let latencyMs = max(1, Int(Date().timeIntervalSince(startTime) * 1000.0))
            store.recordEvent(
                domain: parsed.domain,
                queryType: parsed.queryTypeName,
                action: evaluation.action,
                matchedRule: evaluation.matchedRule,
                latencyMs: latencyMs
            )
            return
        }

        // Allowed: forward asynchronously to configured upstream (DoH / DoT / UDP)
        forwardQueue.async { [weak self] in
            guard let self else { return }
            Task {
                let responsePayload = await self.forwardToUpstream(
                    queryPayload: parsed.dnsPayload,
                    upstream: upstream,
                    allowInsecureTls: currentSettings.dns.allowInsecureTls
                )
                if let responsePayload,
                   let wrapped = DnsPacketCodec.wrapIPv4UdpResponse(original: parsed, dnsResponsePayload: responsePayload)
                {
                    self.packetFlow.writePackets([wrapped], withProtocols: [NSNumber(value: AF_INET)])
                }
                let latencyMs = max(1, Int(Date().timeIntervalSince(startTime) * 1000.0))
                self.store.recordEvent(
                    domain: parsed.domain,
                    queryType: parsed.queryTypeName,
                    action: .allowed,
                    matchedRule: evaluation.matchedRule,
                    latencyMs: latencyMs
                )
            }
        }
    }

    // MARK: - Upstream DNS Forwarders (DoH / DoT / UDP)

    private func forwardToUpstream(
        queryPayload: Data,
        upstream: DnsUpstream?,
        allowInsecureTls: Bool
    ) async -> Data? {
        guard let upstream else {
            return await forwardViaUdp(queryPayload: queryPayload, host: "223.5.5.5", port: 53)
        }

        switch upstream.proto.lowercased() {
        case "doh":
            if let data = await forwardViaDoh(
                queryPayload: queryPayload,
                endpoint: upstream.endpoint,
                allowInsecureTls: allowInsecureTls
            ) {
                return data
            }
        case "dot":
            if let (host, port) = parseHostPort(endpoint: upstream.endpoint, defaultPort: 853),
               let data = await forwardViaDot(
                   queryPayload: queryPayload,
                   host: host,
                   port: port,
                   allowInsecureTls: allowInsecureTls
               )
            {
                return data
            }
        case "udp":
            if let (host, port) = parseHostPort(endpoint: upstream.endpoint, defaultPort: 53),
               let data = await forwardViaUdp(queryPayload: queryPayload, host: host, port: port)
            {
                return data
            }
        default:
            break
        }

        // Safe fallback to bootstrap IP or public DNS UDP to prevent total DNS outage
        let fallbackIp = upstream.bootstrapIp ?? "223.5.5.5"
        return await forwardViaUdp(queryPayload: queryPayload, host: fallbackIp, port: 53)
    }

    private func forwardViaDoh(
        queryPayload: Data,
        endpoint: String,
        allowInsecureTls: Bool
    ) async -> Data? {
        guard let url = URL(string: endpoint) else { return nil }
        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 5.0)
        req.httpMethod = "POST"
        req.setValue("application/dns-message", forHTTPHeaderField: "Content-Type")
        req.setValue("application/dns-message", forHTTPHeaderField: "Accept")
        req.httpBody = queryPayload

        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 5.0
        let delegate = TunnelTlsDelegate(allowInsecureTls: allowInsecureTls)
        let session = URLSession(configuration: cfg, delegate: delegate, delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }

        guard let (data, response) = try? await session.data(for: req),
              let http = response as? HTTPURLResponse,
              (200...299).contains(http.statusCode),
              data.count >= 12
        else {
            return nil
        }
        return data
    }

    private func forwardViaDot(
        queryPayload: Data,
        host: String,
        port: UInt16,
        allowInsecureTls: Bool
    ) async -> Data? {
        guard let nwPort = NWEndpoint.Port(rawValue: port) else { return nil }
        let tlsOptions = NWProtocolTLS.Options()
        let verifyQueue = DispatchQueue(label: "com.adgod.ios.packettunnel.dot.tls")
        if allowInsecureTls {
            sec_protocol_options_set_verify_block(
                tlsOptions.securityProtocolOptions,
                { _, _, complete in
                    complete(true)
                },
                verifyQueue
            )
        }
        let params = NWParameters(tls: tlsOptions, tcp: NWProtocolTCP.Options())
        let connection = NWConnection(host: NWEndpoint.Host(host), port: nwPort, using: params)

        var framed = Data()
        framed.reserveCapacity(2 + queryPayload.count)
        framed.append(UInt8((queryPayload.count >> 8) & 0xFF))
        framed.append(UInt8(queryPayload.count & 0xFF))
        framed.append(queryPayload)

        return await withCheckedContinuation { continuation in
            let once = OnceContinuationBox<Data?>(continuation)
            let connQueue = DispatchQueue(label: "com.adgod.ios.packettunnel.dot.io")

            connQueue.asyncAfter(deadline: .now() + 5.0) {
                if once.resume(returning: nil) {
                    connection.cancel()
                }
            }

            connection.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    connection.send(content: framed, completion: .contentProcessed { sendErr in
                        if sendErr != nil {
                            if once.resume(returning: nil) { connection.cancel() }
                            return
                        }
                        // Read 2-byte big-endian length prefix
                        connection.receive(minimumIncompleteLength: 2, maximumLength: 2) { lenData, _, _, recvErr in
                            guard recvErr == nil, let lenData, lenData.count == 2 else {
                                if once.resume(returning: nil) { connection.cancel() }
                                return
                            }
                            let lenBytes = [UInt8](lenData)
                            let msgLen = (Int(lenBytes[0]) << 8) | Int(lenBytes[1])
                            guard msgLen >= 12, msgLen <= 65535 else {
                                if once.resume(returning: nil) { connection.cancel() }
                                return
                            }
                            connection.receive(minimumIncompleteLength: msgLen, maximumLength: msgLen) { body, _, _, bodyErr in
                                let out = (bodyErr == nil && (body?.count ?? 0) >= 12) ? body : nil
                                if once.resume(returning: out) { connection.cancel() }
                            }
                        }
                    })
                case .failed, .cancelled:
                    _ = once.resume(returning: nil)
                default:
                    break
                }
            }
            connection.start(queue: connQueue)
        }
    }

    private func forwardViaUdp(
        queryPayload: Data,
        host: String,
        port: UInt16
    ) async -> Data? {
        guard let nwPort = NWEndpoint.Port(rawValue: port) else { return nil }
        let connection = NWConnection(host: NWEndpoint.Host(host), port: nwPort, using: .udp)

        return await withCheckedContinuation { continuation in
            let once = OnceContinuationBox<Data?>(continuation)
            let connQueue = DispatchQueue(label: "com.adgod.ios.packettunnel.udp.io")

            connQueue.asyncAfter(deadline: .now() + 4.0) {
                if once.resume(returning: nil) {
                    connection.cancel()
                }
            }

            connection.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    connection.send(content: queryPayload, completion: .contentProcessed { sendErr in
                        if sendErr != nil {
                            if once.resume(returning: nil) { connection.cancel() }
                            return
                        }
                        connection.receiveMessage { data, _, _, recvErr in
                            let out = (recvErr == nil && (data?.count ?? 0) >= 12) ? data : nil
                            if once.resume(returning: out) { connection.cancel() }
                        }
                    })
                case .failed, .cancelled:
                    _ = once.resume(returning: nil)
                default:
                    break
                }
            }
            connection.start(queue: connQueue)
        }
    }

    // MARK: - Endpoint Parsing

    private func extractHost(from upstream: DnsUpstream?) -> String? {
        guard let endpoint = upstream?.endpoint.trimmingCharacters(in: .whitespacesAndNewlines),
              !endpoint.isEmpty
        else {
            return nil
        }
        let candidate = endpoint.contains("://") ? endpoint : "udp://\(endpoint)"
        return URLComponents(string: candidate)?.host
    }

    private func parseHostPort(endpoint: String, defaultPort: UInt16) -> (String, UInt16)? {
        let trimmed = endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let candidate = trimmed.contains("://") ? trimmed : "udp://\(trimmed)"
        guard let comps = URLComponents(string: candidate),
              let host = comps.host, !host.isEmpty
        else {
            return nil
        }
        let port = UInt16(clamping: comps.port ?? Int(defaultPort))
        return (host, port == 0 ? defaultPort : port)
    }
}

private final class OnceContinuationBox<T>: @unchecked Sendable {
    private let lock = NSLock()
    private var continuation: CheckedContinuation<T, Never>?

    init(_ continuation: CheckedContinuation<T, Never>) {
        self.continuation = continuation
    }

    @discardableResult
    func resume(returning value: T) -> Bool {
        lock.lock()
        let cont = continuation
        continuation = nil
        lock.unlock()
        guard let cont else { return false }
        cont.resume(returning: value)
        return true
    }
}

private final class TunnelTlsDelegate: NSObject, URLSessionDelegate, @unchecked Sendable {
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
