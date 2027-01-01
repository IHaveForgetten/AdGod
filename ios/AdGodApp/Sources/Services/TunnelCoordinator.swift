import AdGodCore
import Foundation
import NetworkExtension

/// Manages the local VPN PacketTunnel (`com.adgod.ios.PacketTunnel`) for on-device DNS filtering & live query logging.
final class TunnelCoordinator: @unchecked Sendable {
    func currentStatus() async -> NEVPNStatus {
        guard let manager = try? await loadOrCreateManager(createIfMissing: false) else {
            return .disconnected
        }
        return manager.connection.status
    }

    func setTunnelEnabled(_ enabled: Bool) async throws -> NEVPNStatus {
        if enabled {
            guard let manager = try await loadOrCreateManager(createIfMissing: true) else {
                return .disconnected
            }
            let proto = NETunnelProviderProtocol()
            proto.providerBundleIdentifier = AdGodConstants.packetTunnelBundleId
            proto.serverAddress = "AdGod Local DNS"
            manager.protocolConfiguration = proto
            manager.localizedDescription = "AdGod DNS Protection"
            manager.isEnabled = true

            try await saveManager(manager)
            try await reloadManager(manager)
            try manager.connection.startVPNTunnel()
            return manager.connection.status
        } else {
            guard let manager = try await loadOrCreateManager(createIfMissing: false) else {
                return .disconnected
            }
            manager.connection.stopVPNTunnel()
            return manager.connection.status
        }
    }

    func notifyTunnelReload() async {
        guard let manager = try? await loadOrCreateManager(createIfMissing: false),
              manager.connection.status == .connected,
              let session = manager.connection as? NETunnelProviderSession
        else {
            return
        }
        try? session.sendProviderMessage(Data("reload".utf8)) { _ in }
    }

    private func loadOrCreateManager(createIfMissing: Bool) async throws -> NETunnelProviderManager? {
        let managers: [NETunnelProviderManager] = try await withCheckedThrowingContinuation { continuation in
            NETunnelProviderManager.loadAllFromPreferences { list, error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: list ?? [])
                }
            }
        }
        if let existing = managers.first(where: {
            ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier == AdGodConstants.packetTunnelBundleId
        }) ?? managers.first {
            return existing
        }
        return createIfMissing ? NETunnelProviderManager() : nil
    }

    private func saveManager(_ manager: NETunnelProviderManager) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            manager.saveToPreferences { error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
            }
        }
    }

    private func reloadManager(_ manager: NETunnelProviderManager) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            manager.loadFromPreferences { error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
            }
        }
    }
}
