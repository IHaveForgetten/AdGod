import Foundation

public struct SyncItemEntry<Value: Codable & Equatable & Sendable>: Codable, Equatable, Sendable {
    public var value: Value
    public var updatedAt: String
    public var updatedBy: String
    public var deleted: Bool

    public init(value: Value, updatedAt: String, updatedBy: String, deleted: Bool = false) {
        self.value = value
        self.updatedAt = updatedAt
        self.updatedBy = updatedBy
        self.deleted = deleted
    }
}

public struct SyncScalarEntry<Value: Codable & Equatable & Sendable>: Codable, Equatable, Sendable {
    public var value: Value
    public var updatedAt: String
    public var updatedBy: String

    public init(value: Value, updatedAt: String, updatedBy: String) {
        self.value = value
        self.updatedAt = updatedAt
        self.updatedBy = updatedBy
    }
}

public struct SyncListSection<Value: Codable & Equatable & Sendable>: Codable, Equatable, Sendable {
    public var items: [String: SyncItemEntry<Value>]

    public init(items: [String: SyncItemEntry<Value>] = [:]) {
        self.items = items
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.items = try c.decodeIfPresent([String: SyncItemEntry<Value>].self, forKey: .items) ?? [:]
    }
}

public struct SyncAllowlistSection: Codable, Equatable, Sendable {
    public var items: [String: SyncItemEntry<String>]
    public var inverted: SyncScalarEntry<Bool>?

    public init(
        items: [String: SyncItemEntry<String>] = [:],
        inverted: SyncScalarEntry<Bool>? = nil
    ) {
        self.items = items
        self.inverted = inverted
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.items = try c.decodeIfPresent([String: SyncItemEntry<String>].self, forKey: .items) ?? [:]
        self.inverted = try c.decodeIfPresent(SyncScalarEntry<Bool>.self, forKey: .inverted)
    }
}

public struct SyncStealthSection: Codable, Equatable, Sendable {
    public var enabled: SyncScalarEntry<Bool>?
    public var blockTrackers: SyncScalarEntry<Bool>?
    public var stripTrackingParams: SyncScalarEntry<Bool>?
    public var sendDnt: SyncScalarEntry<Bool>?
    public var hideReferer: SyncScalarEntry<Bool>?
    public var blockWebrtc: SyncScalarEntry<Bool>?

    public init(
        enabled: SyncScalarEntry<Bool>? = nil,
        blockTrackers: SyncScalarEntry<Bool>? = nil,
        stripTrackingParams: SyncScalarEntry<Bool>? = nil,
        sendDnt: SyncScalarEntry<Bool>? = nil,
        hideReferer: SyncScalarEntry<Bool>? = nil,
        blockWebrtc: SyncScalarEntry<Bool>? = nil
    ) {
        self.enabled = enabled
        self.blockTrackers = blockTrackers
        self.stripTrackingParams = stripTrackingParams
        self.sendDnt = sendDnt
        self.hideReferer = hideReferer
        self.blockWebrtc = blockWebrtc
    }
}

public struct SyncSections: Codable, Equatable, Sendable {
    public var subscriptions: SyncListSection<CrossPlatformSubscription>
    public var userRules: SyncListSection<UserRule>
    public var allowlist: SyncAllowlistSection
    public var dnsFilters: SyncListSection<CrossPlatformDnsFilter>
    public var dnsUserRules: SyncListSection<String>
    public var dnsUpstreams: SyncListSection<DnsUpstream>
    public var stealth: SyncStealthSection

    public init(
        subscriptions: SyncListSection<CrossPlatformSubscription> = SyncListSection(),
        userRules: SyncListSection<UserRule> = SyncListSection(),
        allowlist: SyncAllowlistSection = SyncAllowlistSection(),
        dnsFilters: SyncListSection<CrossPlatformDnsFilter> = SyncListSection(),
        dnsUserRules: SyncListSection<String> = SyncListSection(),
        dnsUpstreams: SyncListSection<DnsUpstream> = SyncListSection(),
        stealth: SyncStealthSection = SyncStealthSection()
    ) {
        self.subscriptions = subscriptions
        self.userRules = userRules
        self.allowlist = allowlist
        self.dnsFilters = dnsFilters
        self.dnsUserRules = dnsUserRules
        self.dnsUpstreams = dnsUpstreams
        self.stealth = stealth
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.subscriptions = try c.decodeIfPresent(SyncListSection<CrossPlatformSubscription>.self, forKey: .subscriptions) ?? SyncListSection()
        self.userRules = try c.decodeIfPresent(SyncListSection<UserRule>.self, forKey: .userRules) ?? SyncListSection()
        self.allowlist = try c.decodeIfPresent(SyncAllowlistSection.self, forKey: .allowlist) ?? SyncAllowlistSection()
        self.dnsFilters = try c.decodeIfPresent(SyncListSection<CrossPlatformDnsFilter>.self, forKey: .dnsFilters) ?? SyncListSection()
        self.dnsUserRules = try c.decodeIfPresent(SyncListSection<String>.self, forKey: .dnsUserRules) ?? SyncListSection()
        self.dnsUpstreams = try c.decodeIfPresent(SyncListSection<DnsUpstream>.self, forKey: .dnsUpstreams) ?? SyncListSection()
        self.stealth = try c.decodeIfPresent(SyncStealthSection.self, forKey: .stealth) ?? SyncStealthSection()
    }
}

public struct SyncStateDocument: Codable, Equatable, Sendable {
    public var format: String
    public var syncVersion: Int
    public var revision: Int64
    public var updatedAt: String
    public var updatedBy: String
    public var sourceApp: String
    public var tombstoneRetentionDays: Int
    public var sections: SyncSections

    public init(
        format: String = WebDavSyncEngine.syncFormat,
        syncVersion: Int = WebDavSyncEngine.currentSyncVersion,
        revision: Int64 = 0,
        updatedAt: String = IsoTimestamp.formatUtcMillis(),
        updatedBy: String = "",
        sourceApp: String = AdGodConstants.sourceApp,
        tombstoneRetentionDays: Int = WebDavSyncEngine.defaultTombstoneRetentionDays,
        sections: SyncSections = SyncSections()
    ) {
        self.format = format
        self.syncVersion = syncVersion
        self.revision = revision
        self.updatedAt = updatedAt
        self.updatedBy = updatedBy
        self.sourceApp = sourceApp
        self.tombstoneRetentionDays = tombstoneRetentionDays
        self.sections = sections
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.format = try c.decodeIfPresent(String.self, forKey: .format) ?? WebDavSyncEngine.syncFormat
        self.syncVersion = try c.decodeIfPresent(Int.self, forKey: .syncVersion) ?? 1
        self.revision = try c.decodeIfPresent(Int64.self, forKey: .revision) ?? 0
        self.updatedAt = try c.decodeIfPresent(String.self, forKey: .updatedAt) ?? IsoTimestamp.formatUtcMillis()
        self.updatedBy = try c.decodeIfPresent(String.self, forKey: .updatedBy) ?? ""
        self.sourceApp = try c.decodeIfPresent(String.self, forKey: .sourceApp) ?? "unknown"
        self.tombstoneRetentionDays = max(1, try c.decodeIfPresent(Int.self, forKey: .tombstoneRetentionDays) ?? WebDavSyncEngine.defaultTombstoneRetentionDays)
        self.sections = try c.decodeIfPresent(SyncSections.self, forKey: .sections) ?? SyncSections()
    }
}

