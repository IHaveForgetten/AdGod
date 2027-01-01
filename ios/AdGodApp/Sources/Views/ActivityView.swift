import AdGodCore
import SwiftUI

private enum LogFilterCategory: CaseIterable {
    case all
    case blocked
    case allowed
    case threats
}

struct ActivityView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    @State private var searchText = ""
    @State private var selectedFilter: LogFilterCategory = .all

    private var filteredLogs: [FilteringLogEntry] {
        appState.recentLogs.filter { entry in
            switch selectedFilter {
            case .all: break
            case .blocked:
                if !entry.action.isBlocked { return false }
            case .allowed:
                if entry.action.isBlocked { return false }
            case .threats:
                if entry.action != .blockedThreat { return false }
            }
            let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if q.isEmpty { return true }
            return entry.domain.lowercased().contains(q)
                || entry.company.lowercased().contains(q)
                || entry.category.lowercased().contains(q)
        }
    }

    var body: some View {
        let s = appState.strings

        NavigationStack {
            VStack(spacing: 10) {
                // Search & Filter Pills
                VStack(spacing: 10) {
                    HStack(spacing: 8) {
                        Image(systemName: "magnifyingglass")
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                        TextField(s.searchDomain, text: $searchText)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled(true)
                            .font(.subheadline)
                        if !searchText.isEmpty {
                            Button {
                                searchText = ""
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(AdGodColors.surface(scheme))
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))

                    HStack(spacing: 8) {
                        filterPill(.all, title: s.filterAll)
                        filterPill(.blocked, title: s.filterBlocked)
                        filterPill(.allowed, title: s.filterAllowed)
                        filterPill(.threats, title: s.filterThreats)
                        Spacer()
                    }
                }
                .padding(.horizontal, 16)
                .padding(.top, 6)

                HairlineDivider()

                if filteredLogs.isEmpty {
                    VStack(spacing: 12) {
                        Spacer()
                        Image(systemName: "list.bullet.rectangle")
                            .font(.system(size: 38))
                            .foregroundColor(AdGodColors.textSecondary(scheme).opacity(0.6))
                        Text(s.noLogsYet)
                            .font(.subheadline)
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 32)
                        Spacer()
                    }
                } else {
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(filteredLogs) { entry in
                                logRow(entry: entry, strings: s)
                                HairlineDivider()
                                    .padding(.leading, 16)
                            }
                        }
                    }
                    .refreshable {
                        appState.refreshStats()
                    }
                }
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle(s.activityTitle)
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    Button {
                        appState.refreshStats()
                    } label: {
                        Image(systemName: "arrow.clockwise")
                    }
                }
            }
        }
    }

    private func filterPill(_ category: LogFilterCategory, title: String) -> some View {
        let active = selectedFilter == category
        return Button {
            selectedFilter = category
        } label: {
            Text(title)
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(active ? AdGodColors.primary : AdGodColors.surface(scheme))
                .foregroundColor(active ? .white : AdGodColors.textSecondary(scheme))
                .clipShape(Capsule())
        }
        .buttonStyle(.plain)
    }

    private func logRow(entry: FilteringLogEntry, strings s: AppStrings) -> some View {
        let badgeColor = colorForAction(entry.action)
        return VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: 10) {
                Circle()
                    .fill(badgeColor)
                    .frame(width: 9, height: 9)
                    .padding(.top, 5)

                VStack(alignment: .leading, spacing: 3) {
                    Text(entry.domain.isEmpty ? "(unknown)" : entry.domain)
                        .font(.subheadline.weight(.medium))
                        .foregroundColor(AdGodColors.textPrimary(scheme))
                        .lineLimit(1)

                    HStack(spacing: 6) {
                        Text(entry.queryType)
                            .font(.caption2.bold())
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1)
                            .background(AdGodColors.surface(scheme))
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                            .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))

                        Text(entry.company)
                            .font(.caption)
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                            .lineLimit(1)

                        Text("· \(entry.latencyMs)ms")
                            .font(.caption2)
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                    }

                    if let rule = entry.matchedRule, !rule.isEmpty {
                        Text(rule)
                            .font(.caption2.monospaced())
                            .foregroundColor(badgeColor)
                            .lineLimit(1)
                    }
                }

                Spacer()

                if !entry.domain.isEmpty {
                    Button {
                        if entry.action.isBlocked {
                            appState.quickAllowDomain(entry.domain)
                        } else {
                            appState.quickBlockDomain(entry.domain)
                        }
                    } label: {
                        Text(entry.action.isBlocked ? s.actionAllow : s.actionBlock)
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(entry.action.isBlocked ? AdGodColors.primary.opacity(0.14) : AdGodColors.blockedAd.opacity(0.14))
                            .foregroundColor(entry.action.isBlocked ? AdGodColors.primary : AdGodColors.blockedAd)
                            .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }

    private func colorForAction(_ action: FilteringAction) -> Color {
        switch action {
        case .allowed: return AdGodColors.primary
        case .blockedAd: return AdGodColors.blockedAd
        case .blockedTracker: return AdGodColors.blockedTracker
        case .blockedThreat: return AdGodColors.blockedThreat
        case .blockedDns: return AdGodColors.primaryDeep
        }
    }
}
