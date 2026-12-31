package com.adgod.core.net.cert

import com.adgod.core.engine.DomainUtils
import org.bouncycastle.asn1.x500.X500Name
import org.bouncycastle.asn1.x509.BasicConstraints
import org.bouncycastle.asn1.x509.ExtendedKeyUsage
import org.bouncycastle.asn1.x509.Extension
import org.bouncycastle.asn1.x509.GeneralName
import org.bouncycastle.asn1.x509.GeneralNames
import org.bouncycastle.asn1.x509.KeyPurposeId
import org.bouncycastle.asn1.x509.KeyUsage
import org.bouncycastle.cert.jcajce.JcaX509CertificateConverter
import org.bouncycastle.cert.jcajce.JcaX509v3CertificateBuilder
import org.bouncycastle.jce.provider.BouncyCastleProvider
import org.bouncycastle.operator.jcajce.JcaContentSignerBuilder
import java.math.BigInteger
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.SecureRandom
import java.security.cert.Certificate
import java.security.cert.X509Certificate
import java.util.Date
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext

class LeafCertCache(
    private val caManager: RootCaManager,
    private val maxEntries: Int = 512
) {
    private val provider = BouncyCastleProvider()
    private val lock = Any()
    private val cache = object : LinkedHashMap<String, SSLContext>(64, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, SSLContext>?): Boolean =
            size > maxEntries
    }

    fun sslContextFor(host: String): SSLContext {
        val clean = DomainUtils.normalizeHost(host).ifEmpty { "localhost" }
        synchronized(lock) {
            cache[clean]?.let { return it }
        }
        val created = generateLeafSslContext(clean)
        synchronized(lock) {
            cache[clean] = created
        }
        return created
    }

    fun clear() = synchronized(lock) {
        cache.clear()
    }

    private fun generateLeafSslContext(host: String): SSLContext {
        val (caCert, caKey) = caManager.ensureLoaded()
        val kpg = KeyPairGenerator.getInstance("RSA")
        kpg.initialize(2048, SecureRandom())
        val leafKeys = kpg.generateKeyPair()

        val now = System.currentTimeMillis()
        val notBefore = Date(now - 24L * 3600L * 1000L)
        val notAfter = Date(now + 365L * 24L * 3600L * 1000L)
        val serial = BigInteger(128, SecureRandom()).abs()

        val issuer = X500Name.getInstance(caCert.subjectX500Principal.encoded)
        val subject = X500Name("CN=$host")
        val builder = JcaX509v3CertificateBuilder(
            issuer,
            serial,
            notBefore,
            notAfter,
            subject,
            leafKeys.public
        )
        builder.addExtension(Extension.basicConstraints, true, BasicConstraints(false))
        builder.addExtension(
            Extension.keyUsage,
            true,
            KeyUsage(KeyUsage.digitalSignature or KeyUsage.keyEncipherment)
        )
        builder.addExtension(
            Extension.extendedKeyUsage,
            false,
            ExtendedKeyUsage(KeyPurposeId.id_kp_serverAuth)
        )

        val sanType = if (DomainUtils.isIpAddress(host)) GeneralName.iPAddress else GeneralName.dNSName
        builder.addExtension(
            Extension.subjectAlternativeName,
            false,
            GeneralNames(GeneralName(sanType, host))
        )

        val signer = JcaContentSignerBuilder("SHA256withRSA")
            .setProvider(provider)
            .build(caKey)
        val leafCert: X509Certificate = JcaX509CertificateConverter()
            .setProvider(provider)
            .getCertificate(builder.build(signer))

        val password = "adgod".toCharArray()
        val ks = KeyStore.getInstance(KeyStore.getDefaultType())
        ks.load(null, password)
        ks.setKeyEntry("leaf", leafKeys.private, password, arrayOf<Certificate>(leafCert, caCert))

        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm())
        kmf.init(ks, password)

        val sslCtx = SSLContext.getInstance("TLS")
        sslCtx.init(kmf.keyManagers, null, SecureRandom())
        return sslCtx
    }
}
