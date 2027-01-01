import Foundation

public enum StatsRange: String, Codable, CaseIterable, Sendable, Equatable {
    case h24 = "24h"
    case d7 = "7d"
    case d30 = "30d"
    case all = "all"
}

public enum FilteringAction: String, Codable, Equatable, Sendable {
    case allowed
    case blockedAd
    case blockedTracker
    case blockedThreat
    case blockedDns

    public var isBlocked: Bool {
        self != .allowed
    }
}

public struct StatsOverview: Codable, Equatable, Sendable {
    public var totalRequests: Int64
    public var adsBlocked: Int64
    public var trackersBlocked: Int64
    public var threatsBlocked: Int64
    public var dnsBlocked: Int64
    public var bytesSaved: Int64

    public init(
        totalRequests: Int64 = 0,
        adsBlocked: Int64 = 0,
        trackersBlocked: Int64 = 0,
        threatsBlocked: Int64 = 0,
        dnsBlocked: Int64 = 0,
        bytesSaved: Int64 = 0
    ) {
        self.totalRequests = totalRequests
        self.adsBlocked = adsBlocked
        self.trackersBlocked = trackersBlocked
        self.threatsBlocked = threatsBlocked
        self.dnsBlocked = dnsBlocked
        self.bytesSaved = bytesSaved
    }

    public var totalBlocked: Int64 {
        adsBlocked + trackersBlocked + threatsBlocked + dnsBlocked
    }

    /// Block rate percentage strictly clamped to [0, 100].
    public var blockRatePercent: Double {
        guard totalRequests > 0 else { return 0 }
        let raw = (Double(totalBlocked) / Double(totalRequests)) * 100.0
        return min(100.0, max(0.0, raw))
    }
}

public struct StatsTimelineBucket: Codable, Equatable, Identifiable, Sendable {
    public var bucketStartEpochSeconds: Int64
    public var label: String
    public var totalRequests: Int64
    public var adsBlocked: Int64
    public var trackersBlocked: Int64
    public var threatsBlocked: Int64
    public var dnsBlocked: Int64
    public var bytesSaved: Int64

    public var id: Int64 { bucketStartEpochSeconds }

    public var totalBlocked: Int64 {
        adsBlocked + trackersBlocked + threatsBlocked + dnsBlocked
    }

    public init(
        bucketStartEpochSeconds: Int64,
        label: String,
        totalRequests: Int64 = 0,
        adsBlocked: Int64 = 0,
        trackersBlocked: Int64 = 0,
        threatsBlocked: Int64 = 0,
        dnsBlocked: Int64 = 0,
        bytesSaved: Int64 = 0
    ) {
        self.bucketStartEpochSeconds = bucketStartEpochSeconds
        self.label = label
        self.totalRequests = totalRequests
        self.adsBlocked = adsBlocked
        self.trackersBlocked = trackersBlocked
        self.threatsBlocked = threatsBlocked
        self.dnsBlocked = dnsBlocked
        self.bytesSaved = bytesSaved
    }
}

public struct DomainStatItem: Codable, Equatable, Identifiable, Sendable {
    public var domain: String
    public var company: String
    public var category: String
    public var totalRequests: Int64
    public var blockedRequests: Int64

    public var id: String { domain }

    public init(
        domain: String,
        company: String,
        category: String,
        totalRequests: Int64,
        blockedRequests: Int64
    ) {
        self.domain = domain
        self.company = company
        self.category = category
        self.totalRequests = totalRequests
        self.blockedRequests = blockedRequests
    }
}

public struct CompanyStatItem: Codable, Equatable, Identifiable, Sendable {
    public var company: String
    public var category: String
    public var blockedRequests: Int64
    public var totalRequests: Int64

    public var id: String { company }

    public init(company: String, category: String, blockedRequests: Int64, totalRequests: Int64) {
        self.company = company
        self.category = category
        self.blockedRequests = blockedRequests
        self.totalRequests = totalRequests
    }
}

