package com.adgod.core.net

import com.adgod.core.model.AdGodHomeConfig
import com.adgod.core.model.DnsBlockingMode
import com.adgod.core.model.DnsProtocol
import com.adgod.core.model.DnsServerPreset
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.dns.AdGodHomeProbe
import com.adgod.core.net.dns.DnsMessageCodec
import com.adgod.core.net.dns.DnsUpstreamClient
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.file.Files
import javax.net.ssl.SSLServerSocket
import kotlin.concurrent.thread

class AdGodHomeNetTests {
    @Test
    fun probeInfoParsesHttpResponseAndForwardsBearerToken() = runBlocking {
        var authHeader = ""
        val server = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
        val t = thread(isDaemon = true) {
            server.accept().use { sock ->
                val inp = BufferedInputStream(sock.inputStream)
                val headers = readHttpHeaders(inp)
                authHeader = headers.firstOrNull { it.first.equals("Authorization", true) }?.second.orEmpty()
                val body = """
                    {
                      "name": "Lab Home",
                      "version": "1.0.1",
                      "initialized": true,
                      "protectionEnabled": true,
                      "authRequiredForStats": true,
                      "doqSupported": true,
                      "dnsAddresses": {
                        "udp": "udp://127.0.0.1:5353",
                        "tcp": "tcp://127.0.0.1:5353",
                        "doh": "http://127.0.0.1:${server.localPort}/dns-query",
                        "dot": "tls://127.0.0.1:8853",
                        "doq": "quic://127.0.0.1:8853"
                      }
                    }
                """.trimIndent().toByteArray(Charsets.UTF_8)
                writeHttpResponse(sock.outputStream, 200, "application/json", body)
            }
        }
        try {
            val cfg = AdGodHomeConfig(
                host = "127.0.0.1",
                httpPort = server.localPort,
                apiUrl = "http://127.0.0.1:${server.localPort}",
                authToken = "secret-token-123"
            )
            val info = AdGodHomeProbe.probeInfo(cfg).getOrThrow()
            assertEquals("Lab Home", info.name)
            assertEquals("1.0.1", info.version)
            assertTrue(info.initialized)
            assertTrue(info.authRequiredForStats)
            assertTrue(info.doqSupported)
            assertEquals("Bearer secret-token-123", authHeader)

            val discovered = AdGodHomeProbe.applyDiscoveredInfo(cfg, info)
            assertEquals(8853, discovered.dotPort)
            assertEquals(8853, discovered.doqPort)
            assertEquals(5353, discovered.udpPort)
            assertEquals("http://127.0.0.1:${server.localPort}/dns-query", discovered.dohUrl)
        } finally {
            t.join(3000)
            server.close()
        }
    }

