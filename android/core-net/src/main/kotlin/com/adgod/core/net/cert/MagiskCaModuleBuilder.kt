package com.adgod.core.net.cert

import org.bouncycastle.openssl.jcajce.JcaPEMWriter
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.StringWriter
import java.security.MessageDigest
import java.security.cert.X509Certificate
import java.util.Locale
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

data class MagiskModuleArtifact(
    val fileName: String,
    val hashFileName: String,
    val sha256Fingerprint: String,
    val zipBytes: ByteArray
)

/**
 * Generates flashable Magisk / KernelSU / APatch module ZIPs to install
 * AdGod Personal Root CA into the Android system trust store (Android 7–15 / APEX Conscrypt).
 * All shell scripts and module.prop entries strictly use Unix LF (\n).
 */
object MagiskCaModuleBuilder {
    const val MODULE_ID = "adgod_cert"
    const val MODULE_NAME = "AdGod System Root CA"
    const val MODULE_VERSION = "v1.0.1"
    const val MODULE_VERSION_CODE = 10001
    const val MODULE_ZIP_NAME = "AdGod-RootCA-Magisk.zip"

    /**
     * Computes OpenSSL X509_NAME_hash_old (<8-lowercase-hex>.0) used by AndroidCAStore / Conscrypt.
     * Algorithm: MD5 of DER-encoded Subject X500Name, first 4 bytes interpreted little-endian.
     */
    fun subjectHashOldFileName(cert: X509Certificate): String =
        subjectHashOldFromEncodedName(cert.subjectX500Principal.encoded)

    internal fun subjectHashOldFromEncodedName(subjectDer: ByteArray): String {
        val md5 = MessageDigest.getInstance("MD5").digest(subjectDer)
        val value = (md5[0].toLong() and 0xFFL) or
            ((md5[1].toLong() and 0xFFL) shl 8) or
            ((md5[2].toLong() and 0xFFL) shl 16) or
            ((md5[3].toLong() and 0xFFL) shl 24)
        return String.format(Locale.US, "%08x.0", value)
    }

    fun certToLfPem(cert: X509Certificate): String = StringWriter().use { sw ->
        JcaPEMWriter(sw).use { writer -> writer.writeObject(cert) }
        normalizeLf(sw.toString())
    }

    fun sha256Fingerprint(der: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(der)
        return digest.joinToString(":") { String.format(Locale.US, "%02X", it) }
    }

    fun normalizeLf(text: String): String =
        text.replace("\r\n", "\n").replace("\r", "\n")

    fun buildModule(cert: X509Certificate): MagiskModuleArtifact {
        val hashFile = subjectHashOldFileName(cert)
        val certPem = certToLfPem(cert)
        val fingerprint = sha256Fingerprint(cert.encoded)

        val entries = linkedMapOf(
            "META-INF/com/google/android/update-binary" to buildUpdateBinaryScript(),
            "META-INF/com/google/android/updater-script" to "#MAGISK\n",
            "module.prop" to buildModuleProp(),
            "customize.sh" to buildCustomizeScript(),
            "post-fs-data.sh" to buildPostFsDataScript(hashFile),
            "service.sh" to buildServiceScript(hashFile),
            "system/etc/security/cacerts/$hashFile" to certPem
        )

        val baos = ByteArrayOutputStream(8192)
        ZipOutputStream(baos).use { zos ->
            for ((path, content) in entries) {
                val lfContent = normalizeLf(content)
                val entry = ZipEntry(path).apply {
                    time = 0L
                }
                zos.putNextEntry(entry)
                zos.write(lfContent.toByteArray(Charsets.UTF_8))
                zos.closeEntry()
            }
        }

        return MagiskModuleArtifact(
            fileName = MODULE_ZIP_NAME,
            hashFileName = hashFile,
            sha256Fingerprint = fingerprint,
            zipBytes = baos.toByteArray()
        )
    }

    fun writeModuleZip(cert: X509Certificate, targetFile: File): MagiskModuleArtifact {
        val artifact = buildModule(cert)
        targetFile.parentFile?.mkdirs()
        targetFile.writeBytes(artifact.zipBytes)
        return artifact
    }

