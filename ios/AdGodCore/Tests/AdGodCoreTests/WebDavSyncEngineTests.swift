import AdGodCore
import XCTest

final class WebDavSyncEngineTests: XCTestCase {
    private actor InMemoryWebDavTransport: WebDavRemoteTransport {
        var files: [String: (data: Data, etag: String)] = [:]
        var putCount: Int = 0
        var failFirstPutWith412: Bool = false
        var failFirstPutWith501: Bool = false
        var concurrentUpdateOn412: (@Sendable (inout [String: (data: Data, etag: String)]) -> Void)?

        func setFile(_ name: String, data: Data, etag: String = "\"etag-1\"") {
            files[name] = (data, etag)
        }

        func setFailFirstPutWith412(
            _ value: Bool,
            onConflict: (@Sendable (inout [String: (data: Data, etag: String)]) -> Void)? = nil
        ) {
            failFirstPutWith412 = value
            concurrentUpdateOn412 = onConflict
        }

        func setFailFirstPutWith501(_ value: Bool) {
            failFirstPutWith501 = value
        }

        func getStoredFile(_ name: String) -> (data: Data, etag: String)? {
            files[name]
        }

        func getPutCount() -> Int {
            putCount
        }

        func ensureRemoteDirectory(config: WebDavSettings) async throws {}

        func getFile(config: WebDavSettings, fileName: String) async throws -> WebDavDownloadedFile? {
            guard let entry = files[fileName] else { return nil }
            return WebDavDownloadedFile(data: entry.data, etag: entry.etag)
        }

        func putFile(config: WebDavSettings, fileName: String, data: Data, ifMatchEtag: String?) async throws -> String? {
            putCount += 1
            if failFirstPutWith412 {
                failFirstPutWith412 = false
                concurrentUpdateOn412?(&files)
                throw WebDavError.preconditionFailed
            }
            if failFirstPutWith501 && ifMatchEtag != nil {
                failFirstPutWith501 = false
                throw WebDavError.notImplemented
            }
            if let expected = ifMatchEtag, let current = files[fileName], current.etag != expected {
                throw WebDavError.preconditionFailed
            }
            let newEtag = "\"etag-\(putCount + 1)\""
            files[fileName] = (data, newEtag)
            return newEtag
        }

        func deleteFile(config: WebDavSettings, fileName: String) async throws {
            files.removeValue(forKey: fileName)
        }
    }

    private func makeBaseSettings() -> AppSettings {
        var s = AppSettings.makeDefault()
        s.webdav.enabled = true
        s.webdav.serverUrl = "https://dav.example.com"
        s.webdav.remoteDir = "/AdGod"
        s.webdav.syncDeviceId = "ios-11223344"
        return s
    }

    func testFirstSyncAntiResurrectionPreventsDefaultItemsFromResurrectingTombstones() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        var settings = makeBaseSettings()
        settings.adBlocker.userRules = [
            UserRule(id: "u1", rule: "||local-custom.example^", enabled: true),
        ]
        settings.adBlocker.allowlist = ["removed-in-cloud.com", "only-local.com"]

        // Remote already tombstoned `removed-in-cloud.com` and set stealth.hideReferer = true
        var remote = SyncStateDocument(
            revision: 5,
            updatedAt: "2026-12-30T10:00:00.000Z",
            updatedBy: "desktop-aabbccdd",
            sourceApp: "desktop"
        )
        remote.sections.allowlist.items["removed-in-cloud.com"] = SyncItemEntry(
            value: "removed-in-cloud.com",
            updatedAt: "2026-12-30T10:00:00.000Z",
            updatedBy: "desktop-aabbccdd",
            deleted: true
        )
        remote.sections.stealth.hideReferer = SyncScalarEntry(
            value: true,
            updatedAt: "2026-12-30T10:00:00.000Z",
            updatedBy: "desktop-aabbccdd"
        )

        let outcome = WebDavSyncEngine.computeMerge(
            localSettings: settings,
            remote: remote,
            baseline: nil,
            remoteFingerprint: "https://dav.example.com|/AdGod",
            deviceId: "ios-11223344",
            now: now
        )

