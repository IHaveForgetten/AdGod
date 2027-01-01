package com.adgod.core.net

import com.adgod.core.model.WebDavSettings
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.webdav.EncryptedBackupEnvelope
import com.adgod.core.net.webdav.WebDavClient
import com.adgod.core.net.webdav.WebDavCrypto
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.ByteBuffer
import java.nio.file.Files
import java.time.Instant
import java.util.Base64
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicBoolean
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import javax.net.ssl.SSLServerSocket
import kotlin.concurrent.thread

class WebDavNetTests {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun cryptoRoundTripAndRejectsWrongPasswordTamperingAndOutOfRangeIterations() {
        val samplePayload = """{"schemaVersion":1,"sourceApp":"android","allowlist":["bank.example.com"]}"""
        val password = "AdGod-测试密码-🔑"

        val encrypted = WebDavCrypto.encrypt(
            plaintext = samplePayload,
            password = password,
            sourceApp = "android",
            exportedAt = "2026-12-27T15:00:00Z"
        ).getOrThrow()

        assertTrue(WebDavCrypto.isEncryptedEnvelope(encrypted))
        assertTrue(WebDavCrypto.isEncryptedEnvelope("\uFEFF  $encrypted"))
        assertFalse(WebDavCrypto.isEncryptedEnvelope(samplePayload))

        val env = json.decodeFromString(EncryptedBackupEnvelope.serializer(), encrypted)
        assertEquals("adgod-encrypted-backup", env.format)
        assertEquals(1, env.version)
        assertEquals("android", env.sourceApp)
        assertEquals("PBKDF2-HMAC-SHA256", env.kdf)
        assertEquals(200_000, env.iterations)
        assertEquals("AES-256-GCM", env.cipher)
        assertEquals("adgod-backup-v1", env.aad)
        assertEquals(16, Base64.getDecoder().decode(env.salt).size)
        assertEquals(12, Base64.getDecoder().decode(env.nonce).size)
        assertTrue(Base64.getDecoder().decode(env.ciphertext).size >= samplePayload.toByteArray().size + 16)

        // Verify PBKDF2-HMAC-SHA256 derives identical UTF-8 key bytes as RFC 2898 / Rust ring::pbkdf2
        val testSalt = ByteArray(16) { it.toByte() }
        val refKey = referencePbkdf2HmacSha256(password.toByteArray(Charsets.UTF_8), testSalt, 10_000, 32)
        val jdkKey = WebDavCrypto.deriveKey(password, testSalt, 10_000)
        assertArrayEquals(refKey, jdkKey)

        // Round-trip decrypt
        assertEquals(samplePayload, WebDavCrypto.decrypt(encrypted, password).getOrThrow())

        // Wrong password fails
        assertTrue(WebDavCrypto.decrypt(encrypted, "wrong-password").isFailure)

        // Tampered ciphertext fails
        val ctBytes = Base64.getDecoder().decode(env.ciphertext)
        ctBytes[0] = (ctBytes[0].toInt() xor 0xFF).toByte()
        val tamperedCt = json.encodeToString(
            EncryptedBackupEnvelope.serializer(),
            env.copy(ciphertext = Base64.getEncoder().encodeToString(ctBytes))
        )
        assertTrue(WebDavCrypto.decrypt(tamperedCt, password).isFailure)

        // Tampered AAD fails
        val tamperedAad = json.encodeToString(
            EncryptedBackupEnvelope.serializer(),
            env.copy(aad = "adgod-backup-v2")
        )
        assertTrue(WebDavCrypto.decrypt(tamperedAad, password).isFailure)

        // Out-of-range iterations fail both encrypt and decrypt
        assertTrue(WebDavCrypto.encrypt(samplePayload, password, iterations = 9_999).isFailure)
        assertTrue(WebDavCrypto.encrypt(samplePayload, password, iterations = 2_000_001).isFailure)
        val tooFew = json.encodeToString(EncryptedBackupEnvelope.serializer(), env.copy(iterations = 9_999))
        val tooMany = json.encodeToString(EncryptedBackupEnvelope.serializer(), env.copy(iterations = 2_000_001))
        assertTrue(WebDavCrypto.decrypt(tooFew, password).isFailure)
        assertTrue(WebDavCrypto.decrypt(tooMany, password).isFailure)
    }

