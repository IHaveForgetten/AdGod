package com.adgod.core.net

import com.adgod.core.model.AdBlockerSettings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.SyncAllowlistSection
import com.adgod.core.model.SyncItem
import com.adgod.core.model.SyncSections
import com.adgod.core.model.SyncStateDocument
import com.adgod.core.model.WebDavPaths
import com.adgod.core.model.WebDavSettings
import com.adgod.core.model.WebDavSyncEngine
import com.adgod.core.model.WebDavSyncScope
import com.adgod.core.net.webdav.WebDavClient
import com.adgod.core.net.webdav.WebDavCrypto
import com.adgod.core.net.webdav.WebDavSyncClient
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.time.Instant
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

private class MockSyncWebDavServer {
    val files = ConcurrentHashMap<String, Pair<String, String>>() // path -> (body, etag)
    val methods = CopyOnWriteArrayList<String>()
    val ifMatchHeaders = CopyOnWriteArrayList<String?>()
    val force412Once = AtomicBoolean(false)
    val force501Once = AtomicBoolean(false)
    private val etagSeq = AtomicInteger(1)
    private val serverSocket = ServerSocket(0, 16, InetAddress.getLoopbackAddress())
    private val running = AtomicBoolean(true)
    private val acceptThread: Thread

    val baseUrl: String get() = "http://127.0.0.1:${serverSocket.localPort}/dav"

    init {
        acceptThread = thread(isDaemon = true) {
            while (running.get()) {
                val sock = runCatching { serverSocket.accept() }.getOrNull() ?: break
                thread(isDaemon = true) {
                    sock.use { s ->
                        s.soTimeout = 5_000
                        runCatching { handle(BufferedInputStream(s.inputStream), s.outputStream) }
                    }
                }
            }
        }
    }

    fun nextEtag(): String = "\"etag-${etagSeq.getAndIncrement()}\""

    private fun handle(inp: BufferedInputStream, out: OutputStream) {
        val reqLine = readLine(inp) ?: return
        val parts = reqLine.split(' ')
        if (parts.size < 3) return
        val method = parts[0].uppercase()
        val path = parts[1].substringBefore('?')
        val headers = HashMap<String, String>()
        while (true) {
            val line = readLine(inp) ?: break
            if (line.isEmpty()) break
            val idx = line.indexOf(':')
            if (idx > 0) headers[line.substring(0, idx).trim().lowercase()] = line.substring(idx + 1).trim()
        }
        val contentLen = headers["content-length"]?.toIntOrNull() ?: 0
        val bodyBytes = if (contentLen > 0) {
            val b = ByteArray(contentLen)
            var off = 0
            while (off < contentLen) {
                val n = inp.read(b, off, contentLen - off)
                if (n <= 0) break
                off += n
            }
            b
        } else ByteArray(0)
        val body = String(bodyBytes, Charsets.UTF_8)
        methods.add("$method $path")

        when (method) {
            "MKCOL" -> sendResp(out, 201, "Created", "")
            "GET" -> {
                val entry = files[path]
                if (entry == null) {
                    sendResp(out, 404, "Not Found", "")
                } else {
                    sendResp(out, 200, "OK", entry.first, extraHeaders = listOf("ETag" to entry.second))
                }
            }
            "PUT" -> {
                val ifMatch = headers["if-match"]
                ifMatchHeaders.add(ifMatch)
                if (force501Once.compareAndSet(true, false)) {
                    sendResp(out, 501, "Not Implemented", "")
                    return
                }
                if (force412Once.compareAndSet(true, false)) {
                    // Simulate concurrent remote write changing remote doc & ETag
                    val newRemote = SyncStateDocument(
                        revision = 9,
                        updatedAt = "2026-12-31T16:00:05.000Z",
                        updatedBy = "desktop-race",
                        sourceApp = "desktop",
                        sections = SyncSections(
                            allowlist = SyncAllowlistSection(
                                items = mapOf(
                                    "race-winner.example.com" to SyncItem(
                                        "race-winner.example.com",
                                        "2026-12-31T16:00:05.000Z",
                                        "desktop-race"
                                    )
                                )
                            )
                        )
                    )
                    files[path] = WebDavSyncEngine.encodeDocument(newRemote) to nextEtag()
                    sendResp(out, 412, "Precondition Failed", "")
                    return
                }
                val current = files[path]
                if (ifMatch != null && current != null && current.second != ifMatch) {
                    sendResp(out, 412, "Precondition Failed", "")
                    return
                }
                val newTag = nextEtag()
                files[path] = body to newTag
                sendResp(out, 201, "Created", "", extraHeaders = listOf("ETag" to newTag))
            }
            "DELETE" -> {
                val removed = files.remove(path)
                if (removed != null) sendResp(out, 204, "No Content", "")
                else sendResp(out, 404, "Not Found", "")
            }
            else -> sendResp(out, 405, "Method Not Allowed", "")
        }
    }

