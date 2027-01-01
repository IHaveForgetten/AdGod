import AdGodCore
import XCTest

final class DnsFilterEngineTests: XCTestCase {
    func testBuiltinStarterDnsAndThreatsRulesWork() {
        let engine = DnsFilterEngine()
        engine.configure(settings: AppSettings.makeDefault())

        XCTAssertGreaterThan(engine.totalRulesLoaded, 100)

        let adRes = engine.evaluate(domain: "pagead2.googlesyndication.com")
        XCTAssertTrue(adRes.isBlocked)

        let subRes = engine.evaluate(domain: "sub.doubleclick.net")
        XCTAssertTrue(subRes.isBlocked)

        let threatRes = engine.evaluate(domain: "test-malware.adgod.local")
        XCTAssertEqual(threatRes.action, .blockedThreat)

        let cleanRes = engine.evaluate(domain: "www.apple.com")
        XCTAssertFalse(cleanRes.isBlocked)
    }

    func testAntiOverblockingSkipsPathCosmeticAndHttpOnlyModifiers() {
        let engine = DnsFilterEngine()
        engine.addRules(from: """
        ! Path rules MUST NOT block the entire domain in DNS mode
        ||connect.facebook.net/signals/*
        ||is.snssdk.com/api/ad/*
        /ads/banner^
        ! HTTP-only modifiers MUST NOT overblock at DNS level
        ||example.com^$third-party
        ||cdn.example.org^$script
        ||api.example.net^$domain=news.com
        ||bad.example.info^$badfilter
        ! Cosmetic and HTML rules skipped
        example.edu##.ad-banner
        example.edu$$script[data-ad]
        ! Hosts localhost skipped
        127.0.0.1 localhost
        0.0.0.0 real-ad.example.com
        """)

        XCTAssertFalse(engine.evaluate(domain: "connect.facebook.net").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "is.snssdk.com").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "example.com").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "cdn.example.org").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "api.example.net").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "bad.example.info").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "example.edu").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "localhost").isBlocked)

        XCTAssertTrue(engine.evaluate(domain: "real-ad.example.com").isBlocked)
    }

    func testPrecedenceImportantAndRegexRules() {
        let engine = DnsFilterEngine()
        engine.addRules(from: """
        ||ads.example.com^
        @@||ok.ads.example.com^
        ||force.ok.ads.example.com^$important
        @@||super.force.ok.ads.example.com^$important
        /^ad[0-9]+\\.tracker\\.test$/
        """)

        XCTAssertTrue(engine.evaluate(domain: "ads.example.com").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "ok.ads.example.com").isBlocked)
        XCTAssertTrue(engine.evaluate(domain: "force.ok.ads.example.com").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "super.force.ok.ads.example.com").isBlocked)
        XCTAssertTrue(engine.evaluate(domain: "ad42.tracker.test").isBlocked)
        XCTAssertFalse(engine.evaluate(domain: "blog.tracker.test").isBlocked)
    }
}