    private fun buildModuleProp(): String = normalizeLf(
        """
        id=$MODULE_ID
        name=$MODULE_NAME
        version=$MODULE_VERSION
        versionCode=$MODULE_VERSION_CODE
        author=AdGod
        description=Installs AdGod Personal Root CA into the Android system certificate store (supports Android 7-15 / APEX Conscrypt)
        """.trimIndent() + "\n"
    )

    private fun buildUpdateBinaryScript(): String = normalizeLf(
        """
        #!/sbin/sh
        #################
        # Initialization (aligned with official Magisk module_installer.sh)
        #################
        umask 022

        ui_print() {
          if [ -n "${'$'}OUTFD" ] && [ -e "/proc/self/fd/${'$'}OUTFD" ]; then
            echo "ui_print ${'$'}1" >> "/proc/self/fd/${'$'}OUTFD"
            echo "ui_print" >> "/proc/self/fd/${'$'}OUTFD"
          else
            echo "${'$'}1"
          fi
        }

        require_new_magisk() {
          ui_print "*******************************"
          ui_print " Please install Magisk v20.4+! "
          ui_print "*******************************"
          exit 1
        }

        OUTFD=${'$'}2
        ZIPFILE=${'$'}3

        BOOTMODE=false
        ps | grep zygote | grep -v grep >/dev/null 2>&1 && BOOTMODE=true
        if [ "${'$'}BOOTMODE" = "false" ]; then
          ps -A 2>/dev/null | grep zygote | grep -v grep >/dev/null 2>&1 && BOOTMODE=true
        fi
        export BOOTMODE

        [ -f /data/adb/magisk/util_functions.sh ] || require_new_magisk
        . /data/adb/magisk/util_functions.sh
        [ "${'$'}MAGISK_VER_CODE" -lt 20400 ] && require_new_magisk

        install_module
        exit 0
        """.trimIndent() + "\n"
    )

    private fun buildCustomizeScript(): String = normalizeLf(
        """
        SKIPUNZIP=0
        ui_print "- Installing AdGod System Root CA..."
        set_perm_recursive "${'$'}MODPATH/system/etc/security/cacerts" 0 0 0755 0644
        if ! chcon u:object_r:system_security_cacerts_file:s0 "${'$'}MODPATH/system/etc/security/cacerts" "${'$'}MODPATH/system/etc/security/cacerts/"* 2>/dev/null; then
          chcon u:object_r:system_file:s0 "${'$'}MODPATH/system/etc/security/cacerts" "${'$'}MODPATH/system/etc/security/cacerts/"* 2>/dev/null || true
        fi
        set_perm "${'$'}MODPATH/post-fs-data.sh" 0 0 0755
        set_perm "${'$'}MODPATH/service.sh" 0 0 0755
        if [ -d /apex/com.android.conscrypt/cacerts ]; then
          ui_print "- Android 14+ Conscrypt APEX detected; cross-namespace overlay hooks enabled."
        fi
        ui_print "- Done! Reboot your device to activate system CA trust."
        """.trimIndent() + "\n"
    )