        // Tombstone in cloud MUST win over new device initial state!
        XCTAssertEqual(outcome.mergedDocument.sections.allowlist.items["removed-in-cloud.com"]?.deleted, true)
        XCTAssertFalse(outcome.updatedSettings.adBlocker.allowlist.contains("removed-in-cloud.com"))
        // Truly local-only custom item merges into union
        XCTAssertTrue(outcome.updatedSettings.adBlocker.allowlist.contains("only-local.com"))
        // Cloud scalar wins over new device default
        XCTAssertTrue(outcome.updatedSettings.stealth.hideReferer)
    }

    func testBuiltinFilterTombstoneDowngradesAndDoesNotResurrectOnSecondSync() {
        let t1 = Date(timeIntervalSince1970: 1_800_000_000)
        let t2 = Date(timeIntervalSince1970: 1_800_003_600)
        let t3 = Date(timeIntervalSince1970: 1_800_007_200)
        let fp = "https://dav.example.com|/AdGod"

        let local = makeBaseSettings()
        var remote = SyncStateDocument(
            revision: 3,
            updatedAt: "2026-12-31T00:00:00.000Z",
            updatedBy: "desktop-aaaa1111",
            sourceApp: "desktop"
        )
        remote.sections.dnsFilters.items["builtin://starter_dns_filters.txt"] = SyncItemEntry(
            value: CrossPlatformDnsFilter(
                id: "builtin-dns",
                name: "AdGod Built-in DNS Filter",
                url: "builtin://starter_dns_filters.txt",
                enabled: true
            ),
            updatedAt: "2026-12-31T00:00:00.000Z",
            updatedBy: "desktop-aaaa1111",
            deleted: true
        )

        // Sync #1: built-in DNS filter is downgraded to enabled = false (definition preserved)
        let sync1 = WebDavSyncEngine.computeMerge(
            localSettings: local,
            remote: remote,
            baseline: nil,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: t1
        )
        let localBuiltin1 = sync1.updatedSettings.dns.dnsFilters.first(where: { $0.url == "builtin://starter_dns_filters.txt" })
        XCTAssertNotNil(localBuiltin1)
        XCTAssertEqual(localBuiltin1?.enabled, false)
        XCTAssertEqual(sync1.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]?.deleted, true)

        // Sync #2: untouched local settings MUST NOT resurrect the tombstone!
        let sync2 = WebDavSyncEngine.computeMerge(
            localSettings: sync1.updatedSettings,
            remote: sync1.mergedDocument,
            baseline: sync1.nextBaseline,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: t2
        )
        XCTAssertEqual(sync2.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]?.deleted, true)
        XCTAssertFalse(sync2.needsUpload, "Unchanged second sync must skip PUT")

        // Sync #3: user explicitly re-enables the built-in filter -> now it SHOULD resurrect and upload!
        var reenabled = sync2.updatedSettings
        if let idx = reenabled.dns.dnsFilters.firstIndex(where: { $0.url == "builtin://starter_dns_filters.txt" }) {
            reenabled.dns.dnsFilters[idx].enabled = true
        }
        let sync3 = WebDavSyncEngine.computeMerge(
            localSettings: reenabled,
            remote: sync2.mergedDocument,
            baseline: sync2.nextBaseline,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: t3
        )
        XCTAssertEqual(sync3.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]?.deleted, false)
        XCTAssertEqual(sync3.mergedDocument.sections.dnsFilters.items["builtin://starter_dns_filters.txt"]?.value.enabled, true)
        XCTAssertTrue(sync3.needsUpload)
    }

    func testTombstoneGcPrunesEntriesOlderThan90Days() {
        let now = IsoTimestamp.parse("2027-06-01T00:00:00.000Z")!
        var remote = SyncStateDocument(revision: 2, tombstoneRetentionDays: 90)
        remote.sections.allowlist.items["ancient.com"] = SyncItemEntry(
            value: "ancient.com",
            updatedAt: "2027-01-01T00:00:00.000Z", // > 90 days old
            updatedBy: "desktop-1",
            deleted: true
        )
        remote.sections.allowlist.items["recent.com"] = SyncItemEntry(
            value: "recent.com",
            updatedAt: "2027-05-15T00:00:00.000Z", // < 90 days old
            updatedBy: "desktop-1",
            deleted: true
        )

        let outcome = WebDavSyncEngine.computeMerge(
            localSettings: makeBaseSettings(),
            remote: remote,
            baseline: nil,
            remoteFingerprint: "https://dav.example.com|/AdGod",
            deviceId: "ios-11223344",
            now: now
        )
        XCTAssertNil(outcome.mergedDocument.sections.allowlist.items["ancient.com"])
        XCTAssertNotNil(outcome.mergedDocument.sections.allowlist.items["recent.com"])
        XCTAssertEqual(outcome.tombstonesPruned, 1)
    }

    func testUncheckedScopeDoesNotPolluteBaselineAndPreservesRemoteVerbatim() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let fp = "https://dav.example.com|/AdGod"
        var local = makeBaseSettings()
        local.webdav.syncScope.dnsUpstreams = false

        let doqUpstream = DnsUpstream(
            id: "home-doq",
            name: "Home DoQ",
            proto: "doq",
            endpoint: "quic://192.168.1.7:853"
        )
        var remote = SyncStateDocument(revision: 1)
        remote.sections.dnsUpstreams.items[WebDavSyncEngine.dnsUpstreamKey(doqUpstream)] = SyncItemEntry(
            value: doqUpstream,
            updatedAt: "2026-12-31T00:00:00.000Z",
            updatedBy: "android-1",
            deleted: false
        )

        let sync1 = WebDavSyncEngine.computeMerge(
            localSettings: local,
            remote: remote,
            baseline: nil,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: now
        )
        // Remote dnsUpstreams passed through verbatim
        XCTAssertNotNil(sync1.mergedDocument.sections.dnsUpstreams.items["doq|quic://192.168.1.7:853"])
        // Baseline marks dnsUpstreams unsynced (not polluted!)
        XCTAssertFalse(sync1.nextBaseline.syncedScope.dnsUpstreams)
        XCTAssertTrue(sync1.nextBaseline.state.sections.dnsUpstreams.items.isEmpty)
    }

    func testRemoteDoqUpstreamPreservedAcrossMultipleSyncsWhenDnsUpstreamsEnabled() {
        let t1 = Date(timeIntervalSince1970: 1_800_000_000)
        let t2 = Date(timeIntervalSince1970: 1_800_003_600)
        let fp = "https://dav.example.com|/AdGod"

        var local = makeBaseSettings()
        local.webdav.syncScope.dnsUpstreams = true

        let doq = DnsUpstream(id: "home-doq", name: "Home DoQ", proto: "doq", endpoint: "quic://192.168.1.7:853")
        let doh = DnsUpstream(id: "alidns-doh", name: "AliDNS DoH", proto: "doh", endpoint: "https://dns.alidns.com/dns-query", bootstrapIp: "223.5.5.5")
        var remote = SyncStateDocument(revision: 2)
        remote.sections.dnsUpstreams.items[WebDavSyncEngine.dnsUpstreamKey(doq)] = SyncItemEntry(
            value: doq, updatedAt: "2026-12-31T00:00:00.000Z", updatedBy: "android-1", deleted: false
        )
        remote.sections.dnsUpstreams.items[WebDavSyncEngine.dnsUpstreamKey(doh)] = SyncItemEntry(
            value: doh, updatedAt: "2026-12-31T00:00:00.000Z", updatedBy: "android-1", deleted: false
        )

        let sync1 = WebDavSyncEngine.computeMerge(
            localSettings: local,
            remote: remote,
            baseline: nil,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: t1
        )
        // iOS local upstreams skip `doq`, but cloud & baseline retain `doq` alive
        XCTAssertFalse(sync1.updatedSettings.dns.upstreams.contains(where: { $0.proto == "doq" }))
        XCTAssertEqual(sync1.mergedDocument.sections.dnsUpstreams.items["doq|quic://192.168.1.7:853"]?.deleted, false)

        // Sync #2: iOS MUST NOT tombstone remote `doq` upstream!
        let sync2 = WebDavSyncEngine.computeMerge(
            localSettings: sync1.updatedSettings,
            remote: sync1.mergedDocument,
            baseline: sync1.nextBaseline,
            remoteFingerprint: fp,
            deviceId: "ios-11223344",
            now: t2
        )
        XCTAssertEqual(sync2.mergedDocument.sections.dnsUpstreams.items["doq|quic://192.168.1.7:853"]?.deleted, false)
        XCTAssertFalse(sync2.needsUpload)
    }

    func testPerformSyncEncryptionAntiForkPlainMigrationAnd412Retry() async throws {
        let transport = InMemoryWebDavTransport()
        var settings = makeBaseSettings()
        settings.webdav.password = "keep-secret"
        settings.adGodHome.apiToken = "keep-token"
        settings.dns.tunnelEnabled = true

        // 1. Seed encrypted remote file -> client without password MUST fail with needsPassword and NOT create plain fork
        let seedDoc = SyncStateDocument(revision: 4, updatedAt: "2027-01-01T00:00:00.000Z", updatedBy: "desktop-1", sourceApp: "desktop")
        let seedPlain = try JSONEncoder().encode(seedDoc)
        let seedEnc = try WebDavCrypto.encrypt(plaintext: seedPlain, password: "VaultPassword123", iterations: 10_000)
        await transport.setFile(WebDavPaths.encryptedSyncFileName, data: seedEnc, etag: "\"e-enc-1\"")

        let noPwdOutcome = await WebDavSyncEngine.performSync(
            transport: transport,
            settings: settings,
            baseline: nil
        )
        XCTAssertFalse(noPwdOutcome.result.ok)
        XCTAssertTrue(noPwdOutcome.result.needsPassword)
        let plainFork = await transport.getStoredFile(WebDavPaths.plainSyncFileName)
        XCTAssertNil(plainFork, "Must never create a silent plaintext fork!")

        // 2. Plain -> Encrypted migration deletes legacy plain file ONLY after encrypted PUT succeeds
        let transport2 = InMemoryWebDavTransport()
        await transport2.setFile(WebDavPaths.plainSyncFileName, data: seedPlain, etag: "\"e-plain-1\"")
        var encSettings = settings
        encSettings.webdav.encryptionPassword = "MigratePassword!"

        let migrateOutcome = await WebDavSyncEngine.performSync(
            transport: transport2,
            settings: encSettings,
            baseline: nil
        )
        XCTAssertTrue(migrateOutcome.result.ok)
        XCTAssertTrue(migrateOutcome.result.encrypted)
        XCTAssertTrue(migrateOutcome.result.uploaded)
        let storedEnc = await transport2.getStoredFile(WebDavPaths.encryptedSyncFileName)
        let storedPlainAfter = await transport2.getStoredFile(WebDavPaths.plainSyncFileName)
        XCTAssertNotNil(storedEnc)
        XCTAssertNil(storedPlainAfter, "Legacy plaintext sync file should be deleted after encrypted PUT succeeds")

        // 3. HTTP 412 Precondition Failed retries once with re-GET and succeeds
        let transport3 = InMemoryWebDavTransport()
        await transport3.setFile(WebDavPaths.plainSyncFileName, data: seedPlain, etag: "\"e-1\"")
        await transport3.setFailFirstPutWith412(true) { files in
            var concurrent = seedDoc
            concurrent.revision = 5
            concurrent.sections.allowlist.items["concurrent.example.com"] = SyncItemEntry(
                value: "concurrent.example.com",
                updatedAt: "2027-01-01T00:05:00.000Z",
                updatedBy: "android-9",
                deleted: false
            )
            if let encoded = try? JSONEncoder().encode(concurrent) {
                files[WebDavPaths.plainSyncFileName] = (encoded, "\"e-2\"")
            }
        }
        var local412 = settings
        local412.adBlocker.allowlist = ["local-new.example.com"]

        let retryOutcome = await WebDavSyncEngine.performSync(
            transport: transport3,
            settings: local412,
            baseline: nil
        )
        XCTAssertTrue(retryOutcome.result.ok)
        XCTAssertTrue(retryOutcome.updatedSettings.adBlocker.allowlist.contains("concurrent.example.com"))
        XCTAssertTrue(retryOutcome.updatedSettings.adBlocker.allowlist.contains("local-new.example.com"))
        // Local isolation preserved
        XCTAssertEqual(retryOutcome.updatedSettings.webdav.password, "keep-secret")
        XCTAssertEqual(retryOutcome.updatedSettings.adGodHome.apiToken, "keep-token")
        XCTAssertTrue(retryOutcome.updatedSettings.dns.tunnelEnabled)

        // 4. HTTP 501 falls back to unconditional PUT
        let transport4 = InMemoryWebDavTransport()
        await transport4.setFile(WebDavPaths.plainSyncFileName, data: seedPlain, etag: "\"e-1\"")
        await transport4.setFailFirstPutWith501(true)
        let fallbackOutcome = await WebDavSyncEngine.performSync(
            transport: transport4,
            settings: local412,
            baseline: nil
        )
        XCTAssertTrue(fallbackOutcome.result.ok)
        XCTAssertTrue(fallbackOutcome.result.uploaded)
    }
}
