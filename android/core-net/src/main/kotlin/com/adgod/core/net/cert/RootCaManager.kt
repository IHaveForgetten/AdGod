package com.adgod.core.net.cert

import org.bouncycastle.asn1.x500.X500Name
import org.bouncycastle.asn1.x509.BasicConstraints
import org.bouncycastle.asn1.x509.Extension
import org.bouncycastle.asn1.x509.KeyUsage
import org.bouncycastle.cert.jcajce.JcaX509CertificateConverter
import org.bouncycastle.cert.jcajce.JcaX509v3CertificateBuilder
import org.bouncycastle.jce.provider.BouncyCastleProvider
import org.bouncycastle.openssl.PEMKeyPair
import org.bouncycastle.openssl.PEMParser
import org.bouncycastle.openssl.jcajce.JcaPEMKeyConverter
import org.bouncycastle.openssl.jcajce.JcaPEMWriter
import org.bouncycastle.operator.jcajce.JcaContentSignerBuilder
import java.io.File
import java.io.StringReader
import java.io.StringWriter
import java.math.BigInteger
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.SecureRandom
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.Date

data class CaStatus(
    val exists: Boolean,
    val commonName: String,
    val certPath: String,
    val fingerprintSha256: String
)

class RootCaManager(
    dataDir: File
) {
    private val provider = BouncyCastleProvider()
    private val certsDir = File(dataDir, "certs").apply { mkdirs() }
    val certFile = File(certsDir, "adgod-ca.crt")
    val keyFile = File(certsDir, "adgod-ca.key")

    @Volatile
    private var caCert: X509Certificate? = null

    @Volatile
    private var caPrivateKey: PrivateKey? = null

    @Synchronized
    fun ensureLoaded(): Pair<X509Certificate, PrivateKey> {
        val cachedCert = caCert
        val cachedKey = caPrivateKey
        if (cachedCert != null && cachedKey != null) return cachedCert to cachedKey

        if (certFile.isFile && keyFile.isFile) {
            runCatching { loadFromDisk() }.getOrNull()?.let { (cert, key) ->
                caCert = cert
                caPrivateKey = key
                return cert to key
            }
            // Corrupt or incompatible PEM files — clear before regenerating
            runCatching { certFile.delete() }
            runCatching { keyFile.delete() }
        }
        return regenerate()
    }

    @Synchronized
    fun regenerate(): Pair<X509Certificate, PrivateKey> {
        certsDir.mkdirs()
        val kpg = KeyPairGenerator.getInstance("RSA")
        kpg.initialize(2048, SecureRandom())
        val keyPair: KeyPair = kpg.generateKeyPair()

        val now = System.currentTimeMillis()
        val notBefore = Date(now - 24L * 3600L * 1000L)
        val notAfter = Date(now + 3650L * 24L * 3600L * 1000L)
        val serial = BigInteger(128, SecureRandom()).abs()
        val subject = X500Name("CN=AdGod Personal Root CA, O=AdGod Security, C=US")

        val builder = JcaX509v3CertificateBuilder(
            subject,
            serial,
            notBefore,
            notAfter,
            subject,
            keyPair.public
        )
        builder.addExtension(Extension.basicConstraints, true, BasicConstraints(true))
        builder.addExtension(
            Extension.keyUsage,
            true,
            KeyUsage(KeyUsage.keyCertSign or KeyUsage.cRLSign or KeyUsage.digitalSignature)
        )

        val certHolder = runCatching {
            val signer = JcaContentSignerBuilder("SHA256withRSA")
                .setProvider(provider)
                .build(keyPair.private)
            builder.build(signer)
        }.getOrElse {
            val signer = JcaContentSignerBuilder("SHA256withRSA").build(keyPair.private)
            builder.build(signer)
        }
        val cert = runCatching {
            JcaX509CertificateConverter()
                .setProvider(provider)
                .getCertificate(certHolder)
        }.getOrElse {
            JcaX509CertificateConverter().getCertificate(certHolder)
        }

        certFile.writeText(toPem(cert))
        keyFile.writeText(toPem(keyPair.private))

        caCert = cert
        caPrivateKey = keyPair.private
        return cert to keyPair.private
    }

    fun exportCertDer(): ByteArray = ensureLoaded().first.encoded

    fun exportCertPem(): String = MagiskCaModuleBuilder.certToLfPem(ensureLoaded().first)

    fun subjectHashOldFileName(): String = MagiskCaModuleBuilder.subjectHashOldFileName(ensureLoaded().first)

    fun exportMagiskModule(): MagiskModuleArtifact = MagiskCaModuleBuilder.buildModule(ensureLoaded().first)

    fun status(): CaStatus {
        val (cert, _) = ensureLoaded()
        return CaStatus(
            exists = certFile.isFile,
            commonName = "AdGod Personal Root CA",
            certPath = certFile.absolutePath,
            fingerprintSha256 = MagiskCaModuleBuilder.sha256Fingerprint(cert.encoded)
        )
    }

    private fun loadFromDisk(): Pair<X509Certificate, PrivateKey> {
        val cf = CertificateFactory.getInstance("X.509")
        val cert = certFile.inputStream().use { cf.generateCertificate(it) as X509Certificate }
        val keyObj = PEMParser(StringReader(keyFile.readText())).use { it.readObject() }
        val privateKey = runCatching {
            val converter = JcaPEMKeyConverter().setProvider(provider)
            when (keyObj) {
                is PEMKeyPair -> converter.getKeyPair(keyObj).private
                is org.bouncycastle.asn1.pkcs.PrivateKeyInfo -> converter.getPrivateKey(keyObj)
                else -> error("Unsupported CA private key PEM object: ${keyObj?.javaClass}")
            }
        }.getOrElse {
            val converter = JcaPEMKeyConverter()
            when (keyObj) {
                is PEMKeyPair -> converter.getKeyPair(keyObj).private
                is org.bouncycastle.asn1.pkcs.PrivateKeyInfo -> converter.getPrivateKey(keyObj)
                else -> error("Unsupported CA private key PEM object: ${keyObj?.javaClass}")
            }
        }
        return cert to privateKey
    }

    private fun toPem(obj: Any): String = StringWriter().use { sw ->
        JcaPEMWriter(sw).use { writer -> writer.writeObject(obj) }
        MagiskCaModuleBuilder.normalizeLf(sw.toString())
    }
}
