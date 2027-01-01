import AdGodCore
import SwiftUI

struct StatisticsView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme
    @State private var showClearConfirm = false

    var body: some View {
        let s = appState.strings
        let bundle = appState.statsBundle
        let ov = bundle.overview

        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    // Range Selector (24h / 7d / 30d / all)
                    Picker("Range", selection: Binding(
                        get: { appState.statsRange },
                        set: { appState.setStatsRange($0) }
                    )) {
                        Text("24h").tag(StatsRange.h24)
                        Text("7d").tag(StatsRange.d7)
                        Text("30d").tag(StatsRange.d30)
                        Text(s.isZh ? "全部" : "All").tag(StatsRange.all)
                    }
                    .pickerStyle(.segmented)

                    // Overview Summary Card
                    FlatCard {
                        VStack(spacing: 12) {
                            HStack {
                                summaryItem(title: s.totalRequests, value: "\(ov.totalRequests)", color: AdGodColors.textPrimary(scheme))
                                Spacer()
                                summaryItem(title: s.totalBlocked, value: "\(ov.totalBlocked)", color: AdGodColors.blockedAd)
                                Spacer()
                                summaryItem(title: s.blockRate, value: String(format: "%.1f%%", ov.blockRatePercent), color: AdGodColors.primary)
                                Spacer()
                                summaryItem(title: s.dataSaved, value: s.formatBytes(ov.bytesSaved), color: AdGodColors.blockedTracker)
                            }

                            HairlineDivider()

                            // 4 Semantic Breakdown Cards (PROTOCOL §2)
                            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 10) {
                                categoryTile(title: s.adsBlocked, count: ov.adsBlocked, color: AdGodColors.blockedAd)
                                categoryTile(title: s.trackersBlocked, count: ov.trackersBlocked, color: AdGodColors.blockedTracker)
                                categoryTile(title: s.dnsBlocked, count: ov.dnsBlocked, color: AdGodColors.blockedDns)
                                categoryTile(title: s.threatsBlocked, count: ov.threatsBlocked, color: AdGodColors.blockedThreat)
                            }
                        }
                    }

                    // Continuous Zero-Filled Timeline Chart (PROTOCOL §5)
                    FlatCard {
                        VStack(alignment: .leading, spacing: 10) {
                            Text(s.timelineTitle)
                                .font(.headline)
                                .foregroundColor(AdGodColors.textPrimary(scheme))

                            TimelineChartView(buckets: bundle.timeline)
                                .frame(height: 150)

                            if let first = bundle.timeline.first, let last = bundle.timeline.last {
                                HStack {
                                    Text(first.label)
                                        .font(.caption2)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                    Spacer()
                                    Text(last.label)
                                        .font(.caption2)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                }
                            }
                        }
                    }

                    // Top Blocked Domains
                    if !bundle.topBlockedDomains.isEmpty {
                        FlatCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(s.topBlockedDomains)
                                    .font(.headline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))

                                ForEach(Array(bundle.topBlockedDomains.prefix(8))) { item in
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(item.domain)
                                                .font(.subheadline)
                                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                                .lineLimit(1)
                                            Text("\(item.company) · \(item.category)")
                                                .font(.caption2)
                                                .foregroundColor(AdGodColors.textSecondary(scheme))
                                        }
                                        Spacer()
                                        Text("\(item.blockedRequests)")
                                            .font(.subheadline.bold())
                                            .foregroundColor(AdGodColors.blockedAd)
                                    }
                                    HairlineDivider()
                                }
                            }
                        }
                    }

                    // Top Companies
                    if !bundle.topCompanies.isEmpty {
                        FlatCard {
                            VStack(alignment: .leading, spacing: 10) {
                                Text(s.topCompanies)
                                    .font(.headline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))

                                ForEach(Array(bundle.topCompanies.prefix(6))) { item in
                                    HStack {
                                        Text(item.company)
                                            .font(.subheadline)
                                            .foregroundColor(AdGodColors.textPrimary(scheme))
                                        Spacer()
                                        Text("\(item.blockedRequests)")
                                            .font(.subheadline.bold())
                                            .foregroundColor(AdGodColors.blockedTracker)
                                    }
                                    HairlineDivider()
                                }
                            }
                        }
                    }

                    // Clear Statistics
                    Button(role: .destructive) {
                        showClearConfirm = true
                    } label: {
                        Text(s.clearStats)
                            .font(.subheadline.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 12)
                            .background(AdGodColors.blockedAd.opacity(0.12))
                            .foregroundColor(AdGodColors.blockedAd)
                            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle(s.statsTitle)
            .navigationBarTitleDisplayMode(.large)
            .refreshable {
                appState.refreshStats()
            }
            .alert(s.clearStats, isPresented: $showClearConfirm) {
                Button(s.cancel, role: .cancel) {}
                Button(s.deleteAction, role: .destructive) {
                    appState.clearStatistics()
                }
            } message: {
                Text(s.clearStatsConfirm)
            }
        }
    }

    private func summaryItem(title: String, value: String, color: Color) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(.caption2)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Text(value)
                .font(.subheadline.bold())
                .foregroundColor(color)
                .lineLimit(1)
                .minimumScaleFactor(0.75)
        }
    }

    private func categoryTile(title: String, count: Int64, color: Color) -> some View {
        HStack {
            Circle()
                .fill(color)
                .frame(width: 8, height: 8)
            Text(title)
                .font(.caption)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            Spacer()
            Text("\(count)")
                .font(.subheadline.bold())
                .foregroundColor(AdGodColors.textPrimary(scheme))
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(AdGodColors.surface(scheme))
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

private struct TimelineChartView: View {
    @Environment(\.colorScheme) private var scheme
    let buckets: [StatsTimelineBucket]

    var body: some View {
        GeometryReader { geo in
            if buckets.isEmpty {
                VStack {
                    Spacer()
                    Text("-")
                        .font(.caption)
                        .foregroundColor(AdGodColors.textSecondary(scheme))
                    Spacer()
                }
                .frame(maxWidth: .infinity)
            } else {
                let maxVal = max(Int64(1), buckets.map(\.totalRequests).max() ?? 1)
                let usableHeight = max(1, geo.size.height - 8)
                HStack(alignment: .bottom, spacing: buckets.count > 20 ? 2 : 5) {
                    ForEach(buckets) { bucket in
                        let totalH = max(3, CGFloat(bucket.totalRequests) / CGFloat(maxVal) * usableHeight)
                        let blockedH = bucket.totalRequests > 0
                            ? CGFloat(bucket.totalBlocked) / CGFloat(maxVal) * usableHeight
                            : 0

                        ZStack(alignment: .bottom) {
                            RoundedRectangle(cornerRadius: 3, style: .continuous)
                                .fill(AdGodColors.primary.opacity(0.24))
                                .frame(height: bucket.totalRequests > 0 ? totalH : 3)

                            if blockedH > 0 {
                                RoundedRectangle(cornerRadius: 3, style: .continuous)
                                    .fill(AdGodColors.primary)
                                    .frame(height: max(3, blockedH))
                            }
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                    }
                }
            }
        }
    }
}
