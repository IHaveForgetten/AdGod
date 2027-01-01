package com.adgod.core.net.webdav

import com.adgod.core.model.WebDavPaths
import com.adgod.core.model.WebDavRemoteBackup
import com.adgod.core.model.WebDavSettings
import com.adgod.core.net.dns.InsecureTlsHelper
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.dns.openProtectedTcpSocket
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Credentials
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.w3c.dom.Element
import org.w3c.dom.Node
import org.xml.sax.InputSource
import java.io.StringReader
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.Socket
import java.net.URI
import java.time.Instant
import java.util.concurrent.TimeUnit
import javax.net.SocketFactory
import javax.xml.parsers.DocumentBuilderFactory

data class WebDavUploadResult(
    val fileName: String,
    val encrypted: Boolean,
    val sizeBytes: Long,
    val uploadedAt: String,
    val prunedFiles: List<String> = emptyList()
)

internal data class RawSyncGetResult(
    val code: Int,
    val body: String,
    val etag: String?
)

internal data class RawSyncPutResult(
    val code: Int,
    val etag: String?
)

private class WebDavProtectingSocketFactory(
    private val protector: SocketProtector
) : SocketFactory() {
    override fun createSocket(): Socket = openProtectedTcpSocket(protector)
    override fun createSocket(host: String, port: Int): Socket =
        createSocket().apply { connect(InetSocketAddress(host, port), 10_000) }

    override fun createSocket(host: String, port: Int, localHost: InetAddress, localPort: Int): Socket =
        createSocket().apply {
            if (!isBound) bind(InetSocketAddress(localHost, localPort))
            connect(InetSocketAddress(host, port), 10_000)
        }

    override fun createSocket(host: InetAddress, port: Int): Socket =
        createSocket().apply { connect(InetSocketAddress(host, port), 10_000) }

    override fun createSocket(address: InetAddress, port: Int, localAddress: InetAddress, localPort: Int): Socket =
        createSocket().apply {
            if (!isBound) bind(InetSocketAddress(localAddress, localPort))
            connect(InetSocketAddress(address, port), 10_000)
        }
}

/**
 * OkHttp-based WebDAV client aligned with PROTOCOL.md §10.2 & §10.4.
 * Supports PROPFIND (Depth 1), recursive MKCOL, PUT, GET, DELETE, Basic Auth,
 * namespace/case-insensitive XML parsing, LAN direct routing, per-connection self-signed TLS,
 * and same-app retention cleanup.
 */
