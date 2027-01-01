import AdGodCore
import XCTest

final class AdGodHomeImportTests: XCTestCase {
    func testDeepLinkParseAndDoqAutoDowngrade() throws {
        let uri = "adgod://home?v=1&host=192.168.1.7&api=http%3A%2F%2F192.168.1.7%3A3000&proto=doq&doh=https%3A%2F%2F192.168.1.7%3A8443%2Fdns-query&dot=tls%3A%2F%2F192.168.1.7%3A853&doq=quic%3A%2F%2F192.168.1.7%3A853&udp=192.168.1.7%3A53&cid=iphone-main&name=Home%20NAS&insecure=1&token=ag_1234567890abcdef&sync=1"

        let profile = try AdGodHomeImportParser.parseDeepLink(uri)
        XCTAssertEqual(profile.name, "Home NAS")
        XCTAssertEqual(profile.host, "192.168.1.7")
        XCTAssertEqual(profile.requestedProtocol, "doq")
        XCTAssertEqual(profile.effectiveProtocol, "doh")
        XCTAssertTrue(profile.protocolDowngraded)
        XCTAssertNotNil(profile.downgradeMessage)
        XCTAssertEqual(profile.effectiveDohUrl, "https://192.168.1.7:8443/dns-query/iphone-main")
        XCTAssertTrue(profile.allowInsecureTls)
        XCTAssertTrue(profile.syncConfig)
        XCTAssertTrue(profile.hasApiToken)
        XCTAssertEqual(profile.maskedApiToken, "ag_1••••cdef")
    }

    func testDoqDowngradeOrderDohToDotToUdp() throws {
        let dotOnly = "adgod://home?v=1&host=192.168.1.7&proto=doq&dot=tls://192.168.1.7:853&udp=5353"
        let pDot = try AdGodHomeImportParser.parseDeepLink(dotOnly)
        XCTAssertEqual(pDot.effectiveProtocol, "dot")
        XCTAssertTrue(pDot.protocolDowngraded)
        XCTAssertEqual(pDot.udpEndpoint, "192.168.1.7:5353")

        let udpOnly = "adgod://home?v=1&host=192.168.1.7&proto=doq&udp=5353"
        let pUdp = try AdGodHomeImportParser.parseDeepLink(udpOnly)
        XCTAssertEqual(pUdp.effectiveProtocol, "udp")
        XCTAssertTrue(pUdp.protocolDowngraded)
        XCTAssertEqual(pUdp.effectiveEndpoint, "192.168.1.7:5353")
    }

    func testDohClientIdDoesNotDuplicate() {
        let once = AdGodHomeImportParser.buildEffectiveDohUrl(
            baseDoh: "https://192.168.1.7:8443/dns-query",
            clientId: "ios-phone"
        )
        XCTAssertEqual(once, "https://192.168.1.7:8443/dns-query/ios-phone")

        let twice = AdGodHomeImportParser.buildEffectiveDohUrl(
            baseDoh: once,
            clientId: "ios-phone"
        )
        XCTAssertEqual(twice, "https://192.168.1.7:8443/dns-query/ios-phone")
    }

    func testSecurityWhitelistRejectsMaliciousSchemesVersionAndClientId() {
        XCTAssertThrowsError(try AdGodHomeImportParser.parseDeepLink("adgod://home?v=2&host=192.168.1.7")) { err in
            XCTAssertEqual(err as? AdGodHomeImportError, .unsupportedVersion(2))
        }
        XCTAssertThrowsError(try AdGodHomeImportParser.parseDeepLink("adgod://home?v=1&api=javascript:alert(1)"))
        XCTAssertThrowsError(try AdGodHomeImportParser.parseDeepLink("adgod://home?v=1&doh=file:///etc/passwd"))
        XCTAssertThrowsError(try AdGodHomeImportParser.parseDeepLink("adgod://home?v=1&host=192.168.1.7&cid=bad/cid!"))
    }

    func testOfflineJsonAutoDetectionBetweenHomeProfileAndSchemaV1() throws {
        let homeJson = """
        {
          "profileVersion": 1,
          "type": "adgod-home-connect",
          "name": "Router AdGod Home",
          "host": "192.168.50.1",
          "apiUrl": "http://192.168.50.1:3000",
          "preferredProtocol": "doh",
          "dnsAddresses": {
            "udp": "udp://192.168.50.1:5353",
            "doh": "https://192.168.50.1:8443/dns-query",
            "dot": "tls://192.168.50.1:853"
          },
          "clientId": "ipad-pro",
          "allowInsecureTls": true
        }
        """
        let doc = try AdGodHomeImportParser.parseJsonDocument(Data(homeJson.utf8))
        guard case .homeProfile(let profile) = doc else {
            return XCTFail("Expected homeProfile")
        }
        XCTAssertEqual(profile.effectiveDohUrl, "https://192.168.50.1:8443/dns-query/ipad-pro")

        let schemaV1 = try CrossPlatformConfigV1.export(from: AppSettings.makeDefault()).encodePrettyJson()
        let doc2 = try AdGodHomeImportParser.parseJsonDocument(schemaV1)
        guard case .crossPlatformConfig(let cfg) = doc2 else {
            return XCTFail("Expected crossPlatformConfig")
        }
        XCTAssertEqual(cfg.schemaVersion, 1)
    }
}