    private fun readLine(inp: BufferedInputStream): String? {
        val baos = ByteArrayOutputStream()
        var any = false
        while (true) {
            val b = inp.read()
            if (b < 0) return if (any) baos.toString(Charsets.ISO_8859_1.name()) else null
            any = true
            if (b == '\n'.code) break
            if (b != '\r'.code) baos.write(b)
        }
        return baos.toString(Charsets.ISO_8859_1.name())
    }

    private fun sendResp(
        out: OutputStream,
        code: Int,
        reason: String,
        body: String,
        extraHeaders: List<Pair<String, String>> = emptyList()
    ) {
        val bytes = body.toByteArray(Charsets.UTF_8)
        val sb = StringBuilder()
        sb.append("HTTP/1.1 $code $reason\r\n")
        sb.append("Content-Length: ${bytes.size}\r\n")
        sb.append("Content-Type: application/json; charset=utf-8\r\n")
        sb.append("Connection: close\r\n")
        extraHeaders.forEach { (k, v) -> sb.append("$k: $v\r\n") }
        sb.append("\r\n")
        out.write(sb.toString().toByteArray(Charsets.ISO_8859_1))
        if (bytes.isNotEmpty()) out.write(bytes)
        out.flush()
    }

    fun close() {
        running.set(false)
        runCatching { serverSocket.close() }
        acceptThread.join(1000)
    }
}

class WebDavSyncNetTests {
    @Test
    fun encryptedAntiForkingBlocksPlaintextSyncAndMigratesPlainToEncryptedSafely() = runBlocking {
        val server = MockSyncWebDavServer()
        try {
            val syncClient = WebDavSyncClient(WebDavClient())
            val plainPath = "/dav/AdGod/${WebDavPaths.SYNC_STATE_PLAIN_FILE}"
            val encPath = "/dav/AdGod/${WebDavPaths.SYNC_STATE_ENCRYPTED_FILE}"
            val baseSettings = WebDavSettings(
                enabled = true,
                serverUrl = server.baseUrl,
                remoteDir = "/AdGod",
                syncEnabled = true,
                syncDeviceId = "android-test0001"
            )
            val appSettings = AppSettings(
                adBlocker = AdBlockerSettings(allowlist = listOf("a.example.com"))
            )

            // 1. Seed plaintext remote sync doc -> sync WITH password migrates to encrypted and deletes old plaintext
            val plainDoc = SyncStateDocument(
                revision = 1,
                updatedAt = "2026-12-31T15:00:00.000Z",
                updatedBy = "desktop-1",
                sourceApp = "desktop",
                sections = SyncSections(
                    allowlist = SyncAllowlistSection(
                        items = mapOf("desktop.example.com" to SyncItem("desktop.example.com", "2026-12-31T15:00:00.000Z", "desktop-1"))
                    )
                )
            )
            server.files[plainPath] = WebDavSyncEngine.encodeDocument(plainDoc) to server.nextEtag()

            val encSettings = baseSettings.copy(encryptionPassword = "SyncPass-123!")
            val mig = syncClient.executeSync(
                settings = encSettings,
                currentAppSettings = appSettings,
                baselineStore = null,
                now = Instant.parse("2026-12-31T16:00:00.000Z")
            )
            assertTrue(mig.result.ok)
            assertTrue(mig.result.encrypted)
            assertTrue(mig.result.uploaded)
            assertNotNull("Encrypted sync file must be created", server.files[encPath])
            assertNull("Old plaintext sync file must be deleted AFTER encrypted PUT", server.files[plainPath])
            assertTrue(WebDavCrypto.isEncryptedEnvelope(server.files[encPath]!!.first))
            assertTrue("desktop.example.com" in mig.updatedSettings!!.adBlocker.allowlist)

            // 2. Sync WITHOUT password against encrypted remote -> must return needsPassword=true and NOT create plaintext fork!
            val noPwd = syncClient.executeSync(
                settings = baseSettings,
                currentAppSettings = appSettings,
                baselineStore = null,
                now = Instant.parse("2026-12-31T16:01:00.000Z")
            )
            assertFalse(noPwd.result.ok)
            assertTrue(noPwd.result.needsPassword)
            assertNull("Must NEVER create plaintext fork when encrypted remote exists", server.files[plainPath])

            // 3. Wrong password returns needsPassword=true
            val wrongPwd = syncClient.executeSync(
                settings = baseSettings,
                currentAppSettings = appSettings,
                baselineStore = null,
                passwordOverride = "WRONG",
                now = Instant.parse("2026-12-31T16:01:30.000Z")
            )
            assertFalse(wrongPwd.result.ok)
            assertTrue(wrongPwd.result.needsPassword)

            // 4. Re-sync with correct password & zero changes skips PUT
            val putsBefore = server.methods.count { it.startsWith("PUT ") }
            val noop = syncClient.executeSync(
                settings = encSettings,
                currentAppSettings = mig.updatedSettings!!,
                baselineStore = mig.newBaseline,
                now = Instant.parse("2026-12-31T16:02:00.000Z")
            )
            assertTrue(noop.result.ok)
            assertFalse(noop.result.uploaded)
            assertEquals("No-diff sync must skip PUT", putsBefore, server.methods.count { it.startsWith("PUT ") })
        } finally {
            server.close()
        }
    }