/// Private local sync baseline persisted to `webdav_sync_baseline.json` (never exported).
/// Tracks both `remoteFingerprint` and `syncedScope` so unchecked sections never pollute the baseline.
public struct WebDavSyncBaseline: Codable, Equatable, Sendable {
    public var remoteFingerprint: String
    public var syncedScope: WebDavSyncScope
    public var state: SyncStateDocument

    public init(
        remoteFingerprint: String,
        syncedScope: WebDavSyncScope,
        state: SyncStateDocument
    ) {
        self.remoteFingerprint = remoteFingerprint
        self.syncedScope = syncedScope
        self.state = state
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.remoteFingerprint = try c.decodeIfPresent(String.self, forKey: .remoteFingerprint) ?? ""
        self.syncedScope = try c.decodeIfPresent(WebDavSyncScope.self, forKey: .syncedScope) ?? WebDavSyncScope()
        self.state = try c.decodeIfPresent(SyncStateDocument.self, forKey: .state) ?? SyncStateDocument()
    }
}

public struct SyncMergeOutcome: Equatable, Sendable {
    public let mergedDocument: SyncStateDocument
    public let updatedSettings: AppSettings
    public let nextBaseline: WebDavSyncBaseline
    public let needsUpload: Bool
    public let appliedLocal: Bool
    public let pulledChanges: Int
    public let pushedChanges: Int
    public let tombstonesPruned: Int

    public init(
        mergedDocument: SyncStateDocument,
        updatedSettings: AppSettings,
        nextBaseline: WebDavSyncBaseline,
        needsUpload: Bool,
        appliedLocal: Bool,
        pulledChanges: Int,
        pushedChanges: Int,
        tombstonesPruned: Int
    ) {
        self.mergedDocument = mergedDocument
        self.updatedSettings = updatedSettings
        self.nextBaseline = nextBaseline
        self.needsUpload = needsUpload
        self.appliedLocal = appliedLocal
        self.pulledChanges = pulledChanges
        self.pushedChanges = pushedChanges
        self.tombstonesPruned = tombstonesPruned
    }
}

public struct SyncExecutionOutcome: Equatable, Sendable {
    public let result: WebDavSyncResult
    public let updatedSettings: AppSettings
    public let updatedBaseline: WebDavSyncBaseline?

    public init(
        result: WebDavSyncResult,
        updatedSettings: AppSettings,
        updatedBaseline: WebDavSyncBaseline?
    ) {
        self.result = result
        self.updatedSettings = updatedSettings
        self.updatedBaseline = updatedBaseline
    }
}

/// Pure three-way baseline + LWW-Element-Set bidirectional sync engine strictly per PROTOCOL §11.
public enum WebDavSyncEngine {
    public static let syncFormat = "adgod-sync-state"
    public static let currentSyncVersion = 1
    public static let defaultTombstoneRetentionDays = 90
    public static let antiResurrectionTimestamp = "1970-01-01T00:00:01.000Z"

    // MARK: - Canonical Keys (§11.3)

    public static func subscriptionKey(_ sub: CrossPlatformSubscription) -> String {
        let u = sub.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !u.isEmpty { return u }
        return "id:\(sub.id.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())"
    }

    public static func subscriptionKey(_ sub: FilterSubscription) -> String {
        let u = sub.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !u.isEmpty { return u }
        return "id:\(sub.id.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())"
    }

