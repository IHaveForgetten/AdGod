import CommonCrypto
import CryptoKit
import Foundation

public struct EncryptedBackupEnvelope: Codable, Equatable, Sendable {
    public let format: String
    public let version: Int
    public let sourceApp: String
    public let exportedAt: String
    public let kdf: String
    public let iterations: Int
    public let cipher: String
    public let salt: String
    public let nonce: String
    public let aad: String
    public let ciphertext: String

    public init(
        format: String = WebDavCrypto.envelopeFormat,
        version: Int = WebDavCrypto.envelopeVersion,
        sourceApp: String = AdGodConstants.sourceApp,
        exportedAt: String = IsoTimestamp.nowUtcSeconds(),
        kdf: String = WebDavCrypto.kdfName,
        iterations: Int = WebDavCrypto.defaultIterations,
        cipher: String = WebDavCrypto.cipherName,
        salt: String,
        nonce: String,
        aad: String = WebDavCrypto.aadString,
        ciphertext: String
    ) {
        self.format = format
        self.version = version
        self.sourceApp = sourceApp
        self.exportedAt = exportedAt
        self.kdf = kdf
        self.iterations = iterations
        self.cipher = cipher
        self.salt = salt
        self.nonce = nonce
        self.aad = aad
        self.ciphertext = ciphertext
    }
}

/// Cross-platform binary-compatible encryption/decryption for PROTOCOL §10.3 and §11.2.
/// Uses Apple CommonCrypto (`PBKDF2-HMAC-SHA256`, 200,000 iterations, 16-byte salt, 32-byte key)
/// and Apple CryptoKit (`AES-256-GCM`, 12-byte nonce, AAD `"adgod-backup-v1"`, `ciphertext || 16B tag`).
public enum WebDavCrypto {
    public static let envelopeFormat = "adgod-encrypted-backup"
    public static let envelopeVersion = 1
    public static let kdfName = "PBKDF2-HMAC-SHA256"
    public static let cipherName = "AES-256-GCM"
    public static let aadString = "adgod-backup-v1"
    public static let defaultIterations = 200_000
    public static let minIterations = 10_000
    public static let maxIterations = 2_000_000
    public static let saltLength = 16
    public static let nonceLength = 12
    public static let keyLength = 32
    public static let gcmTagLength = 16

    public static func randomBytes(count: Int) -> Data {
        var rng = SystemRandomNumberGenerator()
        var bytes = [UInt8](repeating: 0, count: count)
        for i in 0..<count {
            bytes[i] = UInt8.random(in: 0...255, using: &rng)
        }
        return Data(bytes)
    }

    /// Derives a 32-byte key using CommonCrypto PBKDF2-HMAC-SHA256.
    public static func deriveKeyPBKDF2(
        password: String,
        salt: Data,
        iterations: Int = defaultIterations,
        keyLength: Int = keyLength
    ) throws -> Data {
        guard !password.isEmpty else {
            throw WebDavError.passwordRequired("Encryption password must not be empty")
        }
        guard !salt.isEmpty else {
            throw WebDavError.decryptionFailed("Salt must not be empty")
        }
        guard iterations >= minIterations && iterations <= maxIterations else {
            throw WebDavError.decryptionFailed("PBKDF2 iterations \(iterations) out of allowed range [\(minIterations), \(maxIterations)]")
        }

        let passwordCChars: [CChar] = password.utf8.map { CChar(bitPattern: $0) }
        let saltBytes = [UInt8](salt)
        var derived = [UInt8](repeating: 0, count: keyLength)

        let status: Int32 = passwordCChars.withUnsafeBufferPointer { pwdPtr in
            saltBytes.withUnsafeBufferPointer { saltPtr in
                derived.withUnsafeMutableBufferPointer { outPtr in
                    CCKeyDerivationPBKDF(
                        CCPBKDFAlgorithm(kCCPBKDF2),
                        pwdPtr.baseAddress,
                        passwordCChars.count,
                        saltPtr.baseAddress,
                        saltBytes.count,
                        CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256),
                        UInt32(iterations),
                        outPtr.baseAddress,
                        keyLength
                    )
                }
            }
        }

