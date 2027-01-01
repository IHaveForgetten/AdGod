package com.adgod.core.model

import kotlinx.serialization.Serializable
import java.io.ByteArrayOutputStream
import java.net.URI
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

@Serializable
data class WebDavSyncScope(
    val subscriptions: Boolean = true,
    val userRules: Boolean = true,
    val allowlist: Boolean = true,
    val dnsFilters: Boolean = true,
    val dnsUserRules: Boolean = true,
    // Disabled by default to avoid DNS loop when Desktop/Android point to a LAN AdGod Home instance.
    val dnsUpstreams: Boolean = false,
    val stealth: Boolean = true
)

@Serializable
data class WebDavSettings(
    val enabled: Boolean = false,
    val serverUrl: String = "",
    val username: String = "",
    val password: String = "",
    val remoteDir: String = "/AdGod",
    val allowInsecureTls: Boolean = false,
    val encryptionPassword: String = "",
    val autoBackupEnabled: Boolean = false,
    val autoBackupIntervalHours: Int = 24,
    val maxRemoteBackups: Int = 10,
    val lastBackupAt: String? = null,
    val lastBackupStatus: String? = null,
    val lastBackupError: String? = null,
    // Bidirectional smart sync extension (PROTOCOL.md §11.1) — backward-compatible defaults.
    val syncEnabled: Boolean = false,
    val syncIntervalMinutes: Int = 15,
    val syncDeviceId: String = "",
    val syncScope: WebDavSyncScope = WebDavSyncScope(),
    val lastSyncAt: String? = null,
    val lastSyncStatus: String? = null,
    val lastSyncError: String? = null,
    val lastSyncRevision: Long = 0L,
    val lastSyncEtag: String? = null
)

@Serializable
data class WebDavRemoteBackup(
    val fileName: String,
    val sourceApp: String,
    val encrypted: Boolean,
    val sizeBytes: Long = 0L,
    val lastModified: String? = null
)

object WebDavPaths {
    val ALLOWED_SOURCE_APPS = setOf("desktop", "macos", "android", "ios", "home")
    val BACKUP_FILE_REGEX = Regex(
        "^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\\.adgod\\.enc)?\\.json$"
    )
    private val UTC_STAMP_FORMATTER: DateTimeFormatter =
        DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss").withZone(ZoneOffset.UTC)

    const val MAX_REMOTE_BACKUPS_LIMIT = 100
    const val SYNC_STATE_PLAIN_FILE = "adgod-sync-state.json"
    const val SYNC_STATE_ENCRYPTED_FILE = "adgod-sync-state.adgod.enc.json"
    const val MIN_SYNC_INTERVAL_MINUTES = 5
    const val MAX_SYNC_INTERVAL_MINUTES = 1440
    const val MAX_SYNC_DOWNLOAD_BYTES = 32 * 1024 * 1024

    fun clampSyncIntervalMinutes(value: Int): Int =
        value.coerceIn(MIN_SYNC_INTERVAL_MINUTES, MAX_SYNC_INTERVAL_MINUTES)

    fun buildSyncFileName(encrypted: Boolean): String =
        if (encrypted) SYNC_STATE_ENCRYPTED_FILE else SYNC_STATE_PLAIN_FILE

    fun isAllowedSyncFileName(fileName: String): Boolean =
        fileName == SYNC_STATE_PLAIN_FILE || fileName == SYNC_STATE_ENCRYPTED_FILE

    fun buildRemoteSyncFileUrl(serverUrl: String, remoteDir: String, encrypted: Boolean): String {
        val dirUrl = buildRemoteDirUrl(serverUrl, remoteDir)
        return "$dirUrl${buildSyncFileName(encrypted)}"
    }

    fun remoteFingerprint(serverUrl: String, remoteDir: String): String =
        "${normalizeServerUrl(serverUrl).getOrThrow()}|${normalizeRemoteDir(remoteDir).getOrThrow()}"

    fun normalizeServerUrl(raw: String): Result<String> = runCatching {
        val clean = raw.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        require(clean.isNotEmpty()) { "WebDAV server URL is required" }
        require(!clean.contains('\\')) { "WebDAV server URL must not contain backslashes" }
        require(clean.none { it.isISOControl() || it.isWhitespace() }) {
            "WebDAV server URL must not contain whitespace or control characters"
        }
        val uri = runCatching { URI(clean) }.getOrElse {
            error("Invalid WebDAV server URL: $clean")
        }
        val scheme = uri.scheme?.lowercase().orEmpty()
        require(scheme == "http" || scheme == "https") {
            "WebDAV server URL scheme must be http or https"
        }
        require(!uri.host.isNullOrBlank()) { "WebDAV server URL is missing host" }
        require(uri.rawQuery == null && uri.rawFragment == null) {
            "WebDAV server URL must not contain query parameters or fragments"
        }
        clean.trimEnd('/')
    }

    fun normalizeRemoteDir(raw: String): Result<String> = runCatching {
        val clean = raw.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
        require(!clean.contains('\\')) { "Remote directory must not contain backslashes" }
        require(clean.none { it.isISOControl() }) { "Remote directory must not contain control characters" }
        require(!clean.contains('?') && !clean.contains('#')) {
            "Remote directory must not contain '?' or '#'"
        }
        if (clean.isEmpty() || clean == "/") return@runCatching "/"
        val segments = clean.split('/').filter { it.isNotEmpty() }
        val normalized = ArrayList<String>(segments.size)
        for (seg in segments) {
            val decoded = percentDecodePathSegment(seg)
            require(seg != ".." && seg != "." && decoded != ".." && decoded != ".") {
                "Remote directory must not contain path traversal segments"
            }
            require(!decoded.contains('/') && !decoded.contains('\\') && !decoded.contains('\u0000')) {
                "Remote directory segment contains illegal characters"
            }
            normalized.add(decoded)
        }
        if (normalized.isEmpty()) "/" else "/" + normalized.joinToString("/")
    }

