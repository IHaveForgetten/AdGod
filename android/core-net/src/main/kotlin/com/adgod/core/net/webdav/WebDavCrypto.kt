package com.adgod.core.net.webdav

import com.adgod.core.model.WebDavPaths
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.security.SecureRandom
import java.time.Instant
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

@Serializable
data class EncryptedBackupEnvelope(
    val format: String = WebDavCrypto.FORMAT,
    val version: Int = WebDavCrypto.VERSION,
    val sourceApp: String = "android",
    val exportedAt: String = "",
    val kdf: String = WebDavCrypto.KDF,
    val iterations: Int = WebDavCrypto.DEFAULT_ITERATIONS,
    val cipher: String = WebDavCrypto.CIPHER,
    val salt: String,
    val nonce: String,
    val aad: String = WebDavCrypto.AAD,
    val ciphertext: String
)

/**
 * Cross-platform end-to-end backup encryption aligned with PROTOCOL.md §10.3.
 * Binary-compatible with Rust `ring` PBKDF2-HMAC-SHA256 + AES-256-GCM (ciphertext || 16B tag).
 */
object WebDavCrypto {
    const val FORMAT = "adgod-encrypted-backup"
    const val VERSION = 1
    const val KDF = "PBKDF2-HMAC-SHA256"
    const val DEFAULT_ITERATIONS = 200_000
    const val MIN_ITERATIONS = 10_000
    const val MAX_ITERATIONS = 2_000_000
    const val CIPHER = "AES-256-GCM"
    const val SALT_BYTES = 16
    const val NONCE_BYTES = 12
    const val TAG_BITS = 128
    const val TAG_BYTES = 16
    const val KEY_BITS = 256
    const val AAD = "adgod-backup-v1"

    private val secureRandom = SecureRandom()
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = true
    }

    fun isEncryptedEnvelope(rawText: String): Boolean {
        val clean = rawText.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        if (!clean.startsWith("{")) return false
        val obj = runCatching { json.parseToJsonElement(clean) as? JsonObject }.getOrNull() ?: return false
        return runCatching { obj["format"]?.jsonPrimitive?.content }.getOrNull() == FORMAT
    }

    fun encrypt(
        plaintext: String,
        password: String,
        sourceApp: String = "android",
        exportedAt: String = Instant.now().toString(),
        iterations: Int = DEFAULT_ITERATIONS
    ): Result<String> = runCatching {
        require(password.isNotEmpty()) { "Encryption password must not be empty" }
        val cleanSource = sourceApp.trim().lowercase()
        require(cleanSource in WebDavPaths.ALLOWED_SOURCE_APPS) {
            "Unsupported sourceApp: $sourceApp"
        }
        require(iterations in MIN_ITERATIONS..MAX_ITERATIONS) {
            "KDF iterations out of allowed range ($MIN_ITERATIONS..$MAX_ITERATIONS): $iterations"
        }

        val salt = ByteArray(SALT_BYTES).also { secureRandom.nextBytes(it) }
        val nonce = ByteArray(NONCE_BYTES).also { secureRandom.nextBytes(it) }
        val keyBytes = deriveKey(password, salt, iterations)
        try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(keyBytes, "AES"), GCMParameterSpec(TAG_BITS, nonce))
            cipher.updateAAD(AAD.toByteArray(Charsets.UTF_8))
            val ciphertextWithTag = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))

            val encoder = Base64.getEncoder()
            val envelope = EncryptedBackupEnvelope(
                format = FORMAT,
                version = VERSION,
                sourceApp = cleanSource,
                exportedAt = exportedAt,
                kdf = KDF,
                iterations = iterations,
                cipher = CIPHER,
                salt = encoder.encodeToString(salt),
                nonce = encoder.encodeToString(nonce),
                aad = AAD,
                ciphertext = encoder.encodeToString(ciphertextWithTag)
            )
            json.encodeToString(EncryptedBackupEnvelope.serializer(), envelope)
        } finally {
            keyBytes.fill(0)
        }
    }

    fun decrypt(envelopeJson: String, password: String): Result<String> = runCatching {
        require(password.isNotEmpty()) { "Decryption password is required" }
        val clean = envelopeJson.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        val envelope = json.decodeFromString(EncryptedBackupEnvelope.serializer(), clean)

        require(envelope.format == FORMAT) { "Unsupported backup envelope format: ${envelope.format}" }
        require(envelope.version == VERSION) { "Unsupported backup envelope version: ${envelope.version}" }
        require(envelope.kdf == KDF) { "Unsupported KDF: ${envelope.kdf}" }
        require(envelope.cipher == CIPHER) { "Unsupported cipher: ${envelope.cipher}" }
        require(envelope.aad == AAD) { "Unexpected AAD value: ${envelope.aad}" }
        require(envelope.iterations in MIN_ITERATIONS..MAX_ITERATIONS) {
            "KDF iterations out of allowed range ($MIN_ITERATIONS..$MAX_ITERATIONS): ${envelope.iterations}"
        }

        val decoder = Base64.getDecoder()
        val salt = decoder.decode(envelope.salt.trim())
        val nonce = decoder.decode(envelope.nonce.trim())
        val ciphertext = decoder.decode(envelope.ciphertext.trim())

        require(salt.size == SALT_BYTES) { "Invalid salt length: ${salt.size}" }
        require(nonce.size == NONCE_BYTES) { "Invalid nonce length: ${nonce.size}" }
        require(ciphertext.size >= TAG_BYTES) { "Ciphertext is too short" }

        val keyBytes = deriveKey(password, salt, envelope.iterations)
        try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(keyBytes, "AES"), GCMParameterSpec(TAG_BITS, nonce))
            cipher.updateAAD(envelope.aad.toByteArray(Charsets.UTF_8))
            val plainBytes = cipher.doFinal(ciphertext)
            String(plainBytes, Charsets.UTF_8)
        } finally {
            keyBytes.fill(0)
        }
    }

    internal fun deriveKey(password: String, salt: ByteArray, iterations: Int): ByteArray {
        val spec = PBEKeySpec(password.toCharArray(), salt, iterations, KEY_BITS)
        return try {
            val factory = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
            factory.generateSecret(spec).encoded
        } finally {
            spec.clearPassword()
        }
    }
}