    private fun buildPostFsDataScript(hashFile: String): String = normalizeLf(
        """
        #!/system/bin/sh
        MODDIR="${'$'}(CDPATH= cd -- "${'$'}(dirname -- "${'$'}0")" && pwd)"
        SYS_CACERTS="/system/etc/security/cacerts"
        APEX_CACERTS="/apex/com.android.conscrypt/cacerts"
        MOD_CACERTS="${'$'}MODDIR/system/etc/security/cacerts"
        TMP_CACERTS="/data/local/tmp/adgod-ca-copy"
        HASH_FILE="$hashFile"

        [ -f "${'$'}MOD_CACERTS/${'$'}HASH_FILE" ] || exit 0

        # Skip if target store already contains the exact CA file
        if [ -d "${'$'}APEX_CACERTS" ]; then
          if [ -f "${'$'}APEX_CACERTS/${'$'}HASH_FILE" ] && cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}APEX_CACERTS/${'$'}HASH_FILE"; then
            if [ -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] && cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE"; then
              exit 0
            fi
          fi
          SRC_CACERTS="${'$'}APEX_CACERTS"
        else
          # Android 7-13: skip if Magic Mount / metamodule already exposed the CA
          if [ -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] && cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE"; then
            exit 0
          fi
          SRC_CACERTS="${'$'}SYS_CACERTS"
        fi

        [ -d "${'$'}SRC_CACERTS" ] || exit 0

        rm -rf "${'$'}TMP_CACERTS"
        mkdir -p -m 700 "${'$'}TMP_CACERTS"
        cp -a "${'$'}SRC_CACERTS/." "${'$'}TMP_CACERTS/" 2>/dev/null || cp "${'$'}SRC_CACERTS/"*.0 "${'$'}TMP_CACERTS/" 2>/dev/null || true

        # Safety gate: never mount tmpfs if apexd/system CA directory is not yet populated (< 20 native certs)
        NATIVE_COUNT="${'$'}(find "${'$'}TMP_CACERTS" -maxdepth 1 -type f -name '*.0' 2>/dev/null | wc -l)"
        case "${'$'}NATIVE_COUNT" in
          ''|*[!0-9]*) NATIVE_COUNT=0 ;;
        esac
        if [ "${'$'}NATIVE_COUNT" -lt 20 ]; then
          rm -rf "${'$'}TMP_CACERTS"
          exit 0
        fi

        cp -f "${'$'}MOD_CACERTS/"*.0 "${'$'}TMP_CACERTS/" 2>/dev/null || true
        if [ ! -f "${'$'}TMP_CACERTS/${'$'}HASH_FILE" ]; then
          rm -rf "${'$'}TMP_CACERTS"
          exit 0
        fi

        chown 0:0 "${'$'}TMP_CACERTS"/* 2>/dev/null || true
        chmod 644 "${'$'}TMP_CACERTS"/* 2>/dev/null || true

        SECTX="u:object_r:system_security_cacerts_file:s0"
        if ! chcon "${'$'}SECTX" "${'$'}TMP_CACERTS" 2>/dev/null; then
          SECTX="u:object_r:system_file:s0"
        fi

        # Populate a persistent cross-namespace visible tmpfs at /system/etc/security/cacerts
        NEED_SYS_TMPFS=1
        if grep -E "[[:space:]]/system/etc/security/cacerts[[:space:]]+tmpfs[[:space:]]" /proc/mounts >/dev/null 2>&1; then
          if [ -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] && cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE"; then
            NEED_SYS_TMPFS=0
          fi
        fi

        if [ "${'$'}NEED_SYS_TMPFS" -eq 1 ]; then
          mount -t tmpfs -o mode=0755 tmpfs "${'$'}SYS_CACERTS" || { rm -rf "${'$'}TMP_CACERTS"; exit 0; }
          cp -f "${'$'}TMP_CACERTS/"* "${'$'}SYS_CACERTS/" 2>/dev/null || true
          chown 0:0 "${'$'}SYS_CACERTS" "${'$'}SYS_CACERTS/"* 2>/dev/null || true
          chmod 755 "${'$'}SYS_CACERTS" 2>/dev/null || true
          chmod 644 "${'$'}SYS_CACERTS/"* 2>/dev/null || true
          chcon "${'$'}SECTX" "${'$'}SYS_CACERTS" "${'$'}SYS_CACERTS/"* 2>/dev/null || chcon u:object_r:system_file:s0 "${'$'}SYS_CACERTS" "${'$'}SYS_CACERTS/"* 2>/dev/null || true
        fi

        rm -rf "${'$'}TMP_CACERTS"

        # Android 14/15 Conscrypt APEX: bind persistent /system/etc/security/cacerts onto /apex/com.android.conscrypt/cacerts
        if [ -d "${'$'}APEX_CACERTS" ]; then
          if [ ! -f "${'$'}APEX_CACERTS/${'$'}HASH_FILE" ] || ! cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}APEX_CACERTS/${'$'}HASH_FILE"; then
            mount --bind "${'$'}SYS_CACERTS" "${'$'}APEX_CACERTS" 2>/dev/null || true
          fi
        fi
        """.trimIndent() + "\n"
    )

