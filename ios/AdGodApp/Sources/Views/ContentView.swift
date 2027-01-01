import AdGodCore
import SwiftUI

struct ContentView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack(alignment: .top) {
            VStack(spacing: 0) {
                Group {
                    switch appState.selectedTab {
                    case .home:
                        HomeView()
                    case .protection:
                        ProtectionView()
                    case .activity:
                        ActivityView()
                    case .statistics:
                        StatisticsView()
                    case .settings:
                        SettingsView()
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                HairlineDivider()
                bottomTabBar
            }
            .background(AdGodColors.canvas(scheme).ignoresSafeArea())

            if let message = appState.toastMessage {
                toastBanner(message: message, isError: appState.toastIsError)
                    .transition(.move(edge: .top).combined(with: .opacity))
                    .padding(.top, 10)
                    .padding(.horizontal, 16)
                    .zIndex(50)
            }
        }
        .animation(.easeInOut(duration: 0.2), value: appState.toastMessage)
        .sheet(item: $appState.pendingHomeImport) { wrapper in
            HomeImportSheet(profile: wrapper.profile)
                .environmentObject(appState)
        }
        .sheet(item: $appState.pendingConfigImport) { wrapper in
            SchemaV1ImportSheet(config: wrapper.config)
                .environmentObject(appState)
        }
    }

    private struct TabBarItem: Identifiable {
        let tab: MainTab
        let title: String
        let icon: String
        var id: MainTab { tab }
    }

    private var bottomTabBar: some View {
        let s = appState.strings
        let items: [TabBarItem] = [
            TabBarItem(tab: .home, title: s.tabHome, icon: "shield"),
            TabBarItem(tab: .protection, title: s.tabProtection, icon: "slider.horizontal.3"),
            TabBarItem(tab: .activity, title: s.tabActivity, icon: "list.bullet.rectangle"),
            TabBarItem(tab: .statistics, title: s.tabStatistics, icon: "chart.bar"),
            TabBarItem(tab: .settings, title: s.tabSettings, icon: "gearshape"),
        ]

        return HStack(spacing: 0) {
            ForEach(items) { item in
                let isSelected = appState.selectedTab == item.tab
                Button {
                    appState.selectedTab = item.tab
                    if item.tab == .activity || item.tab == .statistics || item.tab == .home {
                        appState.refreshStats()
                    }
                } label: {
                    VStack(spacing: 4) {
                        Image(systemName: item.icon)
                            .font(.system(size: 20, weight: isSelected ? .semibold : .regular))
                            .foregroundColor(isSelected ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
                        Text(item.title)
                            .font(.caption2.weight(isSelected ? .semibold : .regular))
                            .foregroundColor(isSelected ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
                            .lineLimit(1)
                        Capsule()
                            .fill(isSelected ? AdGodColors.primary : Color.clear)
                            .frame(width: 24, height: 3)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.top, 8)
                    .padding(.bottom, 6)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .background(AdGodColors.canvas(scheme))
    }

    private func toastBanner(message: String, isError: Bool) -> some View {
        HStack(spacing: 10) {
            Image(systemName: isError ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                .foregroundColor(.white)
            Text(message)
                .font(.subheadline.weight(.medium))
                .foregroundColor(.white)
                .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .background(isError ? AdGodColors.blockedAd : AdGodColors.primaryDeep)
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        .shadow(color: Color.black.opacity(0.16), radius: 8, y: 4)
    }
}

private struct SchemaV1ImportSheet: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme

    let config: CrossPlatformConfigV1

    var body: some View {
        let s = appState.strings
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    FlatCard {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(s.isZh ? "确认导入跨端配置文件" : "Confirm Configuration Import")
                                .font(.headline)
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                            Text(s.restoreConfirmMsg)
                                .font(.subheadline)
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                        }
                    }

                    FlatCard {
                        VStack(alignment: .leading, spacing: 8) {
                            Group {
                                infoRow(title: "Schema", value: "v\(config.schemaVersion)")
                                HairlineDivider()
                                infoRow(title: s.isZh ? "来源端" : "Source", value: config.sourceApp)
                                HairlineDivider()
                                infoRow(title: s.scopeSubscriptions, value: "\(config.subscriptions.count)")
                                HairlineDivider()
                                infoRow(title: s.scopeUserRules, value: "\(config.userRules.count)")
                            }
                            HairlineDivider()
                            Group {
                                infoRow(title: s.scopeAllowlist, value: "\(config.allowlist.count)")
                                HairlineDivider()
                                infoRow(title: s.scopeDnsFilters, value: "\(config.dns.dnsFilters.count)")
                                HairlineDivider()
                                infoRow(title: s.scopeDnsUserRules, value: "\(config.dns.dnsUserRules.count)")
                            }
                        }
                    }
                }
                .padding(16)
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle(s.configPortability)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(s.cancel) {
                        appState.pendingConfigImport = nil
                        dismiss()
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(s.confirmAndApply) {
                        Task {
                            await appState.confirmSchemaV1Import(config: config)
                            dismiss()
                        }
                    }
                    .fontWeight(.semibold)
                }
            }
        }
    }

    private func infoRow(title: String, value: String) -> some View {
        HStack {
            Text(title)
                .font(.subheadline)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Spacer()
            Text(value)
                .font(.subheadline.weight(.medium))
                .foregroundColor(AdGodColors.textPrimary(scheme))
        }
    }
}