    @Test
    fun parsePropfindXmlHandlesMultipleNamespacesCasingsCollectionsAndTraversal() {
        val xml = """
            <?xml version="1.0" encoding="utf-8"?>
            <D:multistatus xmlns:D="DAV:" xmlns:lp1="http://apache.org/dav/props/">
              <D:response>
                <D:href>/dav/My%20Backups/AdGod/</D:href>
                <D:propstat>
                  <D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>
                  <D:status>HTTP/1.1 200 OK</D:status>
                </D:propstat>
              </D:response>
              <d:response xmlns:d="DAV:">
                <d:href>/dav/My%20Backups/AdGod/adgod-backup-desktop-20261227-100000.adgod.enc.json</d:href>
                <d:propstat>
                  <d:prop>
                    <d:resourcetype/>
                    <lp1:getcontentlength>4096</lp1:getcontentlength>
                    <d:getlastmodified>Sun, 27 Dec 2026 10:00:00 GMT</d:getlastmodified>
                  </d:prop>
                  <d:status>HTTP/1.1 200 OK</d:status>
                </d:propstat>
              </d:response>
              <RESPONSE xmlns="DAV:">
                <HREF>https://nas.local/dav/My%20Backups/AdGod/adgod-backup-home-20261227-120000.json</HREF>
                <PROPSTAT>
                  <PROP>
                    <RESOURCETYPE/>
                    <GETCONTENTLENGTH>1024</GETCONTENTLENGTH>
                    <GETLASTMODIFIED>Sun, 27 Dec 2026 12:00:00 GMT</GETLASTMODIFIED>
                  </PROP>
                  <STATUS>HTTP/1.1 200 OK</STATUS>
                </PROPSTAT>
              </RESPONSE>
              <D:response>
                <D:href>/dav/My%20Backups/AdGod/adgod-backup-android-20261227-110000.json</D:href>
                <D:propstat>
                  <D:prop>
                    <D:resourcetype/>
                    <D:getcontentlength>2048</D:getcontentlength>
                  </D:prop>
                  <D:status>HTTP/1.1 200 OK</D:status>
                </D:propstat>
              </D:response>
              <D:response>
                <D:href>/dav/My%20Backups/AdGod/sub%2Fadgod-backup-android-20261227-090000.json</D:href>
                <D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat>
              </D:response>
              <D:response>
                <D:href>/dav/My%20Backups/AdGod/notes.txt</D:href>
                <D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat>
              </D:response>
              <D:response>
                <D:href>/dav/My%20Backups/AdGod/adgod-backup-android-20261227-130000.json/</D:href>
                <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat>
              </D:response>
            </D:multistatus>
        """.trimIndent()

        val items = WebDavClient.parsePropfindXml(xml, "https://nas.local/dav/My%20Backups/AdGod/")
        assertEquals(3, items.size)
        // Sorted descending by fileName (note: home 120000 > desktop 100000 > android 110000? Alphabetical by fileName!)
        assertEquals(
            setOf(
                "adgod-backup-desktop-20261227-100000.adgod.enc.json",
                "adgod-backup-home-20261227-120000.json",
                "adgod-backup-android-20261227-110000.json"
            ),
            items.map { it.fileName }.toSet()
        )
        val desktop = items.first { it.sourceApp == "desktop" }
        assertTrue(desktop.encrypted)
        assertEquals(4096L, desktop.sizeBytes)
        assertEquals("Sun, 27 Dec 2026 10:00:00 GMT", desktop.lastModified)

        val home = items.first { it.sourceApp == "home" }
        assertFalse(home.encrypted)
        assertEquals(1024L, home.sizeBytes)
    }