class WebDavClient(
    private val protector: SocketProtector = SocketProtector.NOOP
) {
    private val xmlMediaType = "application/xml; charset=utf-8".toMediaType()
    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()
    private val socketFactory = WebDavProtectingSocketFactory(protector)

    private val propfindBody = """
        <?xml version="1.0" encoding="utf-8" ?>
        <d:propfind xmlns:d="DAV:">
          <d:prop>
            <d:resourcetype/>
            <d:getcontentlength/>
            <d:getlastmodified/>
          </d:prop>
        </d:propfind>
    """.trimIndent()

    suspend fun testConnection(settings: WebDavSettings): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val dirUrl = WebDavPaths.buildRemoteDirUrl(serverUrl, settings.remoteDir)
            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = false)

            val dirCode = executePropfind(client, dirUrl, depth = "0", settings).first
            if (dirCode == 200 || dirCode == 207) return@runCatching
            if (dirCode == 401 || dirCode == 403) error("HTTP $dirCode (authentication failed)")
            if (dirCode == 404) {
                val rootCode = executePropfind(client, "$serverUrl/", depth = "0", settings).first
                if (rootCode == 200 || rootCode == 207) return@runCatching
                if (rootCode == 401 || rootCode == 403) error("HTTP $rootCode (authentication failed)")
                error("HTTP $rootCode")
            }
            error("HTTP $dirCode")
        }
    }

    suspend fun ensureRemoteDir(settings: WebDavSettings): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val segments = WebDavPaths.remoteDirSegments(settings.remoteDir)
            if (segments.isEmpty()) return@runCatching

            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = false)
            var currentPath = ""
            for (segment in segments) {
                currentPath += "/${WebDavPaths.encodePathSegment(segment)}"
                val url = "$serverUrl$currentPath/"
                val req = applyAuth(
                    Request.Builder().url(url).method("MKCOL", ByteArray(0).toRequestBody(null)),
                    settings
                ).build()
                client.newCall(req).execute().use { resp ->
                    val ok = resp.code in MKCOL_READY_CODES
                    if (!ok) error("MKCOL failed at $currentPath/: HTTP ${resp.code}")
                }
            }
        }
    }

    suspend fun uploadBackup(
        settings: WebDavSettings,
        plaintextPayloadJson: String,
        sourceApp: String = "android",
        instant: Instant = Instant.now()
    ): Result<WebDavUploadResult> = withContext(Dispatchers.IO) {
        runCatching {
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val cleanSource = sourceApp.trim().lowercase()
            require(cleanSource in WebDavPaths.ALLOWED_SOURCE_APPS) {
                "Unsupported sourceApp: $sourceApp"
            }

            ensureRemoteDir(settings).getOrThrow()

            val encrypted = settings.encryptionPassword.isNotEmpty()
            val uploadContent = if (encrypted) {
                WebDavCrypto.encrypt(
                    plaintext = plaintextPayloadJson,
                    password = settings.encryptionPassword,
                    sourceApp = cleanSource,
                    exportedAt = instant.toString()
                ).getOrThrow()
            } else {
                plaintextPayloadJson
            }
            val uploadBytes = uploadContent.toByteArray(Charsets.UTF_8)
            val fileName = WebDavPaths.buildBackupFileName(
                sourceApp = cleanSource,
                encrypted = encrypted,
                instant = instant
            )
            val fileUrl = WebDavPaths.buildRemoteFileUrl(serverUrl, settings.remoteDir, fileName)
            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = true)

            val req = applyAuth(
                Request.Builder()
                    .url(fileUrl)
                    .put(uploadBytes.toRequestBody(jsonMediaType)),
                settings
            ).build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    if (resp.code == 401 || resp.code == 403) error("HTTP ${resp.code} (authentication failed)")
                    error("PUT failed: HTTP ${resp.code}")
                }
            }

            val maxKeep = WebDavPaths.clampMaxRemoteBackups(settings.maxRemoteBackups)
            val pruned = if (maxKeep > 0) {
                pruneOldBackups(settings, cleanSource, maxKeep)
            } else {
                emptyList()
            }

            WebDavUploadResult(
                fileName = fileName,
                encrypted = encrypted,
                sizeBytes = uploadBytes.size.toLong(),
                uploadedAt = instant.toString(),
                prunedFiles = pruned
            )
        }
    }

    suspend fun listBackups(settings: WebDavSettings): Result<List<WebDavRemoteBackup>> = withContext(Dispatchers.IO) {
        runCatching {
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val dirUrl = WebDavPaths.buildRemoteDirUrl(serverUrl, settings.remoteDir)
            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = false)
            val (code, body) = executePropfind(client, dirUrl, depth = "1", settings)
            if (code == 404) return@runCatching emptyList()
            if (code == 401 || code == 403) error("HTTP $code (authentication failed)")
            if (code != 200 && code != 207) error("PROPFIND failed: HTTP $code")
            parsePropfindXml(body, dirUrl)
        }
    }

    suspend fun downloadBackup(settings: WebDavSettings, fileName: String): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            require(WebDavPaths.isSafeBackupFileName(fileName)) {
                "Invalid backup file name: $fileName"
            }
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val fileUrl = WebDavPaths.buildRemoteFileUrl(serverUrl, settings.remoteDir, fileName)
            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = true)
            val req = applyAuth(Request.Builder().url(fileUrl).get(), settings).build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    if (resp.code == 401 || resp.code == 403) error("HTTP ${resp.code} (authentication failed)")
                    error("GET failed: HTTP ${resp.code}")
                }
                resp.body?.string().orEmpty()
            }
        }
    }

    suspend fun deleteBackup(settings: WebDavSettings, fileName: String): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            require(WebDavPaths.isSafeBackupFileName(fileName)) {
                "Invalid backup file name: $fileName"
            }
            val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
            val fileUrl = WebDavPaths.buildRemoteFileUrl(serverUrl, settings.remoteDir, fileName)
            val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = false)
            val req = applyAuth(Request.Builder().url(fileUrl).delete(), settings).build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    if (resp.code == 401 || resp.code == 403) error("HTTP ${resp.code} (authentication failed)")
                    error("DELETE failed: HTTP ${resp.code}")
                }
            }
        }
    }

    internal suspend fun getRawSyncFile(
        settings: WebDavSettings,
        fileName: String,
        maxBytes: Int = WebDavPaths.MAX_SYNC_DOWNLOAD_BYTES
    ): RawSyncGetResult = withContext(Dispatchers.IO) {
        require(WebDavPaths.isAllowedSyncFileName(fileName)) { "Disallowed sync file name: $fileName" }
        val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
        val fileUrl = WebDavPaths.buildRemoteDirUrl(serverUrl, settings.remoteDir) + fileName
        val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = true)
        val req = applyAuth(Request.Builder().url(fileUrl).get(), settings).build()
        client.newCall(req).execute().use { resp ->
            if (resp.code == 404) {
                return@withContext RawSyncGetResult(404, "", null)
            }
            if (resp.code == 401 || resp.code == 403) {
                error("HTTP ${resp.code} (authentication failed)")
            }
            if (!resp.isSuccessful) {
                error("GET $fileName failed: HTTP ${resp.code}")
            }
            val contentLength = resp.body?.contentLength() ?: -1L
            if (contentLength > maxBytes.toLong()) {
                error("Sync file exceeds maximum allowed size ($maxBytes bytes)")
            }
            val bytes = resp.body?.byteStream()?.use { stream ->
                readBoundedBytes(stream, maxBytes)
            } ?: ByteArray(0)
            val etag = resp.header("ETag")?.trim()?.takeIf { it.isNotEmpty() }
            RawSyncGetResult(resp.code, String(bytes, Charsets.UTF_8), etag)
        }
    }

    internal suspend fun putRawSyncFile(
        settings: WebDavSettings,
        fileName: String,
        content: String,
        ifMatchEtag: String?
    ): RawSyncPutResult = withContext(Dispatchers.IO) {
        require(WebDavPaths.isAllowedSyncFileName(fileName)) { "Disallowed sync file name: $fileName" }
        val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
        val fileUrl = WebDavPaths.buildRemoteDirUrl(serverUrl, settings.remoteDir) + fileName
        val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = true)
        val reqBuilder = applyAuth(
            Request.Builder()
                .url(fileUrl)
                .put(content.toByteArray(Charsets.UTF_8).toRequestBody(jsonMediaType)),
            settings
        )
        if (!ifMatchEtag.isNullOrBlank()) {
            reqBuilder.header("If-Match", ifMatchEtag.trim())
        }
        client.newCall(reqBuilder.build()).execute().use { resp ->
            val etag = resp.header("ETag")?.trim()?.takeIf { it.isNotEmpty() }
            RawSyncPutResult(resp.code, etag)
        }
    }

    internal suspend fun deleteRawSyncFile(
        settings: WebDavSettings,
        fileName: String
    ): Int = withContext(Dispatchers.IO) {
        require(WebDavPaths.isAllowedSyncFileName(fileName)) { "Disallowed sync file name: $fileName" }
        val serverUrl = WebDavPaths.normalizeServerUrl(settings.serverUrl).getOrThrow()
        val fileUrl = WebDavPaths.buildRemoteDirUrl(serverUrl, settings.remoteDir) + fileName
        val client = buildHttpClient(serverUrl, settings.allowInsecureTls, followRedirects = false)
        val req = applyAuth(Request.Builder().url(fileUrl).delete(), settings).build()
        client.newCall(req).execute().use { it.code }
    }

    private fun readBoundedBytes(stream: java.io.InputStream, maxBytes: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(16 * 1024)
        var total = 0
        while (true) {
            val n = stream.read(buf)
            if (n < 0) break
            total += n
            if (total > maxBytes) {
                error("Sync file exceeds maximum allowed size ($maxBytes bytes)")
            }
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    private suspend fun pruneOldBackups(
        settings: WebDavSettings,
        sourceApp: String,
        maxKeep: Int
    ): List<String> {
        val entries = listBackups(settings).getOrNull() ?: return emptyList()
        // Only prune backups from the exact same sourceApp; never delete other platforms' backups.
        val stale = entries
            .filter { it.sourceApp == sourceApp }
            .sortedByDescending { it.fileName }
            .drop(maxKeep)
        val deleted = ArrayList<String>()
        for (entry in stale) {
            if (deleteBackup(settings, entry.fileName).isSuccess) {
                deleted.add(entry.fileName)
            }
        }
        return deleted
    }

    private fun executePropfind(
        client: OkHttpClient,
        url: String,
        depth: String,
        settings: WebDavSettings
    ): Pair<Int, String> {
        val req = applyAuth(
            Request.Builder()
                .url(url)
                .header("Depth", depth)
                .method("PROPFIND", propfindBody.toRequestBody(xmlMediaType)),
            settings
        ).build()
        return client.newCall(req).execute().use { resp ->
            resp.code to resp.body?.string().orEmpty()
        }
    }

    private fun applyAuth(builder: Request.Builder, settings: WebDavSettings): Request.Builder {
        if (settings.username.isNotEmpty() || settings.password.isNotEmpty()) {
            builder.header("Authorization", Credentials.basic(settings.username, settings.password, Charsets.UTF_8))
        }
        builder.header("User-Agent", "AdGod-Android/1.0.2")
        return builder
    }

    private fun buildHttpClient(
        serverUrl: String,
        allowInsecureTls: Boolean,
        followRedirects: Boolean
    ): OkHttpClient {
        val builder = OkHttpClient.Builder()
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(25, TimeUnit.SECONDS)
            .writeTimeout(25, TimeUnit.SECONDS)
            .followRedirects(followRedirects)
            .socketFactory(socketFactory)
        if (WebDavPaths.isLocalOrLanUrl(serverUrl)) {
            builder.proxy(Proxy.NO_PROXY)
        }
        if (allowInsecureTls) {
            val sslCtx = InsecureTlsHelper.createSslContext()
            builder.sslSocketFactory(sslCtx.socketFactory, InsecureTlsHelper.trustAllManager)
            builder.hostnameVerifier(InsecureTlsHelper.acceptAllHostnameVerifier)
        }
        return builder.build()
    }

    companion object {
        private val MKCOL_READY_CODES = setOf(200, 201, 204, 301, 405, 409)

        /**
         * Parses WebDAV PROPFIND XML responses across arbitrary namespace prefixes and element casings.
         */
        fun parsePropfindXml(xmlBody: String, baseDirUrl: String): List<WebDavRemoteBackup> {
            val cleanXml = xmlBody.trimStart { it == '\uFEFF' || it.isWhitespace() }.trimEnd()
            if (cleanXml.isEmpty()) return emptyList()

            val basePathDecoded = WebDavPaths.percentDecodePathSegment(
                runCatching { URI(baseDirUrl).rawPath.orEmpty() }
                    .getOrDefault("")
                    .trimEnd('/')
                    .let { if (it.isEmpty()) "/" else it }
            )

            val dbf = DocumentBuilderFactory.newInstance().apply {
                isNamespaceAware = true
                runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
                runCatching { setFeature("http://xml.org/sax/features/external-general-entities", false) }
                runCatching { setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
                runCatching { isXIncludeAware = false }
                runCatching { isExpandEntityReferences = false }
            }
            val doc = dbf.newDocumentBuilder().parse(InputSource(StringReader(cleanXml)))
            val nodes = doc.getElementsByTagName("*")
            val byFileName = LinkedHashMap<String, WebDavRemoteBackup>()

            for (i in 0 until nodes.length) {
                val node = nodes.item(i) as? Element ?: continue
                if (elemName(node) != "response") continue

                val hrefRaw = directChildElements(node, "href").firstOrNull()?.textContent?.trim().orEmpty()
                if (hrefRaw.isEmpty()) continue

                val hrefPath = extractRawPath(hrefRaw)
                if (hrefPath.endsWith("/")) continue
                val normalizedHrefPath = hrefPath.trimEnd('/').let { if (it.isEmpty()) "/" else it }
                if (WebDavPaths.percentDecodePathSegment(normalizedHrefPath) == basePathDecoded) continue

                val prop = selectOkProp(node)
                if (prop != null && isCollection(prop)) continue

                val lastSegment = normalizedHrefPath.substringAfterLast('/')
                val parsed = WebDavPaths.decodeAndParseBackupFileName(lastSegment) ?: continue

                val sizeBytes = prop?.let { p ->
                    findDescendantText(p, "getcontentlength")?.toLongOrNull()
                } ?: 0L
                val lastModified = prop?.let { p ->
                    findDescendantText(p, "getlastmodified")?.takeIf { it.isNotBlank() }
                }

                byFileName[parsed.fileName] = parsed.copy(
                    sizeBytes = sizeBytes.coerceAtLeast(0L),
                    lastModified = lastModified
                )
            }

            return byFileName.values.sortedByDescending { it.fileName }
        }

        private fun elemName(el: Element): String {
            val local = el.localName
            val raw = if (!local.isNullOrBlank()) local else el.nodeName.substringAfterLast(':')
            return raw.lowercase()
        }

        private fun directChildElements(parent: Element, targetLocalName: String): List<Element> {
            val out = ArrayList<Element>()
            val children = parent.childNodes
            for (i in 0 until children.length) {
                val n = children.item(i)
                if (n.nodeType == Node.ELEMENT_NODE && elemName(n as Element) == targetLocalName) {
                    out.add(n)
                }
            }
            return out
        }

        private fun selectOkProp(responseEl: Element): Element? {
            val propstats = directChildElements(responseEl, "propstat")
            var fallback: Element? = null
            for (ps in propstats) {
                val prop = directChildElements(ps, "prop").firstOrNull() ?: continue
                if (fallback == null) fallback = prop
                val status = directChildElements(ps, "status").firstOrNull()?.textContent.orEmpty()
                if (status.isBlank() || status.contains(" 200")) {
                    return prop
                }
            }
            return fallback
        }

        private fun isCollection(propEl: Element): Boolean {
            val rt = directChildElements(propEl, "resourcetype").firstOrNull() ?: return false
            val children = rt.childNodes
            for (i in 0 until children.length) {
                val n = children.item(i)
                if (n.nodeType == Node.ELEMENT_NODE && elemName(n as Element) == "collection") {
                    return true
                }
            }
            return false
        }

        private fun findDescendantText(parent: Element, targetLocalName: String): String? {
            val direct = directChildElements(parent, targetLocalName).firstOrNull()
            if (direct != null) return direct.textContent?.trim()
            val all = parent.getElementsByTagName("*")
            for (i in 0 until all.length) {
                val el = all.item(i) as? Element ?: continue
                if (elemName(el) == targetLocalName) return el.textContent?.trim()
            }
            return null
        }

        private fun extractRawPath(hrefRaw: String): String {
            val noFrag = hrefRaw.substringBefore('#').substringBefore('?')
            if (noFrag.contains("://")) {
                return runCatching { URI(noFrag).rawPath.orEmpty() }.getOrElse {
                    "/" + noFrag.substringAfter("://").substringAfter('/', "")
                }
            }
            return noFrag
        }
    }
}
