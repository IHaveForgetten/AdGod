package com.adgod.android.data

import android.content.Context
import android.os.Build
import com.adgod.core.net.cert.MagiskCaModuleBuilder
import com.adgod.core.net.cert.RootCaManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

enum class RootManagerKind {
    NONE,
    MAGISK,
    KERNELSU,
    SUKISU,
    APATCH,
    GENERIC_ROOT
}

enum class SystemCertTrustState {
    NOT_INSTALLED,
    INSTALLED_PENDING_REBOOT,
    CERT_CHANGED_UPDATE_REQUIRED,
    TRUSTED_ACTIVE
}

data class RootMagiskStatus(
    val rootAvailable: Boolean = false,
    val rootChecked: Boolean = false,
    val rootManager: RootManagerKind = RootManagerKind.NONE,
    val managerVersion: String? = null,
    val managerBinaryPath: String? = null,
    val moduleInstalled: Boolean = false,
    val moduleDisabled: Boolean = false,
    val modulePendingRemove: Boolean = false,
    val modulePendingUpdate: Boolean = false,
    val userCertInstalled: Boolean = false,
    val trustState: SystemCertTrustState = SystemCertTrustState.NOT_INSTALLED,
    val expectedHashFileName: String = "",
    val androidApiLevel: Int = Build.VERSION.SDK_INT,
    val errorMessage: String? = null
)

internal data class ShellResult(
    val exitCode: Int,
    val stdout: String,
    val stderr: String = "",
    val timedOut: Boolean = false,
    val execNotFound: Boolean = false
) {
    val ok: Boolean get() = !timedOut && exitCode == 0
    val combinedError: String get() = stderr.ifBlank { stdout }.trim()
}

internal data class ParsedProbeOutput(
    val isRoot: Boolean,
    val rootManager: RootManagerKind,
    val managerVersion: String?,
    val managerBinaryPath: String?,
    val moduleInstalled: Boolean,
    val moduleDisabled: Boolean,
    val modulePendingRemove: Boolean,
    val modulePendingUpdate: Boolean,
    val pemText: String?
)

/**
 * Runtime Root / Magisk / KernelSU (SukiSU) / APatch detector and system CA module installer.
 * Strictly aligned with official libsu / Magisk / ksud / apd specifications:
 * - Zero non-privileged File("/system/bin/su").exists() preflight gating.
 * - Executes `su --mount-master -c ...` via $PATH (fallback `su -c` if unsupported; absolute paths only on ENOENT).
 * - Separates stdout and stderr to avoid polluting version/status parsing.
 * - Single `su` session for full probe (no repeated grant popups).
 * - Strict official CLI install/uninstall (no direct `cp -a` into /data/adb/modules/).
 * - AndroidCAStore checks strictly filter `alias.startsWith("system:")`.
 */
object RootMagiskManager {
    private const val MODULE_DIR = "/data/adb/modules/${MagiskCaModuleBuilder.MODULE_ID}"
    private const val MODULE_UPDATE_DIR = "/data/adb/modules_update/${MagiskCaModuleBuilder.MODULE_ID}"
    private const val PROBE_TIMEOUT_MS = 20_000L
    private const val CMD_TIMEOUT_MS = 25_000L

    // Fallback binaries attempted ONLY if invoking bare "su" from $PATH throws IOException (ENOENT).
    // Never probed with non-privileged File.exists() and never includes inaccessible /data/adb/.../su.
    private val ENOENT_SU_FALLBACKS = listOf(
        "/debug_ramdisk/su",
        "/sbin/su",
        "/system/bin/su",
        "/system/xbin/su",
        "/vendor/bin/su"
    )