    @Test
    fun endToEndLoopbackMockWebDavSupportsMkcolPutGetListDeleteAndSameAppRetention() = runBlocking {
        val expectedAuth = "Basic " + Base64.getEncoder().encodeToString("alice:pass123".toByteArray(Charsets.UTF_8))
        val dirs = ConcurrentHashMap.newKeySet<String>().apply { add("/") }
        val files = ConcurrentHashMap<String, ByteArray>()
        val mkcolLog = CopyOnWriteArrayList<String>()

        // Pre-seed other platforms' backups and 2 older Android backups
        files["/AdGod/nested/adgod-backup-desktop-20261220-010101.json"] = """{"schemaVersion":1,"sourceApp":"desktop"}""".toByteArray()
        files["/AdGod/nested/adgod-backup-home-20261220-020202.adgod.enc.json"] = """{"format":"adgod-encrypted-backup"}""".toByteArray()
        files["/AdGod/nested/adgod-backup-macos-20261220-030303.json"] = """{"schemaVersion":1,"sourceApp":"macos"}""".toByteArray()
        files["/AdGod/nested/adgod-backup-ios-20261220-040404.adgod.enc.json"] = """{"format":"adgod-encrypted-backup"}""".toByteArray()
        files["/AdGod/nested/adgod-backup-android-20261221-010101.json"] = """{"schemaVersion":1,"sourceApp":"android"}""".toByteArray()
        files["/AdGod/nested/adgod-backup-android-20261222-010101.json"] = """{"schemaVersion":1,"sourceApp":"android"}""".toByteArray()

        val server = ServerSocket(0, 16, InetAddress.getLoopbackAddress())
        val running = AtomicBoolean(true)
        val serverThread = thread(isDaemon = true) {
            while (running.get()) {
                val sock = runCatching { server.accept() }.getOrNull() ?: break
                sock.use {
                    runCatching {
                        it.soTimeout = 5000
                        val inp = BufferedInputStream(it.inputStream)
                        val reqLine = readLine(inp) ?: return@runCatching
                        val parts = reqLine.split(' ')
                        val method = parts.getOrNull(0).orEmpty()
                        val path = parts.getOrNull(1).orEmpty()
                        val headers = readHttpHeaders(inp)
                        val cl = headers.firstOrNull { h -> h.first.equals("Content-Length", true) }?.second?.toIntOrNull() ?: 0
                        val body = if (cl > 0) inp.readNBytes(cl) else ByteArray(0)
                        val auth = headers.firstOrNull { h -> h.first.equals("Authorization", true) }?.second.orEmpty()

                        if (auth != expectedAuth) {
                            writeHttpResponse(it.outputStream, 401, "Unauthorized", "text/plain", "Denied".toByteArray())
                            return@runCatching
                        }

                        when (method) {
                            "MKCOL" -> {
                                val dirPath = if (path.endsWith("/")) path else "$path/"
                                mkcolLog.add(dirPath)
                                val existed = !dirs.add(dirPath)
                                writeHttpResponse(it.outputStream, if (existed) 405 else 201, "OK", "text/plain", ByteArray(0))
                            }
                            "PUT" -> {
                                files[path] = body
                                writeHttpResponse(it.outputStream, 201, "Created", "text/plain", ByteArray(0))
                            }
                            "GET" -> {
                                val data = files[path]
                                if (data == null) {
                                    writeHttpResponse(it.outputStream, 404, "Not Found", "text/plain", ByteArray(0))
                                } else {
                                    writeHttpResponse(it.outputStream, 200, "OK", "application/json", data)
                                }
                            }
                            "DELETE" -> {
                                val removed = files.remove(path)
                                writeHttpResponse(it.outputStream, if (removed != null) 204 else 404, "No Content", "text/plain", ByteArray(0))
                            }
                            "PROPFIND" -> {
                                val depth = headers.firstOrNull { h -> h.first.equals("Depth", true) }?.second ?: "1"
                                val dirPath = if (path.endsWith("/")) path else "$path/"
                                if (!dirs.contains(dirPath) && path != "/") {
                                    writeHttpResponse(it.outputStream, 404, "Not Found", "text/plain", ByteArray(0))
                                } else {
                                    val sb = StringBuilder()
                                    sb.append("""<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:">""")
                                    sb.append("""<D:response><D:href>$dirPath</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>""")
                                    if (depth != "0") {
                                        files.entries.filter { e -> e.key.startsWith(dirPath) }.forEach { (k, v) ->
                                            sb.append("""<D:response><D:href>$k</D:href><D:propstat><D:prop><D:resourcetype/><D:getcontentlength>${v.size}</D:getcontentlength></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>""")
                                        }
                                    }
                                    sb.append("</D:multistatus>")
                                    writeHttpResponse(it.outputStream, 207, "Multi-Status", "application/xml", sb.toString().toByteArray(Charsets.UTF_8))
                                }
                            }
                            else -> writeHttpResponse(it.outputStream, 405, "Method Not Allowed", "text/plain", ByteArray(0))
                        }
                    }
                }
            }
        }

        try {
            val client = WebDavClient()
            val baseSettings = WebDavSettings(
                enabled = true,
                serverUrl = "http://127.0.0.1:${server.localPort}",
                username = "alice",
                password = "pass123",
                remoteDir = "/AdGod/nested",
                maxRemoteBackups = 2
            )

            // Wrong auth fails
            assertTrue(client.testConnection(baseSettings.copy(password = "bad")).isFailure)

            // Missing remoteDir still passes testConnection via root PROPFIND fallback
            assertTrue(client.testConnection(baseSettings).isSuccess)

            // Upload #1 (plaintext): triggers recursive MKCOL and retains latest 2 android backups
            val payload1 = """{"schemaVersion":1,"sourceApp":"android","allowlist":["one.example"]}"""
            val up1 = client.uploadBackup(
                baseSettings,
                payload1,
                sourceApp = "android",
                instant = Instant.parse("2026-12-27T10:00:00Z")
            ).getOrThrow()
            assertEquals("adgod-backup-android-20261227-100000.json", up1.fileName)
            assertFalse(up1.encrypted)
            assertEquals(listOf("/AdGod/", "/AdGod/nested/"), mkcolLog.take(2))
            assertEquals(listOf("adgod-backup-android-20261221-010101.json"), up1.prunedFiles)
            assertTrue(files.containsKey("/AdGod/nested/adgod-backup-desktop-20261220-010101.json"))
            assertTrue(files.containsKey("/AdGod/nested/adgod-backup-macos-20261220-030303.json"))
            assertTrue(files.containsKey("/AdGod/nested/adgod-backup-ios-20261220-040404.adgod.enc.json"))
            assertTrue(files.containsKey("/AdGod/nested/adgod-backup-home-20261220-020202.adgod.enc.json"))

            // Upload #2 (encrypted): prunes 20261222 android backup, keeps 20261227-100000 & 20261227-110000 + ALL desktop/home
            val encSettings = baseSettings.copy(encryptionPassword = "vault-password")
            val payload2 = """{"schemaVersion":1,"sourceApp":"android","allowlist":["two.example"]}"""
            val up2 = client.uploadBackup(
                encSettings,
                payload2,
                sourceApp = "android",
                instant = Instant.parse("2026-12-27T11:00:00Z")
            ).getOrThrow()
            assertEquals("adgod-backup-android-20261227-110000.adgod.enc.json", up2.fileName)
            assertTrue(up2.encrypted)
            assertEquals(listOf("adgod-backup-android-20261222-010101.json"), up2.prunedFiles)

            // List returns 6 remaining backups (2 android + 1 desktop + 1 macos + 1 ios + 1 home)
            val listed = client.listBackups(baseSettings).getOrThrow()
            assertEquals(6, listed.size)
            assertEquals(2, listed.count { it.sourceApp == "android" })
            assertEquals(1, listed.count { it.sourceApp == "desktop" })
            assertEquals(1, listed.count { it.sourceApp == "macos" })
            assertEquals(1, listed.count { it.sourceApp == "ios" })
            assertEquals(1, listed.count { it.sourceApp == "home" })

            // Download & decrypt encrypted backup
            val downloadedEnc = client.downloadBackup(baseSettings, up2.fileName).getOrThrow()
            assertTrue(WebDavCrypto.isEncryptedEnvelope(downloadedEnc))
            assertEquals(payload2, WebDavCrypto.decrypt(downloadedEnc, "vault-password").getOrThrow())

            // Delete manual backup
            assertTrue(client.deleteBackup(baseSettings, up1.fileName).isSuccess)
            assertEquals(5, client.listBackups(baseSettings).getOrThrow().size)
        } finally {
            running.set(false)
            server.close()
            serverThread.join(3000)
        }
    }