public struct FilteringLogEntry: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var timestampMs: Int64
    public var domain: String
    public var queryType: String
    public var action: FilteringAction
    public var matchedRule: String?
    public var company: String
    public var category: String
    public var latencyMs: Int
    public var bytesSaved: Int64

    public init(
        id: String = UUID().uuidString,
        timestampMs: Int64,
        domain: String,
        queryType: String = "A",
        action: FilteringAction,
        matchedRule: String? = nil,
        company: String? = nil,
        category: String? = nil,
        latencyMs: Int = 0,
        bytesSaved: Int64 = 0
    ) {
        let info = CompanyDb.lookup(domain: domain)
        self.id = id
        self.timestampMs = timestampMs
        self.domain = domain
        self.queryType = queryType
        self.action = action
        self.matchedRule = matchedRule
        self.company = company ?? info.name
        self.category = category ?? info.category
        self.latencyMs = latencyMs
        self.bytesSaved = bytesSaved
    }
}

public struct StatisticsBundle: Codable, Equatable, Sendable {
    public var range: StatsRange
    public var overview: StatsOverview
    public var timeline: [StatsTimelineBucket]
    public var topBlockedDomains: [DomainStatItem]
    public var topCompanies: [CompanyStatItem]

    public init(
        range: StatsRange,
        overview: StatsOverview,
        timeline: [StatsTimelineBucket],
        topBlockedDomains: [DomainStatItem] = [],
        topCompanies: [CompanyStatItem] = []
    ) {
        self.range = range
        self.overview = overview
        self.timeline = timeline
        self.topBlockedDomains = topBlockedDomains
        self.topCompanies = topCompanies
    }
}

/// Persistent container shared via App Group between PacketTunnel and AdGodApp.
public struct StatsStorageSnapshot: Codable, Equatable, Sendable {
    /// Keyed by UTC hour start epoch seconds (`epochSeconds - epochSeconds % 3600`).
    public var hourlyBuckets: [String: StatsTimelineBucket]
    /// Keyed by normalized lowercase domain (empty domains are never recorded).
    public var domainStats: [String: DomainStatItem]
    /// Recent filtering log ring buffer (newest first, capped at 500 entries).
    public var recentLogs: [FilteringLogEntry]

    public init(
        hourlyBuckets: [String: StatsTimelineBucket] = [:],
        domainStats: [String: DomainStatItem] = [:],
        recentLogs: [FilteringLogEntry] = []
    ) {
        self.hourlyBuckets = hourlyBuckets
        self.domainStats = domainStats
        self.recentLogs = recentLogs
    }

    public static let maxRecentLogs = 500
    public static let maxRetainedHours = 24 * 90 // 90 days