    /**
     * Zero-su passive check used when entering HTTPS settings screen.
     * Distinguishes `system:` trust entries from `user:` certs and never triggers su prompts.
     */
    suspend fun inspectSystemTrustOnly(caManager: RootCaManager): RootMagiskStatus = withContext(Dispatchers.IO) {
        val (_, expectedHashFile, expectedSha256) = loadExpectedCa(caManager)
            ?: return@withContext RootMagiskStatus(errorMessage = "CA unavailable")

        val (trustedInSystem, installedAsUser) = checkAndroidCaStore(expectedSha256)
        RootMagiskStatus(
            rootAvailable = false,
            rootChecked = false,
            rootManager = RootManagerKind.NONE,
            userCertInstalled = installedAsUser,
            trustState = if (trustedInSystem) SystemCertTrustState.TRUSTED_ACTIVE else SystemCertTrustState.NOT_INSTALLED,
            expectedHashFileName = expectedHashFile
        )
    }

    /**
     * Explicit single-session Root + manager + module probe (20s timeout for interactive grant dialogs).
     */
    suspend fun inspectStatus(caManager: RootCaManager): RootMagiskStatus = withContext(Dispatchers.IO) {
        val (_, expectedHashFile, expectedSha256) = loadExpectedCa(caManager)
            ?: return@withContext RootMagiskStatus(errorMessage = "CA unavailable")

        val (trustedInSystem, installedAsUser) = checkAndroidCaStore(expectedSha256)
        val probe = runSu(buildDetectionScript(expectedHashFile), timeoutMs = PROBE_TIMEOUT_MS)

        if (!probe.ok) {
            val errMsg = when {
                probe.timedOut -> "Root check timed out"
                probe.execNotFound -> null
                else -> probe.combinedError.takeIf { it.isNotBlank() }
            }
            return@withContext RootMagiskStatus(
                rootAvailable = false,
                rootChecked = true,
                rootManager = RootManagerKind.NONE,
                userCertInstalled = installedAsUser,
                trustState = if (trustedInSystem) SystemCertTrustState.TRUSTED_ACTIVE else SystemCertTrustState.NOT_INSTALLED,
                expectedHashFileName = expectedHashFile,
                errorMessage = errMsg
            )
        }

        val parsed = parseProbeOutput(probe.stdout)
        if (!parsed.isRoot) {
            return@withContext RootMagiskStatus(
                rootAvailable = false,
                rootChecked = true,
                rootManager = RootManagerKind.NONE,
                userCertInstalled = installedAsUser,
                trustState = if (trustedInSystem) SystemCertTrustState.TRUSTED_ACTIVE else SystemCertTrustState.NOT_INSTALLED,
                expectedHashFileName = expectedHashFile
            )
        }

        val installedPemMatch = parsed.pemText?.let { matchesCertFingerprint(it, expectedSha256) } ?: false
        val trustState = when {
            trustedInSystem -> SystemCertTrustState.TRUSTED_ACTIVE
            parsed.moduleInstalled && !parsed.modulePendingRemove && !parsed.moduleDisabled && installedPemMatch ->
                SystemCertTrustState.INSTALLED_PENDING_REBOOT
            parsed.moduleInstalled && !parsed.modulePendingRemove && !parsed.moduleDisabled && !installedPemMatch ->
                SystemCertTrustState.CERT_CHANGED_UPDATE_REQUIRED
            else -> SystemCertTrustState.NOT_INSTALLED
        }

        RootMagiskStatus(
            rootAvailable = true,
            rootChecked = true,
            rootManager = parsed.rootManager,
            managerVersion = parsed.managerVersion,
            managerBinaryPath = parsed.managerBinaryPath,
            moduleInstalled = parsed.moduleInstalled,
            moduleDisabled = parsed.moduleDisabled,
            modulePendingRemove = parsed.modulePendingRemove,
            modulePendingUpdate = parsed.modulePendingUpdate,
            userCertInstalled = installedAsUser,
            trustState = trustState,
            expectedHashFileName = expectedHashFile
        )
    }