    fun remoteDirSegments(remoteDir: String): List<String> {
        val normalized = normalizeRemoteDir(remoteDir).getOrThrow()
        return if (normalized == "/") emptyList() else normalized.trim('/').split('/').filter { it.isNotEmpty() }
    }

    fun buildRemoteDirUrl(serverUrl: String, remoteDir: String): String {
        val base = normalizeServerUrl(serverUrl).getOrThrow()
        val segments = remoteDirSegments(remoteDir)
        return if (segments.isEmpty()) {
            "$base/"
        } else {
            "$base/${segments.joinToString("/") { encodePathSegment(it) }}/"
        }
    }

    fun buildRemoteFileUrl(serverUrl: String, remoteDir: String, fileName: String): String {
        require(isSafeBackupFileName(fileName)) { "Invalid backup file name: $fileName" }
        val dirUrl = buildRemoteDirUrl(serverUrl, remoteDir)
        return "$dirUrl$fileName"
    }

    fun buildBackupFileName(
        sourceApp: String = "android",
        encrypted: Boolean = false,
        instant: Instant = Instant.now()
    ): String {
        val app = sourceApp.trim().lowercase()
        require(app in ALLOWED_SOURCE_APPS) { "Unsupported sourceApp: $sourceApp" }
        val stamp = UTC_STAMP_FORMATTER.format(instant)
        val suffix = if (encrypted) ".adgod.enc.json" else ".json"
        return "adgod-backup-$app-$stamp$suffix"
    }

    fun isSafeBackupFileName(fileName: String): Boolean {
        if (fileName.isEmpty() || fileName.contains('/') || fileName.contains('\\') || fileName.contains("..")) {
            return false
        }
        if (fileName.any { it.isISOControl() }) return false
        return BACKUP_FILE_REGEX.matches(fileName)
    }

    fun parseBackupFileName(fileName: String): WebDavRemoteBackup? {
        if (!isSafeBackupFileName(fileName)) return null
        val match = BACKUP_FILE_REGEX.matchEntire(fileName) ?: return null
        val sourceApp = match.groupValues[1]
        val encrypted = match.groupValues[3].isNotEmpty()
        return WebDavRemoteBackup(
            fileName = fileName,
            sourceApp = sourceApp,
            encrypted = encrypted
        )
    }

    fun decodeAndParseBackupFileName(rawSegment: String): WebDavRemoteBackup? {
        if (rawSegment.isBlank()) return null
        val lower = rawSegment.lowercase()
        if (lower.contains("%2f") || lower.contains("%5c") || lower.contains("..")) return null
        val decoded = runCatching { percentDecodePathSegment(rawSegment) }.getOrNull() ?: return null
        if (decoded == "." || decoded == ".." || decoded.contains('/') || decoded.contains('\\')) return null
        return parseBackupFileName(decoded)
    }

    fun clampMaxRemoteBackups(value: Int): Int = value.coerceIn(0, MAX_REMOTE_BACKUPS_LIMIT)

    fun isLocalOrLanUrl(url: String): Boolean {
        val host = runCatching { URI(url).host }.getOrNull()
            ?.trim('[', ']')
            ?.lowercase()
            .orEmpty()
        if (host.isEmpty()) return false
        if (host == "localhost" || host.endsWith(".local") || host == "::1" || host == "0:0:0:0:0:0:0:1") {
            return true
        }
        if (host.startsWith("fc") || host.startsWith("fd") || host.startsWith("fe80:")) {
            return true
        }
        val parts = host.split('.')
        if (parts.size == 4) {
            val octets = parts.map { it.toIntOrNull() ?: return false }
            if (octets.any { it !in 0..255 }) return false
            val (a, b) = octets[0] to octets[1]
            return a == 127 ||
                a == 10 ||
                (a == 172 && b in 16..31) ||
                (a == 192 && b == 168) ||
                (a == 169 && b == 254)
        }
        return false
    }

    fun percentDecodePathSegment(input: String): String {
        val out = ByteArrayOutputStream(input.length)
        var i = 0
        while (i < input.length) {
            val ch = input[i]
            if (ch == '%' && i + 2 < input.length) {
                val hi = input[i + 1].digitToIntOrNull(16)
                val lo = input[i + 2].digitToIntOrNull(16)
                if (hi != null && lo != null) {
                    out.write((hi shl 4) or lo)
                    i += 3
                    continue
                }
            }
            out.write(ch.toString().toByteArray(Charsets.UTF_8))
            i += 1
        }
        return String(out.toByteArray(), Charsets.UTF_8)
    }

    fun encodePathSegment(segment: String): String {
        val bytes = segment.toByteArray(Charsets.UTF_8)
        val sb = StringBuilder(bytes.size)
        for (b in bytes) {
            val c = b.toInt() and 0xFF
            val unreserved = (c in 'A'.code..'Z'.code) ||
                (c in 'a'.code..'z'.code) ||
                (c in '0'.code..'9'.code) ||
                c == '-'.code || c == '.'.code || c == '_'.code || c == '~'.code
            if (unreserved) {
                sb.append(c.toChar())
            } else {
                sb.append('%')
                sb.append(HEX[(c ushr 4) and 0x0F])
                sb.append(HEX[c and 0x0F])
            }
        }
        return sb.toString()
    }

    private val HEX = charArrayOf('0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F')
}