    @Test
    fun syncRetriesOnHttp412PreconditionFailedAndFallsBackOnHttp501() = runBlocking {
        val server = MockSyncWebDavServer()
        try {
            val syncClient = WebDavSyncClient(WebDavClient())
            val plainPath = "/dav/AdGod/${WebDavPaths.SYNC_STATE_PLAIN_FILE}"
            val seedDoc = SyncStateDocument(
                revision = 1,
                updatedAt = "2026-12-31T15:00:00.000Z",
                updatedBy = "desktop-1",
                sourceApp = "desktop",
                sections = SyncSections(
                    allowlist = SyncAllowlistSection(
                        items = mapOf("init.example.com" to SyncItem("init.example.com", "2026-12-31T15:00:00.000Z", "desktop-1"))
                    )
                )
            )
            val initTag = server.nextEtag()
            server.files[plainPath] = WebDavSyncEngine.encodeDocument(seedDoc) to initTag

            val settings = WebDavSettings(
                enabled = true,
                serverUrl = server.baseUrl,
                remoteDir = "/AdGod",
                syncEnabled = true,
                syncDeviceId = "android-race",
                syncScope = WebDavSyncScope()
            )
            val local = AppSettings(adBlocker = AdBlockerSettings(allowlist = listOf("local-new.example.com")))

            // Trigger 412 once -> client must re-GET new doc (with race-winner.example.com), re-merge, and retry PUT once
            server.force412Once.set(true)
            val outcome = syncClient.executeSync(
                settings = settings,
                currentAppSettings = local,
                baselineStore = null,
                now = Instant.parse("2026-12-31T16:00:01.000Z")
            )
            assertTrue("Expected 412 retry to succeed, got: ${outcome.result.error}", outcome.result.ok)
            assertTrue(outcome.result.uploaded)
            assertEquals(10L, outcome.result.revision)
            assertTrue("Expected If-Match header to be sent", server.ifMatchHeaders.any { it == initTag })
            assertTrue("Merged result must keep race-winner.example.com from 412 reload", "race-winner.example.com" in outcome.updatedSettings!!.adBlocker.allowlist)
            assertTrue("Merged result must keep local-new.example.com", "local-new.example.com" in outcome.updatedSettings!!.adBlocker.allowlist)

            // Trigger 501 once -> client must fall back to unconditional PUT (no If-Match) once
            server.ifMatchHeaders.clear()
            server.force501Once.set(true)
            val updatedLocal = outcome.updatedSettings!!.copy(
                adBlocker = outcome.updatedSettings!!.adBlocker.copy(
                    allowlist = outcome.updatedSettings!!.adBlocker.allowlist + "after-501.example.com"
                )
            )
            val out501 = syncClient.executeSync(
                settings = settings,
                currentAppSettings = updatedLocal,
                baselineStore = outcome.newBaseline,
                now = Instant.parse("2026-12-31T16:01:00.000Z")
            )
            assertTrue("Expected 501 unconditional fallback PUT to succeed", out501.result.ok)
            assertTrue(out501.result.uploaded)
            assertEquals(2, server.ifMatchHeaders.size)
            assertNotNull(server.ifMatchHeaders[0])
            assertNull(server.ifMatchHeaders[1])
        } finally {
            server.close()
        }
    }
}
