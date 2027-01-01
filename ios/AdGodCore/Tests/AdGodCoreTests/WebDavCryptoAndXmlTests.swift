import AdGodCore
import XCTest

final class WebDavCryptoAndXmlTests: XCTestCase {
    func testPbkdf2HmacSha256MatchesCrossPlatformKnownAnswerVector() throws {
        // Cross-verified against Python hashlib.pbkdf2_hmac('sha256', b'AdGod-Pass-2027!', bytes(range(16)), 10000, 32)
        let salt = Data(0..<16)
        let derived = try WebDavCrypto.deriveKeyPBKDF2(
            password: "AdGod-Pass-2027!",
            salt: salt,
            iterations: 10_000,
            keyLength: 32
        )
        let hex = derived.map { String(format: "%02x", $0) }.joined()
        XCTAssertEqual(hex, "118180bfa650d2f18025de33cf659911971336c861edb5825d51c40754b0b91e")
    }

    func testEncryptDecryptRoundTripWrongPasswordTamperAndIterationBounds() throws {
        let plaintext = Data("{\"schemaVersion\":1,\"sourceApp\":\"ios\"}".utf8)
        let encrypted = try WebDavCrypto.encrypt(
            plaintext: plaintext,
            password: "CorrectHorseBatteryStaple!",
            sourceApp: "ios",
            exportedAt: "2027-01-01T00:00:00Z",
            iterations: 20_000
        )

        XCTAssertTrue(WebDavCrypto.isEncryptedEnvelope(encrypted))

        let decrypted = try WebDavCrypto.decrypt(
            envelopeData: encrypted,
            password: "CorrectHorseBatteryStaple!"
        )
        XCTAssertEqual(decrypted, plaintext)

        // Wrong password must fail
        XCTAssertThrowsError(try WebDavCrypto.decrypt(envelopeData: encrypted, password: "WrongPassword")) { err in
            XCTAssertTrue((err as? WebDavError)?.isPasswordError == true)
        }

        // Tampered ciphertext must fail GCM authentication
        var env = try JSONDecoder().decode(EncryptedBackupEnvelope.self, from: encrypted)
        var rawCt = try XCTUnwrap(Data(base64Encoded: env.ciphertext))
        rawCt[0] ^= 0xFF
        env = EncryptedBackupEnvelope(
            format: env.format,
            version: env.version,
            sourceApp: env.sourceApp,
            exportedAt: env.exportedAt,
            kdf: env.kdf,
            iterations: env.iterations,
            cipher: env.cipher,
            salt: env.salt,
            nonce: env.nonce,
            aad: env.aad,
            ciphertext: rawCt.base64EncodedString()
        )
        let tamperedData = try JSONEncoder().encode(env)
        XCTAssertThrowsError(try WebDavCrypto.decrypt(envelopeData: tamperedData, password: "CorrectHorseBatteryStaple!"))

        // Out-of-range iterations (< 10_000 or > 2_000_000) rejected
        let lowIterEnv = EncryptedBackupEnvelope(
            iterations: 5_000,
            salt: env.salt,
            nonce: env.nonce,
            ciphertext: env.ciphertext
        )
        XCTAssertThrowsError(try WebDavCrypto.decrypt(
            envelopeData: try JSONEncoder().encode(lowIterEnv),
            password: "CorrectHorseBatteryStaple!"
        ))

        let highIterEnv = EncryptedBackupEnvelope(
            iterations: 3_000_000,
            salt: env.salt,
            nonce: env.nonce,
            ciphertext: env.ciphertext
        )
        XCTAssertThrowsError(try WebDavCrypto.decrypt(
            envelopeData: try JSONEncoder().encode(highIterEnv),
            password: "CorrectHorseBatteryStaple!"
        ))
    }

    func testXmlParserHandlesNamespaces404PropstatTraversalAndExcludesSyncFiles() throws {
        let xml = """
        <?xml version="1.0" encoding="utf-8"?>
        <d:multistatus xmlns:d="DAV:" xmlns:D="DAV:">
          <d:response>
            <d:href>/AdGod/</d:href>
            <d:propstat>
              <d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop>
              <d:status>HTTP/1.1 200 OK</d:status>
            </d:propstat>
          </d:response>
          <D:RESPONSE>
            <D:HREF>/AdGod/adgod-backup-ios-20270101-120000.adgod.enc.json</D:HREF>
            <D:PROPSTAT>
              <D:PROP>
                <D:GETCONTENTLENGTH>2048</D:GETCONTENTLENGTH>
                <D:GETLASTMODIFIED>Fri, 01 Jan 2027 12:00:00 GMT</D:GETLASTMODIFIED>
              </D:PROP>
              <D:STATUS>HTTP/1.1 200 OK</D:STATUS>
            </D:PROPSTAT>
            <D:PROPSTAT>
              <D:PROP>
                <D:GETCONTENTLENGTH>999999</D:GETCONTENTLENGTH>
              </D:PROP>
              <D:STATUS>HTTP/1.1 404 Not Found</D:STATUS>
            </D:PROPSTAT>
          </D:RESPONSE>
          <response>
            <href>/AdGod/adgod-backup-desktop-20261231-230000.json</href>
            <propstat>
              <prop><getcontentlength>1024</getcontentlength></prop>
              <status>HTTP/1.1 200 OK</status>
            </propstat>
          </response>
          <d:response>
            <d:href>/AdGod/adgod-sync-state.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>512</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>/AdGod/adgod-sync-state.adgod.enc.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>512</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>/AdGod/..%2Fadgod-backup-ios-20270101-130000.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>512</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
          <d:response>
            <d:href>https://dav.example.com/AdGod/..%2Fadgod-backup-ios-20270101-140000.json</d:href>
            <d:propstat><d:prop><d:getcontentlength>512</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
          </d:response>
        </d:multistatus>
        """

        let entries = try WebDavXmlParser.parseBackupEntries(xmlData: Data(xml.utf8), remoteDir: "/AdGod")
        XCTAssertEqual(entries.count, 2)
        XCTAssertEqual(entries[0].fileName, "adgod-backup-ios-20270101-120000.adgod.enc.json")
        XCTAssertEqual(entries[0].sourceApp, "ios")
        XCTAssertTrue(entries[0].encrypted)
        XCTAssertEqual(entries[0].sizeBytes, 2048) // 404 propstat 999999 was ignored!
        XCTAssertEqual(entries[1].fileName, "adgod-backup-desktop-20261231-230000.json")
        XCTAssertFalse(entries[1].encrypted)
    }

    func testRemoteDirAndPathTraversalValidation() {
        XCTAssertThrowsError(try WebDavPaths.normalizeRemoteDir("/AdGod/../secret"))
        XCTAssertThrowsError(try WebDavPaths.normalizeRemoteDir("\\AdGod"))
        XCTAssertEqual(try? WebDavPaths.normalizeRemoteDir("AdGod/Backups/"), "/AdGod/Backups")
        XCTAssertEqual(try? WebDavPaths.normalizeRemoteDir("/"), "/")
        XCTAssertNil(WebDavPaths.parseBackupFileName("adgod-sync-state.json"))
        XCTAssertNil(WebDavPaths.parseBackupFileName("adgod-sync-state.adgod.enc.json"))
        XCTAssertNotNil(WebDavPaths.parseBackupFileName("adgod-backup-macos-20270101-010203.json"))
    }
}