    @Test
    fun selfSignedHttpsWebDavRespectsAllowInsecureTlsFlag() = runBlocking {
        val tmpDir = Files.createTempDirectory("adgod_webdav_tls").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val sslCtx = LeafCertCache(ca).sslContextFor("127.0.0.1")
            val server = sslCtx.serverSocketFactory.createServerSocket(0, 4, InetAddress.getLoopbackAddress()) as SSLServerSocket
            val port = server.localPort
            val t = thread(isDaemon = true) {
                repeat(2) {
                    runCatching {
                        server.accept().use { sock ->
                            sock.soTimeout = 4000
                            val inp = BufferedInputStream(sock.inputStream)
                            readLine(inp) ?: return@use
                            readHttpHeaders(inp)
                            val body = """<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"/>""".toByteArray()
                            writeHttpResponse(sock.outputStream, 207, "Multi-Status", "application/xml", body)
                        }
                    }
                }
            }
            try {
                val client = WebDavClient()
                val strict = WebDavSettings(
                    enabled = true,
                    serverUrl = "https://127.0.0.1:$port",
                    remoteDir = "/AdGod",
                    allowInsecureTls = false
                )
                assertTrue(client.testConnection(strict).isFailure)
                assertTrue(client.testConnection(strict.copy(allowInsecureTls = true)).isSuccess)
            } finally {
                server.close()
                t.join(3000)
            }
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    private fun referencePbkdf2HmacSha256(
        password: ByteArray,
        salt: ByteArray,
        iterations: Int,
        keyLenBytes: Int
    ): ByteArray {
        val mac = Mac.getInstance("HmacSHA256").apply {
            init(SecretKeySpec(password, "HmacSHA256"))
        }
        val blocks = (keyLenBytes + 31) / 32
        val result = ByteArray(blocks * 32)
        for (blockIdx in 1..blocks) {
            val saltWithIdx = ByteBuffer.allocate(salt.size + 4).put(salt).putInt(blockIdx).array()
            var u = mac.doFinal(saltWithIdx)
            val t = u.copyOf()
            repeat(iterations - 1) {
                u = mac.doFinal(u)
                for (j in t.indices) t[j] = (t[j].toInt() xor u[j].toInt()).toByte()
            }
            System.arraycopy(t, 0, result, (blockIdx - 1) * 32, 32)
        }
        return result.copyOf(keyLenBytes)
    }

    private fun readLine(inp: BufferedInputStream): String? {
        val buf = ByteArrayOutputStream()
        var any = false
        while (true) {
            val b = inp.read()
            if (b < 0) return if (any) buf.toString(Charsets.ISO_8859_1.name()) else null
            any = true
            if (b == '\n'.code) break
            if (b != '\r'.code) buf.write(b)
        }
        return buf.toString(Charsets.ISO_8859_1.name())
    }

    private fun readHttpHeaders(inp: BufferedInputStream): List<Pair<String, String>> {
        val out = ArrayList<Pair<String, String>>()
        while (true) {
            val line = readLine(inp) ?: break
            if (line.isEmpty()) break
            val idx = line.indexOf(':')
            if (idx > 0) out.add(line.substring(0, idx).trim() to line.substring(idx + 1).trim())
        }
        return out
    }

    private fun writeHttpResponse(
        out: OutputStream,
        code: Int,
        reason: String,
        contentType: String,
        body: ByteArray
    ) {
        val header = "HTTP/1.1 $code $reason\r\nContent-Type: $contentType\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n"
        out.write(header.toByteArray(Charsets.ISO_8859_1))
        out.write(body)
        out.flush()
    }
}