    suspend fun installOrUpdateModule(
        context: Context,
        caManager: RootCaManager
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val artifact = caManager.exportMagiskModule()
            val cacheZip = File(context.cacheDir, MagiskCaModuleBuilder.MODULE_ZIP_NAME)
            cacheZip.writeBytes(artifact.zipBytes)
            try {
                val res = runSu(buildInstallScript(cacheZip.absolutePath), timeoutMs = CMD_TIMEOUT_MS)
                if (!res.ok) {
                    error(
                        res.combinedError.ifBlank {
                            "Module install failed (exit=${res.exitCode}). Export the ZIP and flash it manually in Magisk / KernelSU (SukiSU) / APatch."
                        }
                    )
                }
                res.stdout.ifBlank { "Module installed via official CLI (${artifact.hashFileName})" }
            } finally {
                runCatching { cacheZip.delete() }
            }
        }
    }

    suspend fun uninstallModule(): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val res = runSu(buildUninstallScript(), timeoutMs = CMD_TIMEOUT_MS)
            if (!res.ok) {
                error(res.combinedError.ifBlank { "Uninstall failed (exit=${res.exitCode})" })
            }
            res.stdout.ifBlank { "Module marked for removal." }
        }
    }

    /**
     * Reboots device via Root. MUST only be called after explicit user confirmation.
     */
    suspend fun rebootDevice(): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val res = runSu("svc power reboot || reboot", timeoutMs = 5_000L)
            if (res.timedOut) return@runCatching
            if (!res.ok) error(res.combinedError.ifBlank { "Reboot failed (exit=${res.exitCode})" })
        }
    }

    internal fun buildDetectionScript(hashFile: String): String = MagiskCaModuleBuilder.normalizeLf(
        """
        UID_VAL="${'$'}(id -u 2>/dev/null || echo '')"
        echo "UID=${'$'}UID_VAL"
        [ "${'$'}UID_VAL" = "0" ] || exit 0

        ${shellManagerResolverSnippet()}

        echo "MGR_KIND=${'$'}MGR_KIND"
        echo "MGR_BIN=${'$'}MGR_BIN"
        echo "MGR_VER=${'$'}MGR_VER"
        if [ -n "${'$'}MAGISK_PATH" ]; then
          echo "MAGISK_PATH=${'$'}MAGISK_PATH"
        fi

        STATE="NONE"
        ACTIVE_DIR=""
        UPDATE_FLAG=0
        if [ -f "$MODULE_UPDATE_DIR/module.prop" ]; then
          STATE="UPDATE"
          ACTIVE_DIR="$MODULE_UPDATE_DIR"
          UPDATE_FLAG=1
        elif [ -f "$MODULE_DIR/module.prop" ]; then
          STATE="INSTALLED"
          ACTIVE_DIR="$MODULE_DIR"
        fi
        [ -f "$MODULE_DIR/update" ] && UPDATE_FLAG=1

        REMOVE_FLAG=0
        if [ -f "$MODULE_DIR/remove" ] || { [ -n "${'$'}ACTIVE_DIR" ] && [ -f "${'$'}ACTIVE_DIR/remove" ]; }; then
          REMOVE_FLAG=1
        fi

        DISABLED_FLAG=0
        if [ -f "$MODULE_DIR/disable" ] || { [ -n "${'$'}ACTIVE_DIR" ] && [ -f "${'$'}ACTIVE_DIR/disable" ]; }; then
          DISABLED_FLAG=1
        fi

        echo "STATE=${'$'}STATE"
        echo "REMOVE=${'$'}REMOVE_FLAG"
        echo "DISABLED=${'$'}DISABLED_FLAG"
        echo "UPDATE_FLAG=${'$'}UPDATE_FLAG"

        CERT_FILE=""
        if [ -n "${'$'}ACTIVE_DIR" ]; then
          CERT_FILE="${'$'}ACTIVE_DIR/system/etc/security/cacerts/$hashFile"
        fi
        if [ -n "${'$'}CERT_FILE" ] && [ -f "${'$'}CERT_FILE" ]; then
          echo "HASH_EXISTS=1"
          echo "PEM_BEGIN"
          cat "${'$'}CERT_FILE"
          echo "PEM_END"
        else
          echo "HASH_EXISTS=0"
        fi
        """.trimIndent()
    )

    internal fun buildInstallScript(zipAbsolutePath: String): String {
        val safeZip = shellSingleQuote(zipAbsolutePath)
        return MagiskCaModuleBuilder.normalizeLf(
            """
            ${shellManagerResolverSnippet()}
            case "${'$'}MGR_KIND" in
              SUKISU|KERNELSU)
                exec "${'$'}MGR_BIN" module install $safeZip
                ;;
              APATCH)
                exec "${'$'}MGR_BIN" module install $safeZip
                ;;
              MAGISK)
                exec "${'$'}MGR_BIN" --install-module $safeZip
                ;;
              *)
                echo "No supported official root manager CLI found (ksud / apd / magisk). Export the ZIP and flash manually." >&2
                exit 2
                ;;
            esac
            """.trimIndent()
        )
    }

    internal fun buildUninstallScript(): String = MagiskCaModuleBuilder.normalizeLf(
        """
        ${shellManagerResolverSnippet()}
        case "${'$'}MGR_KIND" in
          SUKISU|KERNELSU)
            exec "${'$'}MGR_BIN" module uninstall ${MagiskCaModuleBuilder.MODULE_ID}
            ;;
          APATCH)
            exec "${'$'}MGR_BIN" module uninstall ${MagiskCaModuleBuilder.MODULE_ID}
            ;;
          MAGISK)
            if [ -d "$MODULE_UPDATE_DIR" ]; then
              rm -rf "$MODULE_UPDATE_DIR"
            fi
            if [ -d "$MODULE_DIR" ]; then
              touch "$MODULE_DIR/remove"
              echo "Module marked for removal on next reboot."
            else
              echo "Module is not installed."
            fi
            ;;
          *)
            echo "No supported official root manager CLI found (ksud / apd / magisk). Remove the module inside your manager app." >&2
            exit 2
            ;;
        esac
        """.trimIndent()
    )

    /**
     * Resolves manager CLI in official priority order: KernelSU/SukiSU -> APatch -> Magisk.
     * Prioritizing ksud/apd avoids misclassifying devices migrated from Magisk with stale wrappers.
     */
    private fun shellManagerResolverSnippet(): String = MagiskCaModuleBuilder.normalizeLf(
        """
        MGR_KIND="GENERIC"
        MGR_BIN=""
        MGR_VER=""
        MAGISK_PATH=""

        # 1. KernelSU / SukiSU (official /data/adb/ksud & /data/adb/ksu/bin/ksud)
        for cand in /data/adb/ksud /data/adb/ksu/bin/ksud "${'$'}(command -v ksud 2>/dev/null || true)"; do
          if [ -n "${'$'}cand" ] && [ -x "${'$'}cand" ]; then
            MGR_BIN="${'$'}cand"
            MGR_VER="${'$'}("${'$'}cand" -V 2>/dev/null || "${'$'}cand" --version 2>/dev/null || true)"
            MGR_VER="${'$'}(printf '%s\n' "${'$'}MGR_VER" | head -n 1)"
            if printf '%s' "${'$'}MGR_VER" | grep -iq "sukisu" || [ -e /data/adb/ksu/.sukisu ]; then
              MGR_KIND="SUKISU"
            else
              MGR_KIND="KERNELSU"
            fi
            break
          fi
        done

        # 2. APatch (official /data/adb/apd & /data/adb/ap/bin/apd)
        if [ "${'$'}MGR_KIND" = "GENERIC" ]; then
          for cand in /data/adb/apd /data/adb/ap/bin/apd "${'$'}(command -v apd 2>/dev/null || true)"; do
            if [ -n "${'$'}cand" ] && [ -x "${'$'}cand" ]; then
              MGR_BIN="${'$'}cand"
              MGR_VER="${'$'}("${'$'}cand" -V 2>/dev/null || "${'$'}cand" --version 2>/dev/null || true)"
              MGR_VER="${'$'}(printf '%s\n' "${'$'}MGR_VER" | head -n 1)"
              MGR_KIND="APATCH"
              break
            fi
          done
        fi

        # 3. Magisk (PATH, /debug_ramdisk/magisk, /sbin/magisk, /data/adb/magisk/magisk)
        if [ "${'$'}MGR_KIND" = "GENERIC" ]; then
          for cand in "${'$'}(command -v magisk 2>/dev/null || true)" /debug_ramdisk/magisk /sbin/magisk /data/adb/magisk/magisk; do
            if [ -n "${'$'}cand" ] && [ -x "${'$'}cand" ]; then
              MGR_BIN="${'$'}cand"
              MGR_VER="${'$'}("${'$'}cand" -v 2>/dev/null || "${'$'}cand" -V 2>/dev/null || true)"
              MGR_VER="${'$'}(printf '%s\n' "${'$'}MGR_VER" | head -n 1)"
              MAGISK_PATH="${'$'}("${'$'}cand" --path 2>/dev/null || true)"
              MGR_KIND="MAGISK"
              break
            fi
          done
        fi
        """.trimIndent()
    )

    internal fun parseProbeOutput(stdout: String): ParsedProbeOutput {
        val text = MagiskCaModuleBuilder.normalizeLf(stdout)
        val kv = HashMap<String, String>()
        var inPem = false
        val pemLines = ArrayList<String>()
        for (line in text.lineSequence()) {
            when {
                line == "PEM_BEGIN" -> inPem = true
                line == "PEM_END" -> inPem = false
                inPem -> pemLines.add(line)
                else -> {
                    val eq = line.indexOf('=')
                    if (eq > 0) {
                        kv[line.substring(0, eq).trim()] = line.substring(eq + 1).trim()
                    }
                }
            }
        }
        val isRoot = kv["UID"] == "0"
        val kind = when (kv["MGR_KIND"]?.uppercase()) {
            "SUKISU" -> RootManagerKind.SUKISU
            "KERNELSU" -> RootManagerKind.KERNELSU
            "APATCH" -> RootManagerKind.APATCH
            "MAGISK" -> RootManagerKind.MAGISK
            else -> if (isRoot) RootManagerKind.GENERIC_ROOT else RootManagerKind.NONE
        }
        val state = kv["STATE"].orEmpty()
        val moduleInstalled = state == "INSTALLED" || state == "UPDATE"
        val pemText = if (kv["HASH_EXISTS"] == "1" && pemLines.isNotEmpty()) pemLines.joinToString("\n") else null
        return ParsedProbeOutput(
            isRoot = isRoot,
            rootManager = kind,
            managerVersion = kv["MGR_VER"]?.takeIf { it.isNotBlank() },
            managerBinaryPath = kv["MGR_BIN"]?.takeIf { it.isNotBlank() },
            moduleInstalled = moduleInstalled,
            moduleDisabled = kv["DISABLED"] == "1",
            modulePendingRemove = kv["REMOVE"] == "1",
            modulePendingUpdate = kv["UPDATE_FLAG"] == "1" || state == "UPDATE",
            pemText = pemText
        )
    }

    internal fun isUnsupportedMountMasterError(stderr: String): Boolean {
        val lower = stderr.lowercase()
        return lower.contains("mount-master") ||
            lower.contains("unrecognized option") ||
            lower.contains("unknown option") ||
            lower.contains("invalid option") ||
            lower.contains("illegal option")
    }

    private fun loadExpectedCa(caManager: RootCaManager): Triple<X509Certificate, String, String>? =
        runCatching {
            val cert = caManager.ensureLoaded().first
            Triple(
                cert,
                MagiskCaModuleBuilder.subjectHashOldFileName(cert),
                MagiskCaModuleBuilder.sha256Fingerprint(cert.encoded)
            )
        }.getOrNull()

    /**
     * Checks AndroidCAStore strictly separating `system:` entries from `user:` entries.
     * Returns Pair(trustedInSystemStore, installedInUserStore).
     */
    private fun checkAndroidCaStore(expectedSha256: String): Pair<Boolean, Boolean> = runCatching {
        val ks = KeyStore.getInstance("AndroidCAStore")
        ks.load(null, null)
        val aliases = ks.aliases()
        var inSystem = false
        var inUser = false
        while (aliases.hasMoreElements()) {
            val alias = aliases.nextElement() ?: continue
            val isSystemAlias = alias.startsWith("system:")
            val isUserAlias = alias.startsWith("user:")
            if (!isSystemAlias && !isUserAlias) continue
            val cert = ks.getCertificate(alias) as? X509Certificate ?: continue
            if (MagiskCaModuleBuilder.sha256Fingerprint(cert.encoded) == expectedSha256) {
                if (isSystemAlias) inSystem = true else inUser = true
            }
        }
        inSystem to inUser
    }.getOrDefault(false to false)

    private fun matchesCertFingerprint(pemText: String, expectedSha256: String): Boolean {
        if (pemText.isBlank()) return false
        return runCatching {
            val cf = CertificateFactory.getInstance("X.509")
            val cert = cf.generateCertificate(ByteArrayInputStream(pemText.toByteArray(Charsets.UTF_8))) as X509Certificate
            MagiskCaModuleBuilder.sha256Fingerprint(cert.encoded) == expectedSha256
        }.getOrDefault(false)
    }

    private fun runSu(command: String, timeoutMs: Long = CMD_TIMEOUT_MS): ShellResult {
        // Primary: $PATH `su --mount-master -c <cmd>` (official libsu / Magisk / KSU / APatch convention)
        val primary = execProcess(listOf("su", "--mount-master", "-c", command), timeoutMs)
        if (primary.ok || primary.timedOut) return primary

        if (!primary.execNotFound) {
            if (isUnsupportedMountMasterError(primary.stderr)) {
                return execProcess(listOf("su", "-c", command), timeoutMs)
            }
            return primary
        }

        // Only if bare `su` returned ENOENT, try well-known non-/data/adb absolute fallbacks
        for (suPath in ENOENT_SU_FALLBACKS) {
            val mm = execProcess(listOf(suPath, "--mount-master", "-c", command), timeoutMs)
            if (mm.execNotFound) continue
            if (mm.ok || mm.timedOut) return mm
            if (isUnsupportedMountMasterError(mm.stderr)) {
                return execProcess(listOf(suPath, "-c", command), timeoutMs)
            }
            return mm
        }

        return primary
    }

    private fun execProcess(argv: List<String>, timeoutMs: Long): ShellResult {
        val proc = try {
            ProcessBuilder(argv)
                .redirectErrorStream(false)
                .start()
        } catch (e: IOException) {
            val msg = e.message.orEmpty()
            val enoent = msg.contains("ENOENT", ignoreCase = true) ||
                msg.contains("error=2", ignoreCase = true) ||
                msg.contains("No such file", ignoreCase = true)
            return ShellResult(exitCode = -1, stdout = "", stderr = msg, execNotFound = enoent)
        } catch (e: Exception) {
            return ShellResult(exitCode = -1, stdout = "", stderr = e.message ?: "su execution failed")
        }

        val outBuf = StringBuilder()
        val errBuf = StringBuilder()
        val outThread = thread(isDaemon = true) {
            drainStream(proc.inputStream, outBuf)
        }
        val errThread = thread(isDaemon = true) {
            drainStream(proc.errorStream, errBuf)
        }

        val finished = runCatching { proc.waitFor(timeoutMs, TimeUnit.MILLISECONDS) }.getOrDefault(false)
        if (!finished) {
            runCatching { proc.destroyForcibly() }
            runCatching { outThread.join(500) }
            runCatching { errThread.join(500) }
            return ShellResult(
                exitCode = -1,
                stdout = outBuf.toString().trim(),
                stderr = "Command timed out",
                timedOut = true
            )
        }
        runCatching { outThread.join(1000) }
        runCatching { errThread.join(1000) }
        return ShellResult(
            exitCode = proc.exitValue(),
            stdout = outBuf.toString().trim(),
            stderr = errBuf.toString().trim()
        )
    }

    private fun drainStream(stream: java.io.InputStream, target: StringBuilder) {
        runCatching {
            stream.bufferedReader(Charsets.UTF_8).use { br ->
                val chunk = CharArray(1024)
                while (true) {
                    val n = br.read(chunk)
                    if (n < 0) break
                    if (target.length < 32_768) {
                        target.append(chunk, 0, minOf(n, 32_768 - target.length))
                    }
                }
            }
        }
    }

    private fun shellSingleQuote(value: String): String =
        "'" + value.replace("'", "'\\''") + "'"
}