    public mutating func record(
        domain: String,
        queryType: String = "A",
        action: FilteringAction,
        matchedRule: String? = nil,
        latencyMs: Int = 0,
        bytesSaved: Int64? = nil,
        at date: Date = Date()
    ) {
        let cleanDomain = domain
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "."))
            .lowercased()

        let epochSeconds = Int64(date.timeIntervalSince1970)
        let hourStart = epochSeconds - ((epochSeconds % 3600 + 3600) % 3600)
        let bucketKey = String(hourStart)

        let estimatedSaved: Int64
        if let explicit = bytesSaved {
            estimatedSaved = max(0, explicit)
        } else {
            estimatedSaved = action.isBlocked ? 2048 : 0
        }

        var bucket = hourlyBuckets[bucketKey] ?? StatsTimelineBucket(
            bucketStartEpochSeconds: hourStart,
            label: ""
        )
        bucket.totalRequests += 1
        switch action {
        case .allowed:
            break
        case .blockedAd:
            bucket.adsBlocked += 1
        case .blockedTracker:
            bucket.trackersBlocked += 1
        case .blockedThreat:
            bucket.threatsBlocked += 1
        case .blockedDns:
            bucket.dnsBlocked += 1
        }
        bucket.bytesSaved += estimatedSaved
        hourlyBuckets[bucketKey] = bucket

        // Prune old buckets beyond retention window
        if hourlyBuckets.count > Self.maxRetainedHours {
            let cutoff = hourStart - Int64(Self.maxRetainedHours * 3600)
            hourlyBuckets = hourlyBuckets.filter { $0.value.bucketStartEpochSeconds >= cutoff }
        }

        let info = CompanyDb.lookup(domain: cleanDomain)

        // PROTOCOL §5 invariant: never write empty domain into domain statistics table
        if !cleanDomain.isEmpty {
            var item = domainStats[cleanDomain] ?? DomainStatItem(
                domain: cleanDomain,
                company: info.name,
                category: info.category,
                totalRequests: 0,
                blockedRequests: 0
            )
            item.totalRequests += 1
            if action.isBlocked {
                item.blockedRequests += 1
            }
            domainStats[cleanDomain] = item
        }

        let entry = FilteringLogEntry(
            timestampMs: Int64(date.timeIntervalSince1970 * 1000.0),
            domain: cleanDomain,
            queryType: queryType,
            action: action,
            matchedRule: matchedRule,
            company: info.name,
            category: info.category,
            latencyMs: latencyMs,
            bytesSaved: estimatedSaved
        )
        recentLogs.insert(entry, at: 0)
        if recentLogs.count > Self.maxRecentLogs {
            recentLogs.removeLast(recentLogs.count - Self.maxRecentLogs)
        }
    }

    public mutating func clear() {
        hourlyBuckets.removeAll()
        domainStats.removeAll()
        recentLogs.removeAll()
    }

    /// Builds a PROTOCOL §5 compliant StatisticsBundle with zero-filled continuous timeline and exact reconciliation invariants.
    public func buildBundle(
        range: StatsRange,
        now: Date = Date(),
        calendar: Calendar = .current
    ) -> StatisticsBundle {
        let timeline: [StatsTimelineBucket]
        switch range {
        case .h24:
            timeline = buildHourlyTimeline(hours: 24, now: now, calendar: calendar)
        case .d7:
            timeline = buildDailyTimeline(days: 7, now: now, calendar: calendar)
        case .d30:
            timeline = buildDailyTimeline(days: 30, now: now, calendar: calendar)
        case .all:
            timeline = buildAllTimeline(calendar: calendar)
        }

        // Compute overview strictly by summing timeline buckets to guarantee sum(timeline[*].field) == overview.field
        var overview = StatsOverview()
        for b in timeline {
            overview.totalRequests += b.totalRequests
            overview.adsBlocked += b.adsBlocked
            overview.trackersBlocked += b.trackersBlocked
            overview.threatsBlocked += b.threatsBlocked
            overview.dnsBlocked += b.dnsBlocked
            overview.bytesSaved += b.bytesSaved
        }

        let topBlocked = domainStats.values
            .filter { !$0.domain.isEmpty && $0.blockedRequests > 0 }
            .sorted {
                if $0.blockedRequests != $1.blockedRequests {
                    return $0.blockedRequests > $1.blockedRequests
                }
                return $0.domain < $1.domain
            }
            .prefix(20)

        var companyMap: [String: CompanyStatItem] = [:]
        for item in domainStats.values where !item.domain.isEmpty {
            var cur = companyMap[item.company] ?? CompanyStatItem(
                company: item.company,
                category: item.category,
                blockedRequests: 0,
                totalRequests: 0
            )
            cur.blockedRequests += item.blockedRequests
            cur.totalRequests += item.totalRequests
            companyMap[item.company] = cur
        }
        let topCompanies = companyMap.values
            .filter { $0.blockedRequests > 0 }
            .sorted {
                if $0.blockedRequests != $1.blockedRequests {
                    return $0.blockedRequests > $1.blockedRequests
                }
                return $0.company < $1.company
            }
            .prefix(15)

        return StatisticsBundle(
            range: range,
            overview: overview,
            timeline: timeline,
            topBlockedDomains: Array(topBlocked),
            topCompanies: Array(topCompanies)
        )
    }

    private func buildHourlyTimeline(hours: Int, now: Date, calendar: Calendar) -> [StatsTimelineBucket] {
        let nowEpoch = Int64(now.timeIntervalSince1970)
        let currentHour = nowEpoch - ((nowEpoch % 3600 + 3600) % 3600)
        let startHour = currentHour - Int64((hours - 1) * 3600)
        var result: [StatsTimelineBucket] = []
        result.reserveCapacity(hours)
        for i in 0..<hours {
            let hStart = startHour + Int64(i * 3600)
            let label = Self.hourLabel(epochSeconds: hStart, calendar: calendar)
            if var existing = hourlyBuckets[String(hStart)] {
                existing.label = label
                result.append(existing)
            } else {
                result.append(StatsTimelineBucket(bucketStartEpochSeconds: hStart, label: label))
            }
        }
        return result
    }

    private func buildDailyTimeline(days: Int, now: Date, calendar: Calendar) -> [StatsTimelineBucket] {
        let todayStart = calendar.startOfDay(for: now)
        guard let firstDay = calendar.date(byAdding: .day, value: -(days - 1), to: todayStart) else {
            return []
        }
        var dayIndexMap: [Int64: Int] = [:]
        var result: [StatsTimelineBucket] = []
        result.reserveCapacity(days)
        for offset in 0..<days {
            guard let dayDate = calendar.date(byAdding: .day, value: offset, to: firstDay) else { continue }
            let dayEpoch = Int64(dayDate.timeIntervalSince1970)
            let label = Self.dayLabel(date: dayDate, calendar: calendar)
            dayIndexMap[dayEpoch] = result.count
            result.append(StatsTimelineBucket(bucketStartEpochSeconds: dayEpoch, label: label))
        }

        for bucket in hourlyBuckets.values {
            let date = Date(timeIntervalSince1970: TimeInterval(bucket.bucketStartEpochSeconds))
            let dayStart = calendar.startOfDay(for: date)
            let dayEpoch = Int64(dayStart.timeIntervalSince1970)
            if let idx = dayIndexMap[dayEpoch] {
                result[idx].totalRequests += bucket.totalRequests
                result[idx].adsBlocked += bucket.adsBlocked
                result[idx].trackersBlocked += bucket.trackersBlocked
                result[idx].threatsBlocked += bucket.threatsBlocked
                result[idx].dnsBlocked += bucket.dnsBlocked
                result[idx].bytesSaved += bucket.bytesSaved
            }
        }
        return result
    }

    private func buildAllTimeline(calendar: Calendar) -> [StatsTimelineBucket] {
        let nonEmpty = hourlyBuckets.values.filter { $0.totalRequests > 0 }
        guard let minEpoch = nonEmpty.map(\.bucketStartEpochSeconds).min(),
              let maxEpoch = nonEmpty.map(\.bucketStartEpochSeconds).max()
        else {
            return []
        }
        let spanSeconds = maxEpoch - minEpoch
        if spanSeconds > 48 * 3600 {
            let firstDay = calendar.startOfDay(for: Date(timeIntervalSince1970: TimeInterval(minEpoch)))
            let lastDay = calendar.startOfDay(for: Date(timeIntervalSince1970: TimeInterval(maxEpoch)))
            let dayDiff = calendar.dateComponents([.day], from: firstDay, to: lastDay).day ?? 0
            let totalDays = max(1, dayDiff + 1)
            return buildDailyTimeline(days: totalDays, now: lastDay, calendar: calendar)
        } else {
            let hoursCount = max(1, Int((maxEpoch - minEpoch) / 3600) + 1)
            var result: [StatsTimelineBucket] = []
            result.reserveCapacity(hoursCount)
            for i in 0..<hoursCount {
                let hStart = minEpoch + Int64(i * 3600)
                let label = Self.hourLabel(epochSeconds: hStart, calendar: calendar)
                if var existing = hourlyBuckets[String(hStart)] {
                    existing.label = label
                    result.append(existing)
                } else {
                    result.append(StatsTimelineBucket(bucketStartEpochSeconds: hStart, label: label))
                }
            }
            return result
        }
    }

    private static func hourLabel(epochSeconds: Int64, calendar: Calendar) -> String {
        let d = Date(timeIntervalSince1970: TimeInterval(epochSeconds))
        let h = calendar.component(.hour, from: d)
        return String(format: "%02d:00", Int32(h))
    }

    private static func dayLabel(date: Date, calendar: Calendar) -> String {
        let m = calendar.component(.month, from: date)
        let d = calendar.component(.day, from: date)
        return String(format: "%02d/%02d", Int32(m), Int32(d))
    }
}
