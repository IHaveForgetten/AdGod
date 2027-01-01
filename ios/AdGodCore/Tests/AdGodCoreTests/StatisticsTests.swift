import AdGodCore
import XCTest

final class StatisticsTests: XCTestCase {
    func testZeroFilledTimelinesAndReconciliationInvariants() {
        var snapshot = StatsStorageSnapshot()
        let baseDate = Date(timeIntervalSince1970: 1_800_000_000)

        // Empty `all` range must return []
        let emptyAll = snapshot.buildBundle(range: .all, now: baseDate)
        XCTAssertTrue(emptyAll.timeline.isEmpty)
        XCTAssertEqual(emptyAll.overview.totalRequests, 0)

        // Record diverse events + an empty-domain event (which MUST NOT enter domainStats)
        snapshot.record(domain: "doubleclick.net", action: .blockedAd, bytesSaved: 4096, at: baseDate)
        snapshot.record(domain: "google-analytics.com", action: .blockedTracker, bytesSaved: 2048, at: baseDate)
        snapshot.record(domain: "test-malware.adgod.local", action: .blockedThreat, bytesSaved: 1024, at: baseDate)
        snapshot.record(domain: "dns-blocked.adgod.local", action: .blockedDns, bytesSaved: 512, at: baseDate)
        snapshot.record(domain: "apple.com", action: .allowed, bytesSaved: 0, at: baseDate)
        snapshot.record(domain: "   ", action: .blockedDns, bytesSaved: 128, at: baseDate)

        XCTAssertNil(snapshot.domainStats[""])
        XCTAssertEqual(snapshot.domainStats.count, 5)

        let b24 = snapshot.buildBundle(range: .h24, now: baseDate)
        let b7 = snapshot.buildBundle(range: .d7, now: baseDate)
        let b30 = snapshot.buildBundle(range: .d30, now: baseDate)
        let bAll = snapshot.buildBundle(range: .all, now: baseDate)

        XCTAssertEqual(b24.timeline.count, 24)
        XCTAssertEqual(b7.timeline.count, 7)
        XCTAssertEqual(b30.timeline.count, 30)
        XCTAssertEqual(bAll.timeline.count, 1)

        for bundle in [b24, b7, b30, bAll] {
            let sumReq = bundle.timeline.reduce(Int64(0)) { $0 + $1.totalRequests }
            let sumAds = bundle.timeline.reduce(Int64(0)) { $0 + $1.adsBlocked }
            let sumTrack = bundle.timeline.reduce(Int64(0)) { $0 + $1.trackersBlocked }
            let sumThreat = bundle.timeline.reduce(Int64(0)) { $0 + $1.threatsBlocked }
            let sumDns = bundle.timeline.reduce(Int64(0)) { $0 + $1.dnsBlocked }
            let sumBytes = bundle.timeline.reduce(Int64(0)) { $0 + $1.bytesSaved }

            XCTAssertEqual(sumReq, bundle.overview.totalRequests)
            XCTAssertEqual(sumAds, bundle.overview.adsBlocked)
            XCTAssertEqual(sumTrack, bundle.overview.trackersBlocked)
            XCTAssertEqual(sumThreat, bundle.overview.threatsBlocked)
            XCTAssertEqual(sumDns, bundle.overview.dnsBlocked)
            XCTAssertEqual(sumBytes, bundle.overview.bytesSaved)
            XCTAssertEqual(
                bundle.overview.totalBlocked,
                bundle.overview.adsBlocked + bundle.overview.trackersBlocked + bundle.overview.threatsBlocked + bundle.overview.dnsBlocked
            )
            XCTAssertLessThanOrEqual(bundle.overview.blockRatePercent, 100.0)
            XCTAssertGreaterThanOrEqual(bundle.overview.blockRatePercent, 0.0)
        }
    }

    func testCompanyDbLookupMatchesKnownVendors() {
        let g = CompanyDb.lookup(domain: "pagead2.googlesyndication.com.")
        XCTAssertEqual(g.name, "Google")
        XCTAssertEqual(g.category, "Advertising")

        let b = CompanyDb.lookup(domain: "hm.baidu.com")
        XCTAssertEqual(b.name, "Baidu")
        XCTAssertEqual(b.category, "Analytics")

        let unknown = CompanyDb.lookup(domain: "my-private-blog.example")
        XCTAssertEqual(unknown.name, "Other / Direct")
    }
}