    @Test
    fun probeInfoAndFetchConfigSupportSelfSignedHttpsOnlyWhenOptedIn() = runBlocking {
        val tmpDir = Files.createTempDirectory("adgod_home_tls").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val sslCtx = LeafCertCache(ca).sslContextFor("127.0.0.1")
            val server = sslCtx.serverSocketFactory.createServerSocket(0, 4, InetAddress.getLoopbackAddress()) as SSLServerSocket
            val port = server.localPort
            val seenPaths = mutableListOf<String>()
            val seenAuth = mutableListOf<String>()

            val t = thread(isDaemon = true) {
                repeat(3) {
                    runCatching {
                        server.accept().use { sock ->
                            sock.soTimeout = 4000
                            val inp = BufferedInputStream(sock.inputStream)
                            val reqLine = readLine(inp) ?: return@use
                            val path = reqLine.split(' ').getOrNull(1).orEmpty()
                            val headers = readHttpHeaders(inp)
                            seenPaths.add(path)
                            headers.firstOrNull { it.first.equals("Authorization", true) }?.second?.let { seenAuth.add(it) }

                            val body = if (path.startsWith("/api/v1/config/export")) {
                                """{"schemaVersion":1,"sourceApp":"home","allowlist":["lan.example"],"dns":{"dnsUserRules":["||home-block.example^"]}}"""
                            } else {
                                """{"name":"TLS Home","version":"1.0.1","initialized":true,"doqSupported":false,"authRequiredForStats":true}"""
                            }
                            writeHttpResponse(sock.outputStream, 200, "application/json", body.toByteArray(Charsets.UTF_8))
                        }
                    }
                }
            }

            try {
                val strictCfg = AdGodHomeConfig(
                    host = "127.0.0.1",
                    httpPort = port,
                    apiUrl = "https://127.0.0.1:$port",
                    authToken = "ro-tok",
                    allowInsecureTls = false
                )
                assertTrue(AdGodHomeProbe.probeInfo(strictCfg).isFailure)

                val insecureCfg = strictCfg.copy(allowInsecureTls = true)
                val info = AdGodHomeProbe.probeInfo(insecureCfg).getOrThrow()
                assertEquals("TLS Home", info.name)
                assertFalse(info.doqSupported)

                val exportedJson = AdGodHomeProbe.fetchPortableConfigV1(insecureCfg).getOrThrow()
                assertTrue(exportedJson.contains("home-block.example"))
                assertTrue(seenAuth.all { it == "Bearer ro-tok" })
                assertTrue(seenPaths.any { it == "/api/v1/info" })
                assertTrue(seenPaths.any { it == "/api/v1/config/export" })
            } finally {
                server.close()
                t.join(3000)
            }
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun dnsUpstreamClientSupportsSelfSignedDohAndDotAndBuildsDoq() {
        val tmpDir = Files.createTempDirectory("adgod_dns_tls").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val sslCtx = LeafCertCache(ca).sslContextFor("127.0.0.1")
            val query = DnsMessageCodec.buildQuery("ads.example.com", DnsMessageCodec.TYPE_A, txId = 0x4321)
            val cannedReply = DnsMessageCodec.buildBlockedResponse(query, DnsBlockingMode.ZERO_IP)
            val upstream = DnsUpstreamClient()

            // 1. Self-signed DoH server
            val dohServer = sslCtx.serverSocketFactory.createServerSocket(0, 4, InetAddress.getLoopbackAddress()) as SSLServerSocket
            var dohPath = ""
            val dohThread = thread(isDaemon = true) {
                repeat(2) {
                    runCatching {
                        dohServer.accept().use { sock ->
                            sock.soTimeout = 4000
                            val inp = BufferedInputStream(sock.inputStream)
                            val reqLine = readLine(inp) ?: return@use
                            dohPath = reqLine.split(' ').getOrNull(1).orEmpty()
                            val headers = readHttpHeaders(inp)
                            val cl = headers.firstOrNull { it.first.equals("Content-Length", true) }?.second?.toIntOrNull() ?: 0
                            if (cl > 0) inp.readNBytes(cl)
                            writeHttpResponse(sock.outputStream, 200, "application/dns-message", cannedReply)
                        }
                    }
                }
            }
            try {
                val strictDoh = DnsServerPreset(
                    id = "home-doh",
                    name = "Home DoH",
                    protocol = DnsProtocol.DOH,
                    endpoint = "https://127.0.0.1:${dohServer.localPort}/dns-query/android-phone",
                    bootstrapIp = "127.0.0.1",
                    allowInsecureTls = false
                )
                assertTrue(runCatching { upstream.resolve(query, strictDoh) }.isFailure)

                val okDoh = strictDoh.copy(allowInsecureTls = true)
                val dohResp = upstream.resolve(query, okDoh)
                assertEquals(listOf("0.0.0.0"), DnsMessageCodec.parseResponse(dohResp)!!.answers)
                assertEquals("/dns-query/android-phone", dohPath)
            } finally {
                dohServer.close()
                dohThread.join(3000)
            }

            // 2. Self-signed DoT server over IP literal
            val dotServer = sslCtx.serverSocketFactory.createServerSocket(0, 4, InetAddress.getLoopbackAddress()) as SSLServerSocket
            val dotThread = thread(isDaemon = true) {
                repeat(2) {
                    runCatching {
                        dotServer.accept().use { sock ->
                            sock.soTimeout = 4000
                            val dis = DataInputStream(sock.inputStream)
                            val len = dis.readUnsignedShort()
                            dis.readFully(ByteArray(len))
                            val dos = DataOutputStream(sock.outputStream)
                            dos.writeShort(cannedReply.size)
                            dos.write(cannedReply)
                            dos.flush()
                        }
                    }
                }
            }
            try {
                val strictDot = DnsServerPreset(
                    id = "home-dot",
                    name = "Home DoT",
                    protocol = DnsProtocol.DOT,
                    endpoint = "tls://127.0.0.1:${dotServer.localPort}",
                    bootstrapIp = "127.0.0.1",
                    allowInsecureTls = false
                )
                assertTrue(runCatching { upstream.resolve(query, strictDot) }.isFailure)

                val okDot = strictDot.copy(allowInsecureTls = true)
                val dotResp = upstream.resolve(query, okDot)
                assertEquals(listOf("0.0.0.0"), DnsMessageCodec.parseResponse(dotResp)!!.answers)
            } finally {
                dotServer.close()
                dotThread.join(3000)
            }

            // 3. DoQ builder smoke test (with and without noServerCertificateCheck)
            val doqStrict = DnsServerPreset(
                id = "home-doq",
                name = "Home DoQ",
                protocol = DnsProtocol.DOQ,
                endpoint = "quic://127.0.0.1:8853",
                bootstrapIp = "127.0.0.1",
                allowInsecureTls = false
            )
            assertNotNull(upstream.buildDoqConnectionBuilder(doqStrict))
            assertNotNull(upstream.buildDoqConnectionBuilder(doqStrict.copy(allowInsecureTls = true)))
        } finally {
            tmpDir.deleteRecursively()
        }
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

    private fun writeHttpResponse(out: java.io.OutputStream, code: Int, contentType: String, body: ByteArray) {
        val header = "HTTP/1.1 $code OK\r\nContent-Type: $contentType\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n"
        out.write(header.toByteArray(Charsets.ISO_8859_1))
        out.write(body)
        out.flush()
    }
}
