import AdGodCore
import XCTest

final class ContentBlockerConverterTests: XCTestCase {
    func testBuiltinStarterFiltersCompileToValidSafariJson() {
        let settings = AppSettings.makeDefault()
        let result = ContentBlockerConverter.compile(settings: settings)

        XCTAssertGreaterThan(result.rules.count, 50)
        let errors = ContentBlockerConverter.validateBlockerJson(result.jsonData)
        XCTAssertTrue(errors.isEmpty, "Safari Content Blocker JSON validation errors: \(errors)")
    }

    func testNetworkCosmeticExceptionAndAllowlistRules() {
        let lines = [
            "! Comment line",
            "||ads.example.com^",
            "||tracker.example.org^$third-party,script",
            "@@||allowed.ads.example.com^",
            "##.ad-banner",
            "news.example.com##.promo-box",
            "news.example.com#@#.ad-banner",
            "example.com##div:has-text(Sponsored)",
            "example.com$$script[data-ad]",
        ]

        let result = ContentBlockerConverter.compile(
            ruleLines: lines,
            allowlist: ["bank.example.com"],
            allowlistInverted: false
        )

        let errors = ContentBlockerConverter.validateBlockerJson(result.jsonData)
        XCTAssertTrue(errors.isEmpty, "Validation errors: \(errors)")

        // Last rule must be the site allowlist ignore-previous-rules with if-domain
        let lastRule = result.rules.last
        XCTAssertEqual(lastRule?.action.type, "ignore-previous-rules")
        XCTAssertEqual(lastRule?.trigger.ifDomain, ["*bank.example.com"])
        XCTAssertNil(lastRule?.trigger.unlessDomain)

        // Cosmetic exception attaches unless-domain to global .ad-banner rule
        let bannerRule = result.rules.first(where: { $0.action.selector == ".ad-banner" })
        XCTAssertEqual(bannerRule?.action.type, "css-display-none")
        XCTAssertEqual(bannerRule?.trigger.unlessDomain, ["*news.example.com"])
        XCTAssertNil(bannerRule?.trigger.ifDomain)

        // Procedural :has-text and $$ HTML rule are skipped safely
        XCTAssertFalse(result.rules.contains(where: { ($0.action.selector ?? "").contains(":has-text") }))
    }

    func testInvertedAllowlistGeneratesUnlessDomainAndEmptyInvertedReturnsNoop() {
        let nonEmpty = ContentBlockerConverter.compile(
            ruleLines: ["||ads.example.com^"],
            allowlist: ["target.example.com"],
            allowlistInverted: true
        )
        XCTAssertTrue(ContentBlockerConverter.validateBlockerJson(nonEmpty.jsonData).isEmpty)
        XCTAssertEqual(nonEmpty.rules.last?.action.type, "ignore-previous-rules")
        XCTAssertEqual(nonEmpty.rules.last?.trigger.unlessDomain, ["*target.example.com"])
        XCTAssertNil(nonEmpty.rules.last?.trigger.ifDomain)

        let emptyInverted = ContentBlockerConverter.compile(
            ruleLines: ["||ads.example.com^"],
            allowlist: [],
            allowlistInverted: true
        )
        XCTAssertEqual(emptyInverted.rules, [ContentBlockerConverter.fallbackNoopRule])
    }

    func testMaxRulesTruncationStillPreservesAllowlistAndValidJson() {
        let lines = (0..<100).map { "||ad\($0).example.com^" }
        let result = ContentBlockerConverter.compile(
            ruleLines: lines,
            allowlist: ["keep.example.com"],
            allowlistInverted: false,
            maxRules: 10
        )
        XCTAssertLessThanOrEqual(result.rules.count, 10)
        XCTAssertGreaterThan(result.truncatedCount, 0)
        XCTAssertEqual(result.rules.last?.trigger.ifDomain, ["*keep.example.com"])
        XCTAssertTrue(ContentBlockerConverter.validateBlockerJson(result.jsonData).isEmpty)
    }

    func testMutualExclusionIfDomainAndUnlessDomainNeverCoexist() {
        let lines = [
            "||ads.example.com^$domain=news.com|~sub.news.com",
            "||onlyneg.example.com^$domain=~good.com",
        ]
        let result = ContentBlockerConverter.compile(ruleLines: lines)
        XCTAssertTrue(ContentBlockerConverter.validateBlockerJson(result.jsonData).isEmpty)
        for rule in result.rules {
            XCTAssertFalse(rule.trigger.ifDomain != nil && rule.trigger.unlessDomain != nil)
        }
    }
}
