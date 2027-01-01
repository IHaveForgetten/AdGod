import AdGodCore
import XCTest

final class CrossPlatformConfigTests: XCTestCase {
    func testExportExcludesSensitiveCredentials() throws {
        var settings = AppSettings.makeDefault()
        settings.webdav.enabled = true
        settings.webdav.serverUrl = "https://dav.example.com"
        settings.webdav.username = "alice"
        settings.webdav.password = "super-secret-dav-password"
        settings.webdav.encryptionPassword = "super-secret-enc-password"
        settings.webdav.syncDeviceId = "ios-deadbeef"
        settings.adGodHome.apiToken = "home-secret-api-token"

        let exported = CrossPlatformConfigV1.export(from: settings, exportedAt: "2027-01-01T00:00:00Z")
        XCTAssertEqual(exported.schemaVersion, 1)
        XCTAssertEqual(exported.sourceApp, "ios")

        let data = try exported.encodePrettyJson()
        let jsonString = try XCTUnwrap(String(data: data, encoding: .utf8))

        XCTAssertFalse(jsonString.contains("super-secret-dav-password"))
        XCTAssertFalse(jsonString.contains("super-secret-enc-password"))
        XCTAssertFalse(jsonString.contains("home-secret-api-token"))
        XCTAssertFalse(jsonString.contains("ios-deadbeef"))
    }

    func testDecodeCrossPlatformWithUnknownSectionsAndRestoreIsolation() throws {
        let json = """
        {
          "schemaVersion": 1,
          "exportedAt": "2026-12-26T12:00:00Z",
          "sourceApp": "desktop",
          "subscriptions": [
            {
              "id": "custom-sub",
              "name": "Custom Ad List",
              "url": "https://example.com/list.txt",
              "category": "ads",
              "enabled": true
            }
          ],
          "userRules": [
            {
              "id": "r1",
              "rule": "||ads.example.com^",
              "enabled": true,
              "comment": "test"
            }
          ],
          "allowlist": ["Bank.Example.com"],
          "allowlistInverted": false,
          "dns": {
            "upstreams": [
              {
                "id": "doq-only",
                "name": "DoQ Upstream",
                "protocol": "doq",
                "endpoint": "quic://dns.example.com:853"
              },
              {
                "id": "doh-1",
                "name": "AliDNS",
                "protocol": "doh",
                "endpoint": "https://dns.alidns.com/dns-query",
                "bootstrapIp": "223.5.5.5"
              }
            ],
            "dnsFilters": [
              {
                "id": "custom-dns",
                "name": "Custom DNS",
                "url": "https://example.com/dns.txt",
                "enabled": true
              }
            ],
            "dnsUserRules": ["||telemetry.example.com^"]
          },
          "stealth": {
            "enabled": true,
            "blockTrackers": true,
            "stripTrackingParams": false,
            "sendDnt": true,
            "hideReferer": true,
            "blockWebrtc": true
          },
          "desktop": { "proxyPort": 18080 },
          "home": { "dnsPort": 53 }
        }
        """

        let decoded = try CrossPlatformConfigV1.decode(from: Data(json.utf8))
        XCTAssertEqual(decoded.sourceApp, "desktop")
        XCTAssertEqual(decoded.userRules.count, 1)

        var current = AppSettings.makeDefault()
        current.webdav.password = "keep-my-webdav"
        current.adGodHome.apiToken = "keep-my-home-token"
        current.dns.tunnelEnabled = true
        current.dns.systemDnsProfileEnabled = true

        let restored = decoded.apply(to: current)
        XCTAssertEqual(restored.webdav.password, "keep-my-webdav")
        XCTAssertEqual(restored.adGodHome.apiToken, "keep-my-home-token")
        XCTAssertTrue(restored.dns.tunnelEnabled)
        XCTAssertTrue(restored.dns.systemDnsProfileEnabled)

        XCTAssertEqual(restored.adBlocker.allowlist, ["bank.example.com"])
        XCTAssertEqual(restored.dns.upstreams.map(\.proto), ["doh"])
        XCTAssertEqual(restored.dns.dnsUserRules, ["||telemetry.example.com^"])
        XCTAssertTrue(restored.stealth.hideReferer)

        // Builtin filters missing from import are preserved as disabled rather than deleted
        let builtinDns = restored.dns.dnsFilters.first(where: { $0.url == "builtin://starter_dns_filters.txt" })
        XCTAssertNotNil(builtinDns)
        XCTAssertEqual(builtinDns?.enabled, false)
    }

    func testUnsupportedSchemaVersionThrows() {
        let json = #"{"schemaVersion": 99, "sourceApp": "desktop"}"#
        XCTAssertThrowsError(try CrossPlatformConfigV1.decode(from: Data(json.utf8))) { error in
            XCTAssertEqual(error as? CrossPlatformConfigError, .unsupportedSchemaVersion(99))
        }
    }

    func testLegacyMinimalAppSettingsDecodesWithSafeDefaults() throws {
        let minimal = Data("{}".utf8)
        let decoded = try JSONDecoder().decode(AppSettings.self, from: minimal)
        XCTAssertTrue(decoded.general.protectionEnabled)
        XCTAssertEqual(decoded.webdav.remoteDir, "/AdGod")
        XCTAssertEqual(decoded.webdav.syncIntervalMinutes, 15)
        XCTAssertFalse(decoded.webdav.syncScope.dnsUpstreams)
        XCTAssertTrue(decoded.webdav.syncScope.subscriptions)
    }
}