    public static func userRuleKey(_ rule: UserRule) -> String {
        rule.rule.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    public static func allowlistKey(_ domain: String) -> String {
        domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    }

    public static func dnsFilterKey(_ filter: CrossPlatformDnsFilter) -> String {
        let u = filter.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !u.isEmpty { return u }
        return "id:\(filter.id.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())"
    }

    public static func dnsFilterKey(_ filter: DnsFilter) -> String {
        let u = filter.url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !u.isEmpty { return u }
        return "id:\(filter.id.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())"
    }

    public static func dnsUserRuleKey(_ rule: String) -> String {
        rule.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    public static func dnsUpstreamKey(_ upstream: DnsUpstream) -> String {
        let p = upstream.proto.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let e = upstream.endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        return "\(p)|\(e)"
    }

    // MARK: - Pure Three-Way Merge Core

    public static func computeMerge(
        localSettings: AppSettings,
        remote: SyncStateDocument?,
        baseline: WebDavSyncBaseline?,
        remoteFingerprint: String,
        deviceId: String,
        now: Date = Date()
    ) -> SyncMergeOutcome {
        let nowIso = IsoTimestamp.formatUtcMillis(now)
        let scope = localSettings.webdav.syncScope
        let retentionDays = remote?.tombstoneRetentionDays ?? defaultTombstoneRetentionDays

        let validBaseline: WebDavSyncBaseline?
        if let b = baseline, b.remoteFingerprint == remoteFingerprint {
            validBaseline = b
        } else {
            validBaseline = nil
        }

        var mergedSections = SyncSections()
        var baselineSections = SyncSections()
        var nextSyncedScope = WebDavSyncScope.none
        var tombstonesPruned = 0

        // 1. subscriptions
        if scope.subscriptions {
            let localMap = buildLocalSubscriptionMap(localSettings.adBlocker.subscriptions)
            let sectionBase = (validBaseline?.syncedScope.subscriptions == true)
                ? validBaseline?.state.sections.subscriptions.items
                : nil
            let remoteItems = remote?.sections.subscriptions.items
            let localSection = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase,
                remoteItems: remoteItems,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: subscriptionsEqual,
                isBuiltinDisabled: { $0.url.lowercased().hasPrefix("builtin://") && !$0.enabled },
                preserveRemoteOnlyItem: { _ in false }
            )
            let (merged, pruned) = mergeAndPruneList(
                local: localSection,
                remote: remoteItems ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned
            mergedSections.subscriptions = SyncListSection(items: merged)
            baselineSections.subscriptions = SyncListSection(items: merged)
            nextSyncedScope.subscriptions = true
        } else {
            // Pass through remote verbatim; never pollute baseline for unchecked section
            mergedSections.subscriptions = remote?.sections.subscriptions ?? SyncListSection()
            baselineSections.subscriptions = SyncListSection()
            nextSyncedScope.subscriptions = false
        }

        // 2. userRules
        if scope.userRules {
            let localMap = buildLocalUserRulesMap(localSettings.adBlocker.userRules)
            let sectionBase = (validBaseline?.syncedScope.userRules == true)
                ? validBaseline?.state.sections.userRules.items
                : nil
            let remoteItems = remote?.sections.userRules.items
            let localSection = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase,
                remoteItems: remoteItems,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: userRulesEqual,
                isBuiltinDisabled: { _ in false },
                preserveRemoteOnlyItem: { _ in false }
            )
            let (merged, pruned) = mergeAndPruneList(
                local: localSection,
                remote: remoteItems ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned
            mergedSections.userRules = SyncListSection(items: merged)
            baselineSections.userRules = SyncListSection(items: merged)
            nextSyncedScope.userRules = true
        } else {
            mergedSections.userRules = remote?.sections.userRules ?? SyncListSection()
            baselineSections.userRules = SyncListSection()
            nextSyncedScope.userRules = false
        }

        // 3. allowlist (+ inverted)
        if scope.allowlist {
            let localMap = buildLocalAllowlistMap(localSettings.adBlocker.allowlist)
            let sectionBase = (validBaseline?.syncedScope.allowlist == true)
                ? validBaseline?.state.sections.allowlist
                : nil
            let remoteSection = remote?.sections.allowlist
            let localItems = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase?.items,
                remoteItems: remoteSection?.items,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: { $0 == $1 },
                isBuiltinDisabled: { _ in false },
                preserveRemoteOnlyItem: { _ in false }
            )
            let (mergedItems, pruned) = mergeAndPruneList(
                local: localItems,
                remote: remoteSection?.items ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned

            let localInv = buildScalarDelta(
                localValue: localSettings.adBlocker.allowlistInverted,
                baselineScalar: sectionBase?.inverted,
                remoteScalar: remoteSection?.inverted,
                isFirstSyncForSection: sectionBase == nil,
                hasRemoteDoc: remote != nil,
                deviceId: deviceId,
                nowIso: nowIso
            )
            let mergedInv = mergeScalar(localInv, remoteSection?.inverted)

            let section = SyncAllowlistSection(items: mergedItems, inverted: mergedInv)
            mergedSections.allowlist = section
            baselineSections.allowlist = section
            nextSyncedScope.allowlist = true
        } else {
            mergedSections.allowlist = remote?.sections.allowlist ?? SyncAllowlistSection()
            baselineSections.allowlist = SyncAllowlistSection()
            nextSyncedScope.allowlist = false
        }

        // 4. dnsFilters
        if scope.dnsFilters {
            let localMap = buildLocalDnsFiltersMap(localSettings.dns.dnsFilters)
            let sectionBase = (validBaseline?.syncedScope.dnsFilters == true)
                ? validBaseline?.state.sections.dnsFilters.items
                : nil
            let remoteItems = remote?.sections.dnsFilters.items
            let localSection = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase,
                remoteItems: remoteItems,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: dnsFiltersEqual,
                isBuiltinDisabled: { $0.url.lowercased().hasPrefix("builtin://") && !$0.enabled },
                preserveRemoteOnlyItem: { _ in false }
            )
            let (merged, pruned) = mergeAndPruneList(
                local: localSection,
                remote: remoteItems ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned
            mergedSections.dnsFilters = SyncListSection(items: merged)
            baselineSections.dnsFilters = SyncListSection(items: merged)
            nextSyncedScope.dnsFilters = true
        } else {
            mergedSections.dnsFilters = remote?.sections.dnsFilters ?? SyncListSection()
            baselineSections.dnsFilters = SyncListSection()
            nextSyncedScope.dnsFilters = false
        }

        // 5. dnsUserRules
        if scope.dnsUserRules {
            let localMap = buildLocalDnsUserRulesMap(localSettings.dns.dnsUserRules)
            let sectionBase = (validBaseline?.syncedScope.dnsUserRules == true)
                ? validBaseline?.state.sections.dnsUserRules.items
                : nil
            let remoteItems = remote?.sections.dnsUserRules.items
            let localSection = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase,
                remoteItems: remoteItems,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: { $0 == $1 },
                isBuiltinDisabled: { _ in false },
                preserveRemoteOnlyItem: { _ in false }
            )
            let (merged, pruned) = mergeAndPruneList(
                local: localSection,
                remote: remoteItems ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned
            mergedSections.dnsUserRules = SyncListSection(items: merged)
            baselineSections.dnsUserRules = SyncListSection(items: merged)
            nextSyncedScope.dnsUserRules = true
        } else {
            mergedSections.dnsUserRules = remote?.sections.dnsUserRules ?? SyncListSection()
            baselineSections.dnsUserRules = SyncListSection()
            nextSyncedScope.dnsUserRules = false
        }

        // 6. dnsUpstreams (iOS preserves remote `doq` upstreams verbatim without tombstoning!)
        if scope.dnsUpstreams {
            let localMap = buildLocalDnsUpstreamsMap(localSettings.dns.upstreams)
            let sectionBase = (validBaseline?.syncedScope.dnsUpstreams == true)
                ? validBaseline?.state.sections.dnsUpstreams.items
                : nil
            let remoteItems = remote?.sections.dnsUpstreams.items
            let localSection = buildListDelta(
                localItems: localMap,
                baselineItems: sectionBase,
                remoteItems: remoteItems,
                deviceId: deviceId,
                nowIso: nowIso,
                valuesEqual: dnsUpstreamsEqual,
                isBuiltinDisabled: { _ in false },
                preserveRemoteOnlyItem: { upstream in
                    upstream.proto.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == "doq"
                }
            )
            let (merged, pruned) = mergeAndPruneList(
                local: localSection,
                remote: remoteItems ?? [:],
                now: now,
                retentionDays: retentionDays
            )
            tombstonesPruned += pruned
            mergedSections.dnsUpstreams = SyncListSection(items: merged)
            baselineSections.dnsUpstreams = SyncListSection(items: merged)
            nextSyncedScope.dnsUpstreams = true
        } else {
            mergedSections.dnsUpstreams = remote?.sections.dnsUpstreams ?? SyncListSection()
            baselineSections.dnsUpstreams = SyncListSection()
            nextSyncedScope.dnsUpstreams = false
        }

        // 7. stealth
        if scope.stealth {
            let sectionBase = (validBaseline?.syncedScope.stealth == true)
                ? validBaseline?.state.sections.stealth
                : nil
            let remoteStealth = remote?.sections.stealth
            let isFirst = sectionBase == nil
            let hasRemote = remote != nil
            let s = localSettings.stealth

            let mergedStealth = SyncStealthSection(
                enabled: mergeScalar(
                    buildScalarDelta(localValue: s.enabled, baselineScalar: sectionBase?.enabled, remoteScalar: remoteStealth?.enabled, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.enabled
                ),
                blockTrackers: mergeScalar(
                    buildScalarDelta(localValue: s.blockTrackers, baselineScalar: sectionBase?.blockTrackers, remoteScalar: remoteStealth?.blockTrackers, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.blockTrackers
                ),
                stripTrackingParams: mergeScalar(
                    buildScalarDelta(localValue: s.stripTrackingParams, baselineScalar: sectionBase?.stripTrackingParams, remoteScalar: remoteStealth?.stripTrackingParams, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.stripTrackingParams
                ),
                sendDnt: mergeScalar(
                    buildScalarDelta(localValue: s.sendDnt, baselineScalar: sectionBase?.sendDnt, remoteScalar: remoteStealth?.sendDnt, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.sendDnt
                ),
                hideReferer: mergeScalar(
                    buildScalarDelta(localValue: s.hideReferer, baselineScalar: sectionBase?.hideReferer, remoteScalar: remoteStealth?.hideReferer, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.hideReferer
                ),
                blockWebrtc: mergeScalar(
                    buildScalarDelta(localValue: s.blockWebrtc, baselineScalar: sectionBase?.blockWebrtc, remoteScalar: remoteStealth?.blockWebrtc, isFirstSyncForSection: isFirst, hasRemoteDoc: hasRemote, deviceId: deviceId, nowIso: nowIso),
                    remoteStealth?.blockWebrtc
                )
            )
            mergedSections.stealth = mergedStealth
            baselineSections.stealth = mergedStealth
            nextSyncedScope.stealth = true
        } else {
            mergedSections.stealth = remote?.sections.stealth ?? SyncStealthSection()
            baselineSections.stealth = SyncStealthSection()
            nextSyncedScope.stealth = false
        }

        // Determine if remote upload is required (skip PUT if sections are canonically identical!)
        let pushedChanges = countPushedChanges(merged: mergedSections, remote: remote?.sections)
        let needsUpload: Bool
        if let remoteDoc = remote {
            needsUpload = !sectionsCanonicallyEqual(mergedSections, remoteDoc.sections)
        } else {
            needsUpload = true
        }

        let nextRevision: Int64
        let docUpdatedAt: String
        let docUpdatedBy: String
        let docSourceApp: String
        if needsUpload {
            nextRevision = (remote?.revision ?? 0) + 1
            docUpdatedAt = nowIso
            docUpdatedBy = deviceId
            docSourceApp = AdGodConstants.sourceApp
        } else {
            nextRevision = remote?.revision ?? 0
            docUpdatedAt = remote?.updatedAt ?? nowIso
            docUpdatedBy = remote?.updatedBy ?? deviceId
            docSourceApp = remote?.sourceApp ?? AdGodConstants.sourceApp
        }

        let mergedDoc = SyncStateDocument(
            format: syncFormat,
            syncVersion: currentSyncVersion,
            revision: nextRevision,
            updatedAt: docUpdatedAt,
            updatedBy: docUpdatedBy,
            sourceApp: docSourceApp,
            tombstoneRetentionDays: retentionDays,
            sections: mergedSections
        )

        let baselineDoc = SyncStateDocument(
            format: syncFormat,
            syncVersion: currentSyncVersion,
            revision: nextRevision,
            updatedAt: docUpdatedAt,
            updatedBy: docUpdatedBy,
            sourceApp: docSourceApp,
            tombstoneRetentionDays: retentionDays,
            sections: baselineSections
        )

        let nextBaseline = WebDavSyncBaseline(
            remoteFingerprint: remoteFingerprint,
            syncedScope: nextSyncedScope,
            state: baselineDoc
        )

        // Apply merged state onto local AppSettings (strictly scoped & isolated)
        let (updatedSettings, pulledChanges) = applyMergedSections(
            mergedSections,
            scope: scope,
            to: localSettings
        )

        return SyncMergeOutcome(
            mergedDocument: mergedDoc,
            updatedSettings: updatedSettings,
            nextBaseline: nextBaseline,
            needsUpload: needsUpload,
            appliedLocal: pulledChanges > 0,
            pulledChanges: pulledChanges,
            pushedChanges: pushedChanges,
            tombstonesPruned: tombstonesPruned
        )
    }

    // MARK: - Full Orchestrated Sync with Encryption Anti-Fork & ETag/If-Match 412 Retry

    public static func performSync(
        transport: WebDavRemoteTransport,
        settings: AppSettings,
        baseline: WebDavSyncBaseline?,
        overrideEncryptionPassword: String? = nil,
        now: Date = Date()
    ) async -> SyncExecutionOutcome {
        var workingSettings = settings
        let deviceId = workingSettings.webdav.ensureSyncDeviceId()
        let nowIso = IsoTimestamp.formatUtcMillis(now)

        let fingerprint: String
        do {
            fingerprint = try WebDavPaths.remoteFingerprint(
                serverUrl: workingSettings.webdav.serverUrl,
                remoteDir: workingSettings.webdav.remoteDir
            )
        } catch {
            return makeErrorOutcome(
                error: error,
                settings: workingSettings,
                baseline: baseline,
                nowIso: nowIso
            )
        }

        do {
            try await transport.ensureRemoteDirectory(config: workingSettings.webdav)
        } catch {
            return makeErrorOutcome(
                error: error,
                settings: workingSettings,
                baseline: baseline,
                nowIso: nowIso
            )
        }

        let effectivePassword = (overrideEncryptionPassword ?? workingSettings.webdav.encryptionPassword)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let useEncryption = !effectivePassword.isEmpty
        let targetFileName = useEncryption ? WebDavPaths.encryptedSyncFileName : WebDavPaths.plainSyncFileName

        // Up to 2 attempts: initial + 1 retry on HTTP 412 Precondition Failed (§11.6)
        for attempt in 0..<2 {
            do {
                let fetchOutcome = try await fetchRemoteSyncDocument(
                    transport: transport,
                    config: workingSettings.webdav,
                    effectivePassword: effectivePassword
                )

                let mergeOutcome = computeMerge(
                    localSettings: workingSettings,
                    remote: fetchOutcome.document,
                    baseline: baseline,
                    remoteFingerprint: fingerprint,
                    deviceId: deviceId,
                    now: now
                )

                let mustUpload = mergeOutcome.needsUpload || fetchOutcome.migratingFromPlain
                var newEtag = fetchOutcome.etag
                var uploaded = false

                if mustUpload {
                    let encoder = JSONEncoder()
                    encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
                    let plainBytes = try encoder.encode(mergeOutcome.mergedDocument)
                    let uploadBytes: Data
                    if useEncryption {
                        uploadBytes = try WebDavCrypto.encrypt(
                            plaintext: plainBytes,
                            password: effectivePassword,
                            sourceApp: AdGodConstants.sourceApp,
                            exportedAt: IsoTimestamp.nowUtcSeconds(now)
                        )
                    } else {
                        uploadBytes = plainBytes
                    }

                    // Only send If-Match when updating the same remote file (not migrating plain -> encrypted)
                    let ifMatch = fetchOutcome.migratingFromPlain ? nil : fetchOutcome.etag
                    do {
                        newEtag = try await transport.putFile(
                            config: workingSettings.webdav,
                            fileName: targetFileName,
                            data: uploadBytes,
                            ifMatchEtag: ifMatch
                        ) ?? newEtag
                        uploaded = true
                    } catch WebDavError.preconditionFailed {
                        if attempt == 0 {
                            continue
                        }
                        throw WebDavError.preconditionFailed
                    } catch WebDavError.notImplemented {
                        // Server does not support If-Match: fallback to unconditional PUT once (§11.6)
                        newEtag = try await transport.putFile(
                            config: workingSettings.webdav,
                            fileName: targetFileName,
                            data: uploadBytes,
                            ifMatchEtag: nil
                        ) ?? newEtag
                        uploaded = true
                    }

                    // Plain -> Encrypted migration: delete legacy plain sync file ONLY AFTER encrypted PUT succeeds (§11.2)
                    if fetchOutcome.migratingFromPlain && uploaded {
                        try? await transport.deleteFile(
                            config: workingSettings.webdav,
                            fileName: WebDavPaths.plainSyncFileName
                        )
                    }
                }

                var finalSettings = mergeOutcome.updatedSettings
                finalSettings.webdav.lastSyncAt = nowIso
                finalSettings.webdav.lastSyncStatus = "ok"
                finalSettings.webdav.lastSyncError = nil
                finalSettings.webdav.lastSyncRevision = mergeOutcome.mergedDocument.revision
                finalSettings.webdav.lastSyncEtag = newEtag

                let result = WebDavSyncResult(
                    ok: true,
                    revision: mergeOutcome.mergedDocument.revision,
                    encrypted: useEncryption,
                    uploaded: uploaded,
                    appliedLocal: mergeOutcome.appliedLocal,
                    pulledChanges: mergeOutcome.pulledChanges,
                    pushedChanges: mergeOutcome.pushedChanges,
                    tombstonesPruned: mergeOutcome.tombstonesPruned,
                    syncedAt: nowIso,
                    remoteFileName: targetFileName,
                    needsPassword: false,
                    error: nil
                )

                return SyncExecutionOutcome(
                    result: result,
                    updatedSettings: finalSettings,
                    updatedBaseline: mergeOutcome.nextBaseline
                )
            } catch {
                return makeErrorOutcome(
                    error: error,
                    settings: workingSettings,
                    baseline: baseline,
                    nowIso: nowIso
                )
            }
        }

        return makeErrorOutcome(
            error: WebDavError.preconditionFailed,
            settings: workingSettings,
            baseline: baseline,
            nowIso: nowIso
        )
    }

    // MARK: - Remote Fetch & Anti-Fork (§11.2)

    private struct RemoteFetchResult {
        let document: SyncStateDocument?
        let etag: String?
        let migratingFromPlain: Bool
    }

    private static func fetchRemoteSyncDocument(
        transport: WebDavRemoteTransport,
        config: WebDavSettings,
        effectivePassword: String
    ) async throws -> RemoteFetchResult {
        let hasPassword = !effectivePassword.isEmpty
        if hasPassword {
            if let encFile = try await transport.getFile(config: config, fileName: WebDavPaths.encryptedSyncFileName) {
                let decrypted = try WebDavCrypto.decrypt(envelopeData: encFile.data, password: effectivePassword)
                let doc = try decodeSyncDocument(decrypted)
                return RemoteFetchResult(document: doc, etag: encFile.etag, migratingFromPlain: false)
            }
            // Encrypted file missing (404): probe legacy plain sync file for migration
            if let plainFile = try await transport.getFile(config: config, fileName: WebDavPaths.plainSyncFileName) {
                if WebDavCrypto.isEncryptedEnvelope(plainFile.data) {
                    let decrypted = try WebDavCrypto.decrypt(envelopeData: plainFile.data, password: effectivePassword)
                    let doc = try decodeSyncDocument(decrypted)
                    return RemoteFetchResult(document: doc, etag: plainFile.etag, migratingFromPlain: true)
                }
                let doc = try decodeSyncDocument(plainFile.data)
                return RemoteFetchResult(document: doc, etag: plainFile.etag, migratingFromPlain: true)
            }
            return RemoteFetchResult(document: nil, etag: nil, migratingFromPlain: false)
        } else {
            // No local encryption password: MUST probe encrypted file first to prevent silent plaintext fork!
            if let _ = try await transport.getFile(config: config, fileName: WebDavPaths.encryptedSyncFileName) {
                throw WebDavError.passwordRequired("Remote encrypted sync state exists (\(WebDavPaths.encryptedSyncFileName))")
            }
            if let plainFile = try await transport.getFile(config: config, fileName: WebDavPaths.plainSyncFileName) {
                if WebDavCrypto.isEncryptedEnvelope(plainFile.data) {
                    throw WebDavError.passwordRequired("Remote sync file is encrypted")
                }
                let doc = try decodeSyncDocument(plainFile.data)
                return RemoteFetchResult(document: doc, etag: plainFile.etag, migratingFromPlain: false)
            }
            return RemoteFetchResult(document: nil, etag: nil, migratingFromPlain: false)
        }
    }

    private static func decodeSyncDocument(_ data: Data) throws -> SyncStateDocument {
        let doc = try JSONDecoder().decode(SyncStateDocument.self, from: data)
        guard doc.syncVersion == 1 else {
            throw WebDavError.httpError(statusCode: 422, message: "Unsupported syncVersion: \(doc.syncVersion)")
        }
        return doc
    }

    // MARK: - Delta & CRDT Merge Internals

    private static func buildListDelta<T: Codable & Equatable & Sendable>(
        localItems: [String: T],
        baselineItems: [String: SyncItemEntry<T>]?,
        remoteItems: [String: SyncItemEntry<T>]?,
        deviceId: String,
        nowIso: String,
        valuesEqual: (T, T) -> Bool,
        isBuiltinDisabled: (T) -> Bool,
        preserveRemoteOnlyItem: (T) -> Bool
    ) -> [String: SyncItemEntry<T>] {
        var result: [String: SyncItemEntry<T>] = [:]

        // First sync for this section (baselineItems == nil)
        guard let base = baselineItems else {
            let hasRemoteDoc = remoteItems != nil
            for (key, localVal) in localItems {
                if hasRemoteDoc, remoteItems?[key] != nil {
                    // Anti-resurrection rule (§11.4): existing remote items (alive or tombstoned) win over new device defaults
                    result[key] = SyncItemEntry(
                        value: localVal,
                        updatedAt: antiResurrectionTimestamp,
                        updatedBy: deviceId,
                        deleted: false
                    )
                } else {
                    // New cloud init or truly custom local item not present in remote
                    result[key] = SyncItemEntry(
                        value: localVal,
                        updatedAt: nowIso,
                        updatedBy: deviceId,
                        deleted: false
                    )
                }
            }
            return result
        }

        // Incremental 3-way sync (baselineItems != nil)
        for (key, localVal) in localItems {
            if let baseEntry = base[key] {
                if baseEntry.deleted {
                    // Built-in filter downgrade anti-resurrection guard:
                    // If baseline has deleted == true and local built-in item remained disabled (`enabled == false`),
                    // keep the tombstone verbatim so 2nd sync NEVER resurrects it!
                    if isBuiltinDisabled(localVal) {
                        result[key] = baseEntry
                    } else {
                        // User explicitly re-enabled built-in filter or re-added custom item
                        result[key] = SyncItemEntry(
                            value: localVal,
                            updatedAt: nowIso,
                            updatedBy: deviceId,
                            deleted: false
                        )
                    }
                } else {
                    if valuesEqual(localVal, baseEntry.value) {
                        result[key] = baseEntry
                    } else {
                        result[key] = SyncItemEntry(
                            value: localVal,
                            updatedAt: nowIso,
                            updatedBy: deviceId,
                            deleted: false
                        )
                    }
                }
            } else {
                // Newly added locally since baseline
                result[key] = SyncItemEntry(
                    value: localVal,
                    updatedAt: nowIso,
                    updatedBy: deviceId,
                    deleted: false
                )
            }
        }

        // Handle items present in baseline but absent locally
        for (key, baseEntry) in base where localItems[key] == nil {
            if preserveRemoteOnlyItem(baseEntry.value) {
                // Preserve unsupported remote protocol entries (e.g., `doq` upstreams) without tombstoning
                result[key] = baseEntry
            } else if baseEntry.deleted {
                result[key] = baseEntry
            } else {
                result[key] = SyncItemEntry(
                    value: baseEntry.value,
                    updatedAt: nowIso,
                    updatedBy: deviceId,
                    deleted: true
                )
            }
        }

        return result
    }

    private static func buildScalarDelta<T: Codable & Equatable & Sendable>(
        localValue: T,
        baselineScalar: SyncScalarEntry<T>?,
        remoteScalar: SyncScalarEntry<T>?,
        isFirstSyncForSection: Bool,
        hasRemoteDoc: Bool,
        deviceId: String,
        nowIso: String
    ) -> SyncScalarEntry<T> {
        if isFirstSyncForSection {
            if hasRemoteDoc && remoteScalar != nil {
                return SyncScalarEntry(
                    value: localValue,
                    updatedAt: antiResurrectionTimestamp,
                    updatedBy: deviceId
                )
            }
            return SyncScalarEntry(
                value: localValue,
                updatedAt: nowIso,
                updatedBy: deviceId
            )
        }
        guard let base = baselineScalar else {
            return SyncScalarEntry(value: localValue, updatedAt: nowIso, updatedBy: deviceId)
        }
        if base.value == localValue {
            return base
        }
        return SyncScalarEntry(value: localValue, updatedAt: nowIso, updatedBy: deviceId)
    }

    private static func mergeAndPruneList<T: Codable & Equatable & Sendable>(
        local: [String: SyncItemEntry<T>],
        remote: [String: SyncItemEntry<T>],
        now: Date,
        retentionDays: Int
    ) -> ([String: SyncItemEntry<T>], Int) {
        var merged: [String: SyncItemEntry<T>] = [:]
        let allKeys = Set(local.keys).union(remote.keys)
        for key in allKeys {
            switch (local[key], remote[key]) {
            case (let l?, nil):
                merged[key] = l
            case (nil, let r?):
                merged[key] = r
            case (let l?, let r?):
                merged[key] = pickWinningItem(l, r)
            case (nil, nil):
                break
            }
        }

        // Tombstone garbage collection (> retentionDays old)
        let cutoff = now.addingTimeInterval(-Double(max(1, retentionDays)) * 86_400.0)
        var pruned = 0
        var finalItems: [String: SyncItemEntry<T>] = [:]
        for (key, entry) in merged {
            if entry.deleted,
               let ts = IsoTimestamp.parse(entry.updatedAt),
               ts < cutoff
            {
                pruned += 1
                continue
            }
            finalItems[key] = entry
        }
        return (finalItems, pruned)
    }

    private static func pickWinningItem<T>(_ a: SyncItemEntry<T>, _ b: SyncItemEntry<T>) -> SyncItemEntry<T> {
        if a.updatedAt != b.updatedAt {
            return a.updatedAt > b.updatedAt ? a : b
        }
        if a.updatedBy != b.updatedBy {
            return a.updatedBy > b.updatedBy ? a : b
        }
        // Tie-breaker: deleted == true wins
        if a.deleted != b.deleted {
            return a.deleted ? a : b
        }
        return a
    }

    private static func mergeScalar<T>(
        _ a: SyncScalarEntry<T>?,
        _ b: SyncScalarEntry<T>?
    ) -> SyncScalarEntry<T>? {
        switch (a, b) {
        case (nil, nil):
            return nil
        case (let x?, nil):
            return x
        case (nil, let y?):
            return y
        case (let x?, let y?):
            if x.updatedAt != y.updatedAt {
                return x.updatedAt > y.updatedAt ? x : y
            }
            return x.updatedBy >= y.updatedBy ? x : y
        }
    }

    // MARK: - Local Map Builders

    private static func buildLocalSubscriptionMap(_ list: [FilterSubscription]) -> [String: CrossPlatformSubscription] {
        var map: [String: CrossPlatformSubscription] = [:]
        for sub in list {
            let item = CrossPlatformSubscription(
                id: sub.id,
                name: sub.name,
                url: sub.url,
                category: sub.category,
                enabled: sub.enabled
            )
            map[subscriptionKey(item)] = item
        }
        return map
    }

    private static func buildLocalUserRulesMap(_ list: [UserRule]) -> [String: UserRule] {
        var map: [String: UserRule] = [:]
        for rule in list {
            let k = userRuleKey(rule)
            guard !k.isEmpty else { continue }
            map[k] = UserRule(id: rule.id, rule: k, enabled: rule.enabled, comment: rule.comment)
        }
        return map
    }

    private static func buildLocalAllowlistMap(_ list: [String]) -> [String: String] {
        var map: [String: String] = [:]
        for domain in list {
            let k = allowlistKey(domain)
            guard !k.isEmpty else { continue }
            map[k] = k
        }
        return map
    }

    private static func buildLocalDnsFiltersMap(_ list: [DnsFilter]) -> [String: CrossPlatformDnsFilter] {
        var map: [String: CrossPlatformDnsFilter] = [:]
        for df in list {
            let item = CrossPlatformDnsFilter(id: df.id, name: df.name, url: df.url, enabled: df.enabled)
            map[dnsFilterKey(item)] = item
        }
        return map
    }

    private static func buildLocalDnsUserRulesMap(_ list: [String]) -> [String: String] {
        var map: [String: String] = [:]
        for rule in list {
            let k = dnsUserRuleKey(rule)
            guard !k.isEmpty else { continue }
            map[k] = k
        }
        return map
    }

    private static func buildLocalDnsUpstreamsMap(_ list: [DnsUpstream]) -> [String: DnsUpstream] {
        var map: [String: DnsUpstream] = [:]
        for u in list {
            let clean = DnsUpstream(
                id: u.id,
                name: u.name,
                proto: u.proto.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
                endpoint: u.endpoint.trimmingCharacters(in: .whitespacesAndNewlines),
                bootstrapIp: u.bootstrapIp
            )
            map[dnsUpstreamKey(clean)] = clean
        }
        return map
    }

    // MARK: - Apply Merged Sections to AppSettings

    private static func applyMergedSections(
        _ sections: SyncSections,
        scope: WebDavSyncScope,
        to current: AppSettings
    ) -> (AppSettings, Int) {
        var next = current
        var pulled = 0

        if scope.subscriptions {
            let currentMap = buildLocalSubscriptionMap(current.adBlocker.subscriptions)
            var resultSubs: [FilterSubscription] = []
            var handledKeys = Set<String>()

            // Sorted deterministically by key
            for key in sections.subscriptions.items.keys.sorted() {
                guard let entry = sections.subscriptions.items[key] else { continue }
                let existing = current.adBlocker.subscriptions.first(where: { subscriptionKey($0) == key })
                if entry.deleted {
                    // Built-in protection (§11.4): downgrade tombstoned built-in to enabled = false instead of deleting definition
                    if let ex = existing, ex.isBuiltin {
                        var disabled = ex
                        if disabled.enabled {
                            disabled.enabled = false
                            pulled += 1
                        }
                        resultSubs.append(disabled)
                        handledKeys.insert(key)
                    } else if existing != nil {
                        pulled += 1
                    }
                    continue
                }

                let val = entry.value
                let isBuiltin = existing?.isBuiltin ?? val.url.lowercased().hasPrefix("builtin://")
                resultSubs.append(FilterSubscription(
                    id: val.id,
                    name: val.name,
                    url: val.url,
                    category: val.category,
                    enabled: val.enabled,
                    ruleCount: existing?.ruleCount ?? 0,
                    lastUpdatedAt: existing?.lastUpdatedAt,
                    builtin: isBuiltin
                ))
                handledKeys.insert(key)
                if let prev = currentMap[key] {
                    if !subscriptionsEqual(prev, val) {
                        pulled += 1
                    }
                } else {
                    pulled += 1
                }
            }

            // Preserve any built-in subscriptions missing from remote (downgraded to disabled)
            for ex in current.adBlocker.subscriptions where ex.isBuiltin {
                let k = subscriptionKey(ex)
                if !handledKeys.contains(k) {
                    var disabled = ex
                    if disabled.enabled {
                        disabled.enabled = false
                        pulled += 1
                    }
                    resultSubs.append(disabled)
                }
            }

            next.adBlocker.subscriptions = resultSubs
        }

        if scope.userRules {
            let currentMap = buildLocalUserRulesMap(current.adBlocker.userRules)
            var resultRules: [UserRule] = []
            var aliveKeys = Set<String>()
            for key in sections.userRules.items.keys.sorted() {
                guard let entry = sections.userRules.items[key], !entry.deleted else { continue }
                aliveKeys.insert(key)
                resultRules.append(entry.value)
                if let prev = currentMap[key] {
                    if !userRulesEqual(prev, entry.value) { pulled += 1 }
                } else {
                    pulled += 1
                }
            }
            for oldKey in currentMap.keys where !aliveKeys.contains(oldKey) {
                pulled += 1
            }
            next.adBlocker.userRules = resultRules
        }

        if scope.allowlist {
            let currentSet = Set(current.adBlocker.allowlist.map(allowlistKey))
            var resultDomains: [String] = []
            for key in sections.allowlist.items.keys.sorted() {
                guard let entry = sections.allowlist.items[key], !entry.deleted else { continue }
                resultDomains.append(allowlistKey(entry.value))
            }
            let newSet = Set(resultDomains)
            pulled += newSet.symmetricDifference(currentSet).count
            next.adBlocker.allowlist = resultDomains

            if let inv = sections.allowlist.inverted, inv.value != current.adBlocker.allowlistInverted {
                next.adBlocker.allowlistInverted = inv.value
                pulled += 1
            }
        }

        if scope.dnsFilters {
            let currentMap = buildLocalDnsFiltersMap(current.dns.dnsFilters)
            var resultFilters: [DnsFilter] = []
            var handledKeys = Set<String>()

            for key in sections.dnsFilters.items.keys.sorted() {
                guard let entry = sections.dnsFilters.items[key] else { continue }
                let existing = current.dns.dnsFilters.first(where: { dnsFilterKey($0) == key })
                if entry.deleted {
                    if let ex = existing, ex.isBuiltin {
                        var disabled = ex
                        if disabled.enabled {
                            disabled.enabled = false
                            pulled += 1
                        }
                        resultFilters.append(disabled)
                        handledKeys.insert(key)
                    } else if existing != nil {
                        pulled += 1
                    }
                    continue
                }

                let val = entry.value
                let isBuiltin = existing?.isBuiltin ?? val.url.lowercased().hasPrefix("builtin://")
                resultFilters.append(DnsFilter(
                    id: val.id,
                    name: val.name,
                    url: val.url,
                    enabled: val.enabled,
                    builtin: isBuiltin
                ))
                handledKeys.insert(key)
                if let prev = currentMap[key] {
                    if !dnsFiltersEqual(prev, val) { pulled += 1 }
                } else {
                    pulled += 1
                }
            }

            for ex in current.dns.dnsFilters where ex.isBuiltin {
                let k = dnsFilterKey(ex)
                if !handledKeys.contains(k) {
                    var disabled = ex
                    if disabled.enabled {
                        disabled.enabled = false
                        pulled += 1
                    }
                    resultFilters.append(disabled)
                }
            }

            next.dns.dnsFilters = resultFilters
        }

        if scope.dnsUserRules {
            let currentSet = Set(current.dns.dnsUserRules.map(dnsUserRuleKey))
            var resultRules: [String] = []
            for key in sections.dnsUserRules.items.keys.sorted() {
                guard let entry = sections.dnsUserRules.items[key], !entry.deleted else { continue }
                resultRules.append(dnsUserRuleKey(entry.value))
            }
            let newSet = Set(resultRules)
            pulled += newSet.symmetricDifference(currentSet).count
            next.dns.dnsUserRules = resultRules
        }

        if scope.dnsUpstreams {
            let currentMap = buildLocalDnsUpstreamsMap(current.dns.upstreams)
            var resultUpstreams: [DnsUpstream] = []
            var aliveKeys = Set<String>()
            for key in sections.dnsUpstreams.items.keys.sorted() {
                guard let entry = sections.dnsUpstreams.items[key], !entry.deleted else { continue }
                let proto = entry.value.proto.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                // iOS only applies doh/dot/udp locally; `doq` stays untouched in cloud/baseline (§11.5)
                guard proto == "doh" || proto == "dot" || proto == "udp" else { continue }
                aliveKeys.insert(key)
                resultUpstreams.append(entry.value)
                if let prev = currentMap[key] {
                    if !dnsUpstreamsEqual(prev, entry.value) { pulled += 1 }
                } else {
                    pulled += 1
                }
            }
            for oldKey in currentMap.keys where !aliveKeys.contains(oldKey) {
                pulled += 1
            }
            if !resultUpstreams.isEmpty {
                next.dns.upstreams = resultUpstreams
                if !resultUpstreams.contains(where: { $0.id == next.dns.activeUpstreamId }) {
                    next.dns.activeUpstreamId = resultUpstreams[0].id
                }
            }
        }

        if scope.stealth {
            let st = sections.stealth
            if let v = st.enabled?.value, v != next.stealth.enabled {
                next.stealth.enabled = v
                pulled += 1
            }
            if let v = st.blockTrackers?.value, v != next.stealth.blockTrackers {
                next.stealth.blockTrackers = v
                pulled += 1
            }
            if let v = st.stripTrackingParams?.value, v != next.stealth.stripTrackingParams {
                next.stealth.stripTrackingParams = v
                pulled += 1
            }
            if let v = st.sendDnt?.value, v != next.stealth.sendDnt {
                next.stealth.sendDnt = v
                pulled += 1
            }
            if let v = st.hideReferer?.value, v != next.stealth.hideReferer {
                next.stealth.hideReferer = v
                pulled += 1
            }
            if let v = st.blockWebrtc?.value, v != next.stealth.blockWebrtc {
                next.stealth.blockWebrtc = v
                pulled += 1
            }
        }

        // Strict isolation guarantee (§11.5):
        next.webdav = current.webdav
        next.adGodHome = current.adGodHome
        next.general = current.general
        next.safari = current.safari
        next.dns.tunnelEnabled = current.dns.tunnelEnabled
        next.dns.systemDnsProfileEnabled = current.dns.systemDnsProfileEnabled
        next.dns.allowInsecureTls = current.dns.allowInsecureTls

        return (next, pulled)
    }

    // MARK: - Canonical Comparisons & Change Counters

    private static func subscriptionsEqual(_ a: CrossPlatformSubscription, _ b: CrossPlatformSubscription) -> Bool {
        a.name == b.name && a.url.trimmingCharacters(in: .whitespacesAndNewlines) == b.url.trimmingCharacters(in: .whitespacesAndNewlines)
            && a.category == b.category && a.enabled == b.enabled
    }

    private static func userRulesEqual(_ a: UserRule, _ b: UserRule) -> Bool {
        let ca = (a.comment ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let cb = (b.comment ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return a.rule.trimmingCharacters(in: .whitespacesAndNewlines) == b.rule.trimmingCharacters(in: .whitespacesAndNewlines)
            && a.enabled == b.enabled && ca == cb
    }

    private static func dnsFiltersEqual(_ a: CrossPlatformDnsFilter, _ b: CrossPlatformDnsFilter) -> Bool {
        a.name == b.name && a.url.trimmingCharacters(in: .whitespacesAndNewlines) == b.url.trimmingCharacters(in: .whitespacesAndNewlines)
            && a.enabled == b.enabled
    }

    private static func dnsUpstreamsEqual(_ a: DnsUpstream, _ b: DnsUpstream) -> Bool {
        a.name == b.name
            && a.proto.lowercased() == b.proto.lowercased()
            && a.endpoint.trimmingCharacters(in: .whitespacesAndNewlines) == b.endpoint.trimmingCharacters(in: .whitespacesAndNewlines)
            && (a.bootstrapIp ?? "") == (b.bootstrapIp ?? "")
    }

    private static func sectionsCanonicallyEqual(_ a: SyncSections, _ b: SyncSections) -> Bool {
        a == b
    }

    private static func countPushedChanges(merged: SyncSections, remote: SyncSections?) -> Int {
        guard let r = remote else {
            return merged.subscriptions.items.count
                + merged.userRules.items.count
                + merged.allowlist.items.count
                + merged.dnsFilters.items.count
                + merged.dnsUserRules.items.count
                + merged.dnsUpstreams.items.count
                + 1
        }
        var count = 0
        count += diffMapCount(merged.subscriptions.items, r.subscriptions.items)
        count += diffMapCount(merged.userRules.items, r.userRules.items)
        count += diffMapCount(merged.allowlist.items, r.allowlist.items)
        if merged.allowlist.inverted != r.allowlist.inverted { count += 1 }
        count += diffMapCount(merged.dnsFilters.items, r.dnsFilters.items)
        count += diffMapCount(merged.dnsUserRules.items, r.dnsUserRules.items)
        count += diffMapCount(merged.dnsUpstreams.items, r.dnsUpstreams.items)
        if merged.stealth != r.stealth { count += 1 }
        return count
    }

    private static func diffMapCount<T: Equatable>(
        _ merged: [String: SyncItemEntry<T>],
        _ remote: [String: SyncItemEntry<T>]
    ) -> Int {
        var diff = 0
        let keys = Set(merged.keys).union(remote.keys)
        for k in keys {
            if merged[k] != remote[k] {
                diff += 1
            }
        }
        return diff
    }

    private static func makeErrorOutcome(
        error: Error,
        settings: AppSettings,
        baseline: WebDavSyncBaseline?,
        nowIso: String
    ) -> SyncExecutionOutcome {
        var updated = settings
        let needsPwd: Bool
        if let davErr = error as? WebDavError {
            needsPwd = davErr.isPasswordError
        } else {
            needsPwd = false
        }
        let message = error.localizedDescription
        updated.webdav.lastSyncAt = nowIso
        updated.webdav.lastSyncStatus = "error"
        updated.webdav.lastSyncError = message

        let hasLocalPwd = !updated.webdav.encryptionPassword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let encrypted = hasLocalPwd || needsPwd
        let fileName = encrypted
            ? WebDavPaths.encryptedSyncFileName
            : WebDavPaths.plainSyncFileName

        let result = WebDavSyncResult(
            ok: false,
            revision: updated.webdav.lastSyncRevision,
            encrypted: encrypted,
            uploaded: false,
            appliedLocal: false,
            pulledChanges: 0,
            pushedChanges: 0,
            tombstonesPruned: 0,
            syncedAt: nowIso,
            remoteFileName: fileName,
            needsPassword: needsPwd,
            error: message
        )
        return SyncExecutionOutcome(result: result, updatedSettings: updated, updatedBaseline: baseline)
    }
}