        guard status == Int32(kCCSuccess) else {
            throw WebDavError.encryptionFailed("CCKeyDerivationPBKDF failed with status \(status)")
        }
        return Data(derived)
    }

    /// Encrypts plaintext JSON bytes into an `EncryptedBackupEnvelope` JSON payload.
    public static func encrypt(
        plaintext: Data,
        password: String,
        sourceApp: String = AdGodConstants.sourceApp,
        exportedAt: String = IsoTimestamp.nowUtcSeconds(),
        salt: Data? = nil,
        nonce: Data? = nil,
        iterations: Int = defaultIterations
    ) throws -> Data {
        let saltData = salt ?? randomBytes(count: saltLength)
        let nonceData = nonce ?? randomBytes(count: nonceLength)
        guard saltData.count == saltLength else {
            throw WebDavError.encryptionFailed("Salt must be \(saltLength) bytes")
        }
        guard nonceData.count == nonceLength else {
            throw WebDavError.encryptionFailed("Nonce must be \(nonceLength) bytes")
        }

        let keyData = try deriveKeyPBKDF2(password: password, salt: saltData, iterations: iterations)
        let symmetricKey = SymmetricKey(data: keyData)
        let aadData = Data(aadString.utf8)

        let sealed: AES.GCM.SealedBox
        do {
            let gcmNonce = try AES.GCM.Nonce(data: nonceData)
            sealed = try AES.GCM.seal(plaintext, using: symmetricKey, nonce: gcmNonce, authenticating: aadData)
        } catch {
            throw WebDavError.encryptionFailed(error.localizedDescription)
        }

        // PROTOCOL §10.3: ciphertext field is Base64(ciphertext || 16-byte GCM tag)
        var ctAndTag = Data()
        ctAndTag.reserveCapacity(sealed.ciphertext.count + sealed.tag.count)
        ctAndTag.append(sealed.ciphertext)
        ctAndTag.append(sealed.tag)

        let envelope = EncryptedBackupEnvelope(
            format: envelopeFormat,
            version: envelopeVersion,
            sourceApp: sourceApp,
            exportedAt: exportedAt,
            kdf: kdfName,
            iterations: iterations,
            cipher: cipherName,
            salt: saltData.base64EncodedString(),
            nonce: nonceData.base64EncodedString(),
            aad: aadString,
            ciphertext: ctAndTag.base64EncodedString()
        )

        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
        return try encoder.encode(envelope)
    }

    /// Decrypts an `EncryptedBackupEnvelope` JSON payload and verifies GCM authentication tag + AAD.
    public static func decrypt(envelopeData: Data, password: String) throws -> Data {
        guard !password.isEmpty else {
            throw WebDavError.passwordRequired("Encryption password is required to decrypt this file")
        }

        let envelope: EncryptedBackupEnvelope
        do {
            envelope = try JSONDecoder().decode(EncryptedBackupEnvelope.self, from: envelopeData)
        } catch {
            throw WebDavError.decryptionFailed("Malformed encrypted envelope JSON")
        }

        guard envelope.format == envelopeFormat else {
            throw WebDavError.decryptionFailed("Unexpected format: \(envelope.format)")
        }
        guard envelope.version == envelopeVersion else {
            throw WebDavError.decryptionFailed("Unsupported envelope version: \(envelope.version)")
        }
        guard envelope.kdf == kdfName else {
            throw WebDavError.decryptionFailed("Unsupported KDF: \(envelope.kdf)")
        }
        guard envelope.cipher == cipherName else {
            throw WebDavError.decryptionFailed("Unsupported cipher: \(envelope.cipher)")
        }
        guard envelope.aad == aadString else {
            throw WebDavError.decryptionFailed("Unexpected AAD: \(envelope.aad)")
        }
        guard envelope.iterations >= minIterations && envelope.iterations <= maxIterations else {
            throw WebDavError.decryptionFailed("Iterations \(envelope.iterations) out of allowed bounds")
        }

        guard let saltData = Data(base64Encoded: envelope.salt), saltData.count == saltLength else {
            throw WebDavError.decryptionFailed("Invalid base64 salt")
        }
        guard let nonceData = Data(base64Encoded: envelope.nonce), nonceData.count == nonceLength else {
            throw WebDavError.decryptionFailed("Invalid base64 nonce")
        }
        guard let ctAndTag = Data(base64Encoded: envelope.ciphertext), ctAndTag.count >= gcmTagLength else {
            throw WebDavError.decryptionFailed("Invalid base64 ciphertext")
        }

        let keyData = try deriveKeyPBKDF2(password: password, salt: saltData, iterations: envelope.iterations)
        let symmetricKey = SymmetricKey(data: keyData)
        let aadData = Data(envelope.aad.utf8)

        let splitIndex = ctAndTag.count - gcmTagLength
        let ciphertext = ctAndTag.prefix(splitIndex)
        let tag = ctAndTag.suffix(gcmTagLength)

        do {
            let gcmNonce = try AES.GCM.Nonce(data: nonceData)
            let box = try AES.GCM.SealedBox(nonce: gcmNonce, ciphertext: ciphertext, tag: tag)
            return try AES.GCM.open(box, using: symmetricKey, authenticating: aadData)
        } catch {
            throw WebDavError.decryptionFailed("Authentication tag verification failed or wrong password")
        }
    }

    public static func isEncryptedEnvelope(_ data: Data) -> Bool {
        guard let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let fmt = obj["format"] as? String
        else {
            return false
        }
        return fmt == envelopeFormat
    }
}
