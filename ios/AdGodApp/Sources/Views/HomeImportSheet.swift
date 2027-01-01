import AdGodCore
import SwiftUI

/// Global confirmation sheet for `adgod://home?...` deep links and `.adgod-home.json` files.
/// Strictly enforces PROTOCOL §6.3: NEVER silently apply endpoints; always preview DoQ downgrade,
/// effective DNS endpoint, clientId, masked API token, and self-signed TLS state before confirmation.
struct HomeImportSheet: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme

    let profile: AdGodHomeImportProfile
    @State private var syncRulesFromHome: Bool
    @State private var isApplying = false

    init(profile: AdGodHomeImportProfile) {
        self.profile = profile
        self._syncRulesFromHome = State(initialValue: profile.syncConfig)
    }

    var body: some View {
        let s = appState.strings
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    FlatCard {
                        HStack(alignment: .top, spacing: 12) {
                            Image(systemName: "house.and.flag.fill")
                                .font(.title2)
                                .foregroundColor(AdGodColors.primary)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(s.homeImportTitle)
                                    .font(.headline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Text(s.homeImportSubtitle)
                                    .font(.caption)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                    }

                    // DoQ auto-downgrade warning banner (PROTOCOL §6.3)
                    if profile.protocolDowngraded {
                        HStack(alignment: .top, spacing: 10) {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .foregroundColor(AdGodColors.blockedTracker)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(s.isZh ? "协议已自动降级（DoQ → \(profile.effectiveProtocol.uppercased())）" : "Protocol Downgraded (DoQ → \(profile.effectiveProtocol.uppercased()))")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Text(profile.downgradeMessage ?? "")
                                    .font(.caption)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(AdGodColors.blockedTracker.opacity(0.14))
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }

                    // Self-signed LAN TLS warning banner
                    if profile.allowInsecureTls {
                        HStack(alignment: .top, spacing: 10) {
                            Image(systemName: "lock.trianglebadge.exclamationmark")
                                .foregroundColor(AdGodColors.blockedAd)
                            Text(
                                s.isZh
                                    ? "此配置启用了局域网自签 TLS 证书信任，请确认来源为您可信的家庭路由器或 NAS。"
                                    : "This profile allows self-signed LAN TLS certificates. Only proceed if you trust this home server."
                            )
                            .font(.caption)
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(AdGodColors.blockedAd.opacity(0.12))
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }

                    // Endpoint Details Preview
                    FlatCard {
                        VStack(alignment: .leading, spacing: 10) {
                            Group {
                                detailRow(label: s.isZh ? "服务器名称" : "Server Name", value: profile.name)
                                HairlineDivider()
                                detailRow(label: s.isZh ? "主机" : "Host", value: profile.host.isEmpty ? "-" : profile.host)
                                HairlineDivider()
                                detailRow(label: s.isZh ? "生效协议" : "Protocol", value: profile.effectiveProtocol.uppercased())
                            }
                            HairlineDivider()
                            Group {
                                detailRow(label: s.isZh ? "生效 DNS 端点" : "DNS Endpoint", value: profile.effectiveEndpoint.isEmpty ? "-" : profile.effectiveEndpoint)
                                HairlineDivider()
                                detailRow(label: "Client ID", value: profile.clientId)
                                if let api = profile.apiUrl, !api.isEmpty {
                                    HairlineDivider()
                                    detailRow(label: "API URL", value: api)
                                }
                                if let masked = profile.maskedApiToken {
                                    HairlineDivider()
                                    detailRow(label: "API Token", value: masked)
                                }
                            }
                        }
                    }

                    // Optional rule sync from AdGod Home
                    if let api = profile.apiUrl, !api.isEmpty {
                        FlatCard {
                            Toggle(isOn: $syncRulesFromHome) {
                                Text(s.homeImportSyncRulesToggle)
                                    .font(.subheadline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                            }
                            .tint(AdGodColors.primary)
                        }
                    }
                }
                .padding(16)
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle("AdGod Home")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(s.cancel) {
                        appState.pendingHomeImport = nil
                        dismiss()
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button {
                        isApplying = true
                        Task {
                            await appState.confirmHomeImport(profile: profile, syncRules: syncRulesFromHome)
                            isApplying = false
                            dismiss()
                        }
                    } label: {
                        if isApplying {
                            ProgressView()
                        } else {
                            Text(s.confirmAndApply)
                                .fontWeight(.semibold)
                        }
                    }
                    .disabled(isApplying)
                }
            }
        }
    }

    private func detailRow(label: String, value: String) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(label)
                .font(.caption)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Text(value)
                .font(.subheadline.weight(.medium))
                .foregroundColor(AdGodColors.textPrimary(scheme))
                .textSelection(.enabled)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
