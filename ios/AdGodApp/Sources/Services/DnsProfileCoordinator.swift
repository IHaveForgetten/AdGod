import AdGodCore
import Foundation
import NetworkExtension

/// Manages iOS native System Encrypted DNS (`NEDNSSettingsManager`) supporting DoH and DoT without occupying the VPN slot.
final class DnsProfileCoordinator: @unchecked Sendable {
    func isProfileEnabled() async -> Bool {
        let manager = NEDNSSettingsManager.shared()
        let loaded: Bool = await withCheckedContinuation { continuation in
            manager.loadFromPreferences { error in
                continuation.resume(returning: error == nil)
            }
        }
        guard loaded else { return false }
        return manager.isEnabled
    }

    func applySystemDnsProfile(settings: AppSettings) async throws {
        let manager = NEDNSSettingsManager.shared()
        try await loadPreferences(manager)

        guard settings.general.protectionEnabled,
              settings.dns.enabled,
              settings.dns.systemDnsProfileEnabled,
              let upstream = settings.dns.activeUpstream
        else {
            try await removeSystemDnsProfile()
            return
        }

        let proto = upstream.proto.lowercased()
        let servers: [String] = {
            if let ip = upstream.bootstrapIp?.trimmingCharacters(in: .whitespacesAndNewlines), !ip.isEmpty {
                return [ip]
            }
            return []
        }()

        switch proto {
        case "doh":
            guard let url = URL(string: upstream.endpoint) else {
                throw NSError(
                    domain: "AdGodDnsProfile",
                    code: 1,
                    userInfo: [NSLocalizedDescriptionKey: "Invalid DoH endpoint URL: \(upstream.endpoint)"]
                )
            }
            let dohSettings = NEDNSOverHTTPSSettings(servers: servers)
            dohSettings.serverURL = url
            manager.dnsSettings = dohSettings
        case "dot":
            let candidate = upstream.endpoint.contains("://") ? upstream.endpoint : "tls://\(upstream.endpoint)"
            guard let host = URLComponents(string: candidate)?.host, !host.isEmpty else {
                throw NSError(
                    domain: "AdGodDnsProfile",
                    code: 2,
                    userInfo: [NSLocalizedDescriptionKey: "Invalid DoT endpoint: \(upstream.endpoint)"]
                )
            }
            let dotSettings = NEDNSOverTLSSettings(servers: servers)
            dotSettings.serverName = host
            manager.dnsSettings = dotSettings
        default:
            throw NSError(
                domain: "AdGodDnsProfile",
                code: 3,
                userInfo: [NSLocalizedDescriptionKey: "iOS System DNS profile requires DoH or DoT upstream (selected: \(proto.uppercased())). Use Local VPN Tunnel for UDP."]
            )
        }

        manager.onDemandRules = [NEOnDemandRuleConnect()]
        try await savePreferences(manager)
    }

    func removeSystemDnsProfile() async throws {
        let manager = NEDNSSettingsManager.shared()
        try await loadPreferences(manager)
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            manager.removeFromPreferences { error in
                if let error {
                    continuation.resume(throwing: error)
                } else {
                    continuation.resume(returning: ())
                }
            }
        }
    }

    private func loadPreferences(_ manager: NEDNSSettingsManager) async throws {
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

    private func savePreferences(_ manager: NEDNSSettingsManager) async throws {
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
}