    private fun buildServiceScript(hashFile: String): String = normalizeLf(
        """
        #!/system/bin/sh
        MODDIR="${'$'}(CDPATH= cd -- "${'$'}(dirname -- "${'$'}0")" && pwd)"
        SYS_CACERTS="/system/etc/security/cacerts"
        APEX_CACERTS="/apex/com.android.conscrypt/cacerts"
        MOD_CACERTS="${'$'}MODDIR/system/etc/security/cacerts"
        HASH_FILE="$hashFile"

        [ -f "${'$'}MOD_CACERTS/${'$'}HASH_FILE" ] || exit 0

        # Wait up to 90s for boot completion so apexd and zygote are fully settled
        i=0
        while [ "${'$'}(getprop sys.boot_completed)" != "1" ] && [ "${'$'}i" -lt 90 ]; do
          sleep 1
          i=${'$'}((i + 1))
        done

        # Ensure persistent /system/etc/security/cacerts tmpfs (and APEX bind) exist
        if [ -d "${'$'}APEX_CACERTS" ]; then
          if [ ! -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] || ! cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE" || [ ! -f "${'$'}APEX_CACERTS/${'$'}HASH_FILE" ] || ! cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}APEX_CACERTS/${'$'}HASH_FILE"; then
            sh "${'$'}MODDIR/post-fs-data.sh" 2>/dev/null || true
          fi
        else
          if [ ! -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] || ! cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE"; then
            sh "${'$'}MODDIR/post-fs-data.sh" 2>/dev/null || true
          fi
        fi

        # Verify persistent tmpfs source is actually populated before propagating to namespaces
        [ -d "${'$'}APEX_CACERTS" ] || exit 0
        [ -f "${'$'}SYS_CACERTS/${'$'}HASH_FILE" ] || exit 0
        cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "${'$'}SYS_CACERTS/${'$'}HASH_FILE" || exit 0

        # Propagate /system/etc/security/cacerts -> /apex/com.android.conscrypt/cacerts into zygote & forked children
        if command -v nsenter >/dev/null 2>&1; then
          TARGET_PIDS=""
          for procname in zygote zygote64 zygote_secondary; do
            for zpid in ${'$'}(pidof "${'$'}procname" 2>/dev/null); do
              TARGET_PIDS="${'$'}TARGET_PIDS ${'$'}zpid"
              if command -v pgrep >/dev/null 2>&1; then
                for cpid in ${'$'}(pgrep -P "${'$'}zpid" 2>/dev/null); do
                  TARGET_PIDS="${'$'}TARGET_PIDS ${'$'}cpid"
                done
              fi
            done
          done

          SEEN_PIDS=" "
          for pid in ${'$'}TARGET_PIDS; do
            case "${'$'}SEEN_PIDS" in
              *" ${'$'}pid "*) continue ;;
            esac
            SEEN_PIDS="${'$'}SEEN_PIDS${'$'}pid "
            [ -r "/proc/${'$'}pid/mountinfo" ] || continue
            # Idempotent mountinfo check: skip if Conscrypt cacerts is already tmpfs-backed in this namespace
            if grep -E "[[:space:]]/apex/com\.android\.conscrypt/cacerts[[:space:]]" "/proc/${'$'}pid/mountinfo" 2>/dev/null | grep -q "tmpfs"; then
              if cmp -s "${'$'}MOD_CACERTS/${'$'}HASH_FILE" "/proc/${'$'}pid/root${'$'}APEX_CACERTS/${'$'}HASH_FILE" 2>/dev/null; then
                continue
              fi
            fi
            nsenter --mount="/proc/${'$'}pid/ns/mnt" -- /system/bin/mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts 2>/dev/null || true
          done
        fi
        """.trimIndent() + "\n"
    )
}
