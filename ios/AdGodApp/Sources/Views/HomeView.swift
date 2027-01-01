import AdGodCore
import NetworkExtension
import SwiftUI

struct HomeView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let s = appState.strings
        let isOn = appState.settings.general.protectionEnabled

        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    // Brand Header
                    HStack(spacing: 12) {
                        Image("AdGodLogo")
                            .resizable()
                            .scaledToFit()
                            .frame(width: 36, height: 36)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(s.brandName)
                                .font(.title2.bold())
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                            Text(s.productName + " " + AdGodConstants.appVersion)
                                .font(.caption)
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                        }
                        Spacer()
                        statusBadge(isOn: isOn, strings: s)
                    }
                    .padding(.top, 8)

                    // Hero Protection Switch with Subtle Emerald Radial Glow (PROTOCOL §2)
                    ZStack {
                        if isOn {
                            RadialGradient(
                                colors: [
                                    AdGodColors.primary.opacity(scheme == .dark ? 0.28 : 0.20),
                                    Color.clear,
                                ],
                                center: .center,
                                startRadius: 16,
                                endRadius: 155
                            )
                            .frame(height: 220)
                            .allowsHitTesting(false)
                        }

                        VStack(spacing: 18) {
                            // Quick Module Icon Row above Master Pill Switch
                            HStack(spacing: 14) {
                                quickModuleIcon(
                                    title: s.moduleSafari,
                                    systemName: "safari",
                                    active: isOn && appState.settings.safari.enabled && appState.safariExtensionEnabled
                                ) {
                                    appState.selectedTab = .protection
                                }
                                quickModuleIcon(
                                    title: s.moduleDnsTunnel,
                                    systemName: "lock.shield",
                                    active: isOn && appState.tunnelStatus == .connected
                                ) {
                                    Task {
                                        await appState.applyTunnelToggle(!appState.settings.dns.tunnelEnabled)
                                    }
                                }
                                quickModuleIcon(
                                    title: s.moduleSystemDns,
                                    systemName: "network.badge.shield.half.filled",
                                    active: isOn && (appState.settings.dns.systemDnsProfileEnabled || appState.systemDnsProfileActive)
                                ) {
                                    appState.selectedTab = .protection
                                }
                                quickModuleIcon(
                                    title: s.moduleSecurity,
                                    systemName: "checkmark.shield",
                                    active: isOn && appState.settings.general.browsingSecurityEnabled
                                ) {
                                    appState.settings.general.browsingSecurityEnabled.toggle()
                                    appState.saveSettings(triggerDebouncedSync: false)
                                }
                            }

                            // Iconic Large Horizontal Pill Master Toggle
                            Button {
                                withAnimation(.spring(response: 0.32, dampingFraction: 0.78)) {
                                    appState.toggleMasterProtection()
                                }
                            } label: {
                                ZStack(alignment: isOn ? .trailing : .leading) {
                                    Capsule()
                                        .fill(isOn ? AdGodColors.primary : AdGodColors.surface(scheme))
                                        .frame(width: 164, height: 84)
                                        .overlay(
                                            Capsule()
                                                .stroke(
                                                    isOn ? AdGodColors.primaryDeep.opacity(0.25) : AdGodColors.divider(scheme),
                                                    lineWidth: 1.5
                                                )
                                        )

                                    Circle()
                                        .fill(Color.white)
                                        .frame(width: 68, height: 68)
                                        .shadow(color: Color.black.opacity(0.14), radius: 6, y: 3)
                                        .overlay(
                                            Image(systemName: isOn ? "checkmark" : "power")
                                                .font(.system(size: 28, weight: .bold))
                                                .foregroundColor(isOn ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
                                        )
                                        .padding(8)
                                }
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(isOn ? s.protectionActive : s.protectionPaused)

                            VStack(spacing: 4) {
                                Text(isOn ? s.protectionActive : s.protectionPaused)
                                    .font(.title3.bold())
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Text(s.tapToPause)
                                    .font(.caption)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                    }
                    .padding(.vertical, 6)

                    // Today 24h Statistics Summary Card
                    FlatCard {
                        VStack(alignment: .leading, spacing: 14) {
                            HStack {
                                Text(s.todayOverview)
                                    .font(.headline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Spacer()
                                Button {
                                    appState.selectedTab = .statistics
                                } label: {
                                    HStack(spacing: 4) {
                                        Text(s.tabStatistics)
                                            .font(.caption.weight(.semibold))
                                        Image(systemName: "chevron.right")
                                            .font(.caption2)
                                    }
                                    .foregroundColor(AdGodColors.primary)
                                }
                                .buttonStyle(.plain)
                            }

                            let ov = appState.stats24h.overview
                            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
                                statTile(
                                    title: s.totalBlocked,
                                    value: "\(ov.totalBlocked)",
                                    color: AdGodColors.blockedAd
                                )
                                statTile(
                                    title: s.totalRequests,
                                    value: "\(ov.totalRequests)",
                                    color: AdGodColors.textPrimary(scheme)
                                )
                                statTile(
                                    title: s.blockRate,
                                    value: String(format: "%.1f%%", ov.blockRatePercent),
                                    color: AdGodColors.primary
                                )
                                statTile(
                                    title: s.dataSaved,
                                    value: s.formatBytes(ov.bytesSaved),
                                    color: AdGodColors.blockedTracker
                                )
                            }
                        }
                    }

                    // Active Engine Status Summary Card
                    FlatCard {
                        VStack(spacing: 12) {
                            statusRow(
                                icon: "safari",
                                title: s.safariRulesCompiled,
                                value: "\(appState.settings.safari.compiledRuleCount)"
                            )
                            HairlineDivider()
                            statusRow(
                                icon: "server.rack",
                                title: s.activeUpstream,
                                value: appState.settings.dns.activeUpstream?.name ?? "-"
                            )
                            if appState.settings.adGodHome.enabled {
                                HairlineDivider()
                                statusRow(
                                    icon: "house.fill",
                                    title: s.connectedToHome,
                                    value: appState.settings.adGodHome.name
                                )
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 20)
            }
            .background(AdGodColors.canvas(scheme))
            .toolbar(.hidden, for: .navigationBar)
            .refreshable {
                await appState.refreshRuntimeStatus()
            }
        }
    }

    private func statusBadge(isOn: Bool, strings: AppStrings) -> some View {
        HStack(spacing: 6) {
            Circle()
                .fill(isOn ? AdGodColors.primary : Color.gray)
                .frame(width: 8, height: 8)
            Text(isOn ? "ON" : "OFF")
                .font(.caption.bold())
                .foregroundColor(isOn ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(AdGodColors.surface(scheme))
        .clipShape(Capsule())
    }

    private func quickModuleIcon(
        title: String,
        systemName: String,
        active: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            VStack(spacing: 6) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(active ? AdGodColors.primary.opacity(0.14) : AdGodColors.surface(scheme))
                        .frame(width: 52, height: 52)
                        .overlay(
                            RoundedRectangle(cornerRadius: 14, style: .continuous)
                                .stroke(active ? AdGodColors.primary.opacity(0.45) : AdGodColors.divider(scheme), lineWidth: 1)
                        )
                    Image(systemName: systemName)
                        .font(.system(size: 20, weight: .medium))
                        .foregroundColor(active ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
                }
                Text(title)
                    .font(.caption2)
                    .foregroundColor(active ? AdGodColors.textPrimary(scheme) : AdGodColors.textSecondary(scheme))
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(.plain)
    }

    private func statTile(title: String, value: String, color: Color) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.caption)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Text(value)
                .font(.title3.bold())
                .foregroundColor(color)
                .lineLimit(1)
                .minimumScaleFactor(0.75)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .background(AdGodColors.surface(scheme))
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func statusRow(icon: String, title: String, value: String) -> some View {
        HStack(spacing: 10) {
            Image(systemName: icon)
                .font(.system(size: 16))
                .foregroundColor(AdGodColors.primary)
                .frame(width: 24)
            Text(title)
                .font(.subheadline)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Spacer()
            Text(value)
                .font(.subheadline.weight(.medium))
                .foregroundColor(AdGodColors.textPrimary(scheme))
                .lineLimit(1)
        }
    }
}
