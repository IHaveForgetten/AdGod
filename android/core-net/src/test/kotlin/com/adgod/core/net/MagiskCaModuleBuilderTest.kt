package com.adgod.core.net

import com.adgod.core.net.cert.MagiskCaModuleBuilder
import com.adgod.core.net.cert.RootCaManager
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.nio.file.Files
import java.security.MessageDigest
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.Locale
import java.util.zip.ZipInputStream

class MagiskCaModuleBuilderTest {
    @Test
    fun subjectHashOldMatchesOpenSslMd5LittleEndianAlgorithm() {
        val tmpDir = Files.createTempDirectory("adgod_magisk_hash").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val cert = ca.ensureLoaded().first

            val actual = MagiskCaModuleBuilder.subjectHashOldFileName(cert)
            assertTrue("Hash filename must be 8 lowercase hex + .0, got: $actual", actual.matches(Regex("^[0-9a-f]{8}\\.0$")))

            val md5 = MessageDigest.getInstance("MD5").digest(cert.subjectX500Principal.encoded)
            val expectedInt = (md5[0].toLong() and 0xFFL) or
                ((md5[1].toLong() and 0xFFL) shl 8) or
                ((md5[2].toLong() and 0xFFL) shl 16) or
                ((md5[3].toLong() and 0xFFL) shl 24)
            val expected = String.format(Locale.US, "%08x.0", expectedInt)
            assertEquals(expected, actual)

            // Verify helper little-endian conversion on a fixed vector (MD5("") = d41d8cd9...)
            assertEquals("d98c1dd4.0", MagiskCaModuleBuilder.subjectHashOldFromEncodedName(ByteArray(0)))
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun moduleZipContainsAllRequiredEntriesWithStrictUnixLfAndExactCertPem() {
        val tmpDir = Files.createTempDirectory("adgod_magisk_zip").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val cert = ca.ensureLoaded().first
            val artifact = ca.exportMagiskModule()

            assertEquals("AdGod-RootCA-Magisk.zip", artifact.fileName)
            assertTrue(artifact.zipBytes.isNotEmpty())

            val entries = linkedMapOf<String, ByteArray>()
            ZipInputStream(ByteArrayInputStream(artifact.zipBytes)).use { zis ->
                while (true) {
                    val entry = zis.nextEntry ?: break
                    entries[entry.name] = zis.readBytes()
                    zis.closeEntry()
                }
            }

            val expectedCertEntry = "system/etc/security/cacerts/${artifact.hashFileName}"
            val required = listOf(
                "META-INF/com/google/android/update-binary",
                "META-INF/com/google/android/updater-script",
                "module.prop",
                "customize.sh",
                "post-fs-data.sh",
                "service.sh",
                expectedCertEntry
            )
            assertEquals(required.toSet(), entries.keys)

            // Every single text entry must strictly use Unix LF (zero '\r' bytes)
            for ((name, bytes) in entries) {
                assertFalse("CRLF/CR found in ZIP entry: $name", bytes.any { it == '\r'.code.toByte() })
                val text = String(bytes, Charsets.UTF_8)
                assertTrue("Entry $name should end with LF newline", text.endsWith("\n"))
            }

            assertEquals("#MAGISK\n", String(entries["META-INF/com/google/android/updater-script"]!!, Charsets.UTF_8))

            val prop = String(entries["module.prop"]!!, Charsets.UTF_8)
            assertTrue(prop.contains("id=adgod_cert\n"))
            assertTrue(prop.contains("name=AdGod System Root CA\n"))
            assertTrue(prop.contains("version=v1.0.1\n"))
            assertTrue(prop.contains("versionCode=10001\n"))
            assertTrue(prop.contains("author=AdGod\n"))

            val postFs = String(entries["post-fs-data.sh"]!!, Charsets.UTF_8)
            assertTrue(postFs.contains("MODDIR=\"\$(CDPATH= cd -- \"\$(dirname -- \"\$0\")\" && pwd)\""))
            assertTrue(postFs.contains("/apex/com.android.conscrypt/cacerts"))
            assertTrue(postFs.contains("/system/etc/security/cacerts"))
            assertTrue("post-fs-data.sh must enforce >= 20 native CA safety gate", postFs.contains("\"\$NATIVE_COUNT\" -lt 20"))
            assertTrue(postFs.contains("mount -t tmpfs -o mode=0755 tmpfs"))
            assertTrue(postFs.contains("grep -E \"[[:space:]]/system/etc/security/cacerts[[:space:]]+tmpfs[[:space:]]\" /proc/mounts"))
            assertTrue(postFs.contains("mount --bind \"\$SYS_CACERTS\" \"\$APEX_CACERTS\""))
            assertTrue(postFs.contains("u:object_r:system_security_cacerts_file:s0"))
            assertTrue(postFs.contains("u:object_r:system_file:s0"))
            assertTrue(postFs.contains("chown 0:0"))
            assertTrue(postFs.contains("chmod 644"))
            assertTrue(postFs.contains("chcon"))
            assertTrue(postFs.contains(artifact.hashFileName))
            assertFalse("Must never self-bind APEX_CACERTS onto APEX_CACERTS", postFs.contains("mount --bind \"\$APEX_CACERTS\" \"\$APEX_CACERTS\""))

            val service = String(entries["service.sh"]!!, Charsets.UTF_8)
            assertTrue(service.contains("MODDIR=\"\$(CDPATH= cd -- \"\$(dirname -- \"\$0\")\" && pwd)\""))
            assertTrue(service.contains("sys.boot_completed"))
            assertTrue("service.sh should wait up to 90s for boot_completed", service.contains("-lt 90"))
            assertTrue(service.contains("nsenter"))
            assertTrue(service.contains("zygote zygote64 zygote_secondary"))
            assertTrue(service.contains("pgrep -P"))
            assertTrue(service.contains("/proc/\$pid/mountinfo"))
            assertTrue(
                "nsenter must bind /system/etc/security/cacerts onto /apex/com.android.conscrypt/cacerts",
                service.contains("nsenter --mount=\"/proc/\$pid/ns/mnt\" -- /system/bin/mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts")
            )
            assertFalse("Must never self-bind APEX_CACERTS onto itself", service.contains("mount --bind \"\$APEX_CACERTS\" \"\$APEX_CACERTS\""))

            val customize = String(entries["customize.sh"]!!, Charsets.UTF_8)
            assertTrue(customize.contains("u:object_r:system_security_cacerts_file:s0"))
            assertTrue(customize.contains("u:object_r:system_file:s0"))
            assertTrue(customize.contains("set_perm_recursive"))

            val updateBinary = String(entries["META-INF/com/google/android/update-binary"]!!, Charsets.UTF_8)
            assertTrue(updateBinary.contains("umask 022"))
            assertTrue(updateBinary.contains("BOOTMODE"))
            assertTrue(updateBinary.contains("OUTFD=\$2"))
            assertTrue(updateBinary.contains("util_functions.sh"))
            assertTrue(updateBinary.contains("install_module"))
            assertFalse("update-binary must not unconditionally rm -rf /dev/tmp", updateBinary.contains("rm -rf /dev/tmp"))
            assertFalse("update-binary must not unconditionally rm -rf \"\$TMPDIR\"", updateBinary.contains("rm -rf \"\$TMPDIR\""))
            assertFalse("update-binary must not unconditionally mount /data", updateBinary.contains("mount /data"))

            val certBytes = entries[expectedCertEntry]!!
            assertArrayEquals(ca.exportCertPem().toByteArray(Charsets.UTF_8), certBytes)

            val parsedCert = CertificateFactory.getInstance("X.509")
                .generateCertificate(ByteArrayInputStream(certBytes)) as X509Certificate
            assertArrayEquals(cert.encoded, parsedCert.encoded)
            assertEquals(artifact.sha256Fingerprint, MagiskCaModuleBuilder.sha256Fingerprint(parsedCert.encoded))
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun regeneratingRootCaUpdatesModuleFingerprintAndDetectsChange() {
        val tmpDir = Files.createTempDirectory("adgod_magisk_regen").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val mod1 = ca.exportMagiskModule()
            ca.regenerate()
            val mod2 = ca.exportMagiskModule()

            assertNotEquals(mod1.sha256Fingerprint, mod2.sha256Fingerprint)
            assertEquals(mod1.hashFileName, mod2.hashFileName)

            val mod2Entries = linkedMapOf<String, ByteArray>()
            ZipInputStream(ByteArrayInputStream(mod2.zipBytes)).use { zis ->
                while (true) {
                    val entry = zis.nextEntry ?: break
                    mod2Entries[entry.name] = zis.readBytes()
                    zis.closeEntry()
                }
            }
            val embeddedCert = CertificateFactory.getInstance("X.509")
                .generateCertificate(ByteArrayInputStream(mod2Entries["system/etc/security/cacerts/${mod2.hashFileName}"]!!)) as X509Certificate
            assertEquals(mod2.sha256Fingerprint, MagiskCaModuleBuilder.sha256Fingerprint(embeddedCert.encoded))
            assertNotEquals(mod1.sha256Fingerprint, MagiskCaModuleBuilder.sha256Fingerprint(embeddedCert.encoded))

            assertEquals("a\nb\nc\nd", MagiskCaModuleBuilder.normalizeLf("a\r\nb\rc\nd"))
        } finally {
            tmpDir.deleteRecursively()
        }
    }
}
