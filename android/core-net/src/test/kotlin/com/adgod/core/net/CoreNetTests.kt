package com.adgod.core.net

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.stats.SqlExecutor
import com.adgod.core.data.stats.SqlRow
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.FilterSource
import com.adgod.core.engine.KotlinAdBlockEngine
import com.adgod.core.model.AppSettings
import com.adgod.core.model.DnsBlockingMode
import com.adgod.core.model.FilterCategory
import com.adgod.core.model.HttpsSettings
import com.adgod.core.model.OutboundProtocol
import com.adgod.core.model.OutboundProxySettings
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.dns.DnsCache
import com.adgod.core.net.dns.DnsMessageCodec
import com.adgod.core.net.proxy.LocalHttpMitmProxy
import com.adgod.core.net.proxy.OutboundDialer
import com.adgod.core.net.proxy.TcpConnectionHandler
import com.adgod.core.net.proxy.TlsSniParser
import com.adgod.core.net.tun.IpPacketCodec
import com.adgod.core.net.tun.IpProtocols
import com.adgod.core.net.tun.TcpFlags
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.file.Files
import java.security.KeyStore
import java.security.cert.CertificateFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManagerFactory
import kotlin.concurrent.thread

private class NoopSqlExecutor : SqlExecutor {
    override fun execBatch(statements: List<String>) {}
    override fun exec(sql: String, args: List<Any?>) {}
    override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> = emptyList()
}

class CoreNetTests {
    @Test
    fun dnsCodecParsesQueryAndBuildsZeroIpAndNxDomainReplies() {
        val query = DnsMessageCodec.buildQuery("ads.example.com", DnsMessageCodec.TYPE_A, txId = 0x1234)
        val parsedQ = DnsMessageCodec.parseQuestion(query)
        assertNotNull(parsedQ)
        assertEquals(0x1234, parsedQ!!.transactionId)
        assertEquals("ads.example.com", parsedQ.qname)
        assertEquals(DnsMessageCodec.TYPE_A, parsedQ.qtype)

        val zeroReply = DnsMessageCodec.buildBlockedResponse(query, DnsBlockingMode.ZERO_IP)
        val parsedZero = DnsMessageCodec.parseResponse(zeroReply)!!
        assertEquals(DnsMessageCodec.RCODE_NOERROR, parsedZero.rcode)
        assertEquals(listOf("0.0.0.0"), parsedZero.answers)

        val aaaaQuery = DnsMessageCodec.buildQuery("ads.example.com", DnsMessageCodec.TYPE_AAAA, txId = 0x2222)
        val zeroV6 = DnsMessageCodec.parseResponse(DnsMessageCodec.buildBlockedResponse(aaaaQuery, DnsBlockingMode.ZERO_IP))!!
        assertEquals(1, zeroV6.answers.size)
        assertTrue(zeroV6.answers.first().contains(":"))

        val nxReply = DnsMessageCodec.parseResponse(DnsMessageCodec.buildBlockedResponse(query, DnsBlockingMode.NXDOMAIN))!!
        assertEquals(DnsMessageCodec.RCODE_NXDOMAIN, nxReply.rcode)
        assertEquals(0, nxReply.answerCount)
    }

    @Test
    fun dnsCacheRewritesTxIdAndRespectsTtl() {
        var now = 1_000_000L
        val cache = DnsCache(maxSize = 10, clockMs = { now })
        val q = DnsMessageCodec.buildQuery("example.com", txId = 0x0001)
        val r = DnsMessageCodec.buildBlockedResponse(q, DnsBlockingMode.ZERO_IP)
        cache.put("example.com", DnsMessageCodec.TYPE_A, r, ttlSeconds = 10L)

        val hit = cache.get("example.com", DnsMessageCodec.TYPE_A, txId = 0xABCD)
        assertNotNull(hit)
        assertEquals(0xABCD, DnsMessageCodec.parseResponse(hit!!)!!.transactionId)
        assertEquals(1L, cache.hits)

        now += 11_000L
        assertNull(cache.get("example.com", DnsMessageCodec.TYPE_A, txId = 0xABCD))
        assertEquals(1L, cache.misses)
    }

    @Test
    fun tlsSniParserExtractsHostname() {
        val host = "ads.doubleclick.net".toByteArray(Charsets.US_ASCII)
        val sniEntry = ByteArrayOutputStream().apply {
            write(0x00) // host_name type
            write((host.size ushr 8) and 0xFF); write(host.size and 0xFF)
            write(host)
        }.toByteArray()
        val sniExt = ByteArrayOutputStream().apply {
            write(0x00); write(0x00) // extension_type = server_name
            val extLen = 2 + sniEntry.size
            write((extLen ushr 8) and 0xFF); write(extLen and 0xFF)
            write((sniEntry.size ushr 8) and 0xFF); write(sniEntry.size and 0xFF)
            write(sniEntry)
        }.toByteArray()
        val clientHelloBody = ByteArrayOutputStream().apply {
            write(0x03); write(0x03) // TLS 1.2
            write(ByteArray(32)) // random
            write(0x00) // session id len
            write(0x00); write(0x02); write(0x13); write(0x01) // cipher suite
            write(0x01); write(0x00) // compression method
            write((sniExt.size ushr 8) and 0xFF); write(sniExt.size and 0xFF)
            write(sniExt)
        }.toByteArray()
        val handshake = ByteArrayOutputStream().apply {
            write(0x01) // ClientHello
            write((clientHelloBody.size ushr 16) and 0xFF)
            write((clientHelloBody.size ushr 8) and 0xFF)
            write(clientHelloBody.size and 0xFF)
            write(clientHelloBody)
        }.toByteArray()
        val record = ByteArrayOutputStream().apply {
            write(0x16); write(0x03); write(0x01)
            write((handshake.size ushr 8) and 0xFF); write(handshake.size and 0xFF)
            write(handshake)
        }.toByteArray()

        assertEquals("ads.doubleclick.net", TlsSniParser.peekSni(record))
    }

    @Test
    fun ipPacketCodecBuildsAndParsesIpv4TcpAndUdp() {
        val src = InetAddress.getByName("10.111.222.1").address
        val dst = InetAddress.getByName("10.111.222.2").address
        val udpPkt = IpPacketCodec.buildUdpPacket(4, src, dst, 51234, 53, "hello".toByteArray())
        val parsedIp = IpPacketCodec.parseIp(udpPkt)!!
        assertEquals(4, parsedIp.version)
        assertEquals(IpProtocols.UDP, parsedIp.protocol)
        val udp = IpPacketCodec.parseUdp(parsedIp.payload)!!
        assertEquals(51234, udp.srcPort)
        assertEquals(53, udp.dstPort)
        assertEquals("hello", String(udp.payload))

        val tcpPkt = IpPacketCodec.buildTcpPacket(4, src, dst, 40000, 443, 100L, 200L, TcpFlags.PSH or TcpFlags.ACK, data = "abc".toByteArray())
        val parsedTcpIp = IpPacketCodec.parseIp(tcpPkt)!!
        val tcp = IpPacketCodec.parseTcp(parsedTcpIp.payload)!!
        assertEquals(40000, tcp.srcPort)
        assertEquals(443, tcp.dstPort)
        assertEquals(100L, tcp.seqNum)
        assertEquals(200L, tcp.ackNum)
        assertEquals("abc", String(tcp.payload))
    }

    @Test
    fun outboundDialerHandshakesMockSocks5AndHttpConnect() {
        // Mock SOCKS5 server with user/pass auth
        val socksServer = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        var socksTargetPort = -1
        val socksThread = thread(isDaemon = true) {
            socksServer.accept().use { s ->
                val inp = DataInputStream(s.inputStream)
                val out = s.outputStream
                assertEquals(5, inp.readUnsignedByte())
                val nMethods = inp.readUnsignedByte()
                inp.skipBytes(nMethods)
                out.write(byteArrayOf(0x05, 0x02)) // require auth
                out.flush()
                assertEquals(1, inp.readUnsignedByte())
                val uLen = inp.readUnsignedByte()
                val u = ByteArray(uLen).also { inp.readFully(it) }
                val pLen = inp.readUnsignedByte()
                val p = ByteArray(pLen).also { inp.readFully(it) }
                assertEquals("alice", String(u))
                assertEquals("secret", String(p))
                out.write(byteArrayOf(0x01, 0x00))
                out.flush()
                assertEquals(5, inp.readUnsignedByte())
                assertEquals(1, inp.readUnsignedByte()) // CONNECT
                inp.readUnsignedByte()
                val atyp = inp.readUnsignedByte()
                assertEquals(3, atyp)
                val dLen = inp.readUnsignedByte()
                val host = ByteArray(dLen).also { inp.readFully(it) }
                assertEquals("example.com", String(host))
                socksTargetPort = inp.readUnsignedShort()
                out.write(byteArrayOf(0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 80))
                out.flush()
            }
        }
        val dialer = OutboundDialer()
        dialer.dial(
            "example.com",
            8080,
            OutboundProxySettings(
                conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                protocol = OutboundProtocol.SOCKS5,
                host = "127.0.0.1",
                port = socksServer.localPort,
                username = "alice",
                password = "secret",
                bypassLan = false,
                fallbackToDirect = false
            )
        ).close()
        socksThread.join(3000)
        socksServer.close()
        assertEquals(8080, socksTargetPort)

        // Mock HTTP CONNECT server
        val httpServer = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        var receivedConnect = ""
        val httpThread = thread(isDaemon = true) {
            httpServer.accept().use { s ->
                val reader = s.inputStream.bufferedReader()
                receivedConnect = reader.readLine().orEmpty()
                while (true) {
                    val line = reader.readLine()
                    if (line.isNullOrEmpty()) break
                }
                s.outputStream.write("HTTP/1.1 200 Connection Established\r\n\r\n".toByteArray())
                s.outputStream.flush()
            }
        }
        dialer.dial(
            "example.org",
            443,
            OutboundProxySettings(
                conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                protocol = OutboundProtocol.HTTP,
                host = "127.0.0.1",
                port = httpServer.localPort,
                bypassLan = false,
                fallbackToDirect = false
            )
        ).close()
        httpThread.join(3000)
        httpServer.close()
        assertTrue(receivedConnect.startsWith("CONNECT example.org:443 HTTP/1.1"))
    }

    @Test
    fun rootCaLeafChainAndPinnedBypassAndMitmAdBlockingWork() {
        val tmpDir = Files.createTempDirectory("adgod_net_test").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            val (caCert, _) = ca.ensureLoaded()
            val leafCache = LeafCertCache(ca)
            val bypassStore = PinnedBypassStore(File(tmpDir, "pinned_bypass.json"))

            // Pinned bypass learns after 2 failures
            assertFalse(bypassStore.recordHandshakeFailure("pin.example.com", "pkg.a"))
            assertFalse(bypassStore.isBypassed("pin.example.com", "pkg.a"))
            assertTrue(bypassStore.recordHandshakeFailure("pin.example.com", "pkg.a"))
            assertTrue(bypassStore.isBypassed("pin.example.com", "pkg.a"))

            // Build trust store containing generated CA for TLS client verification
            val cf = CertificateFactory.getInstance("X.509")
            val loadedCa = cf.generateCertificate(ca.exportCertDer().inputStream())
            val ks = KeyStore.getInstance(KeyStore.getDefaultType()).apply {
                load(null, null)
                setCertificateEntry("adgod-ca", loadedCa)
            }
            val tmf = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(ks) }
            val clientSslCtx = SSLContext.getInstance("TLS").apply { init(null, tmf.trustManagers, null) }

            val adEngine = KotlinAdBlockEngine().apply {
                reload(
                    sources = listOf(FilterSource("t", "Test", FilterCategory.ADS, "||blocked-ad.example^")),
                    userRules = emptyList(),
                    allowlist = emptyList(),
                    allowlistInverted = false
                )
            }
            val threatEngine = BrowsingSecurityEngine().apply { reload("evil-phish.example") }
            val logBus = FilteringLogBus()
            val stats = StatsSqlStore(NoopSqlExecutor())
            val settings = AppSettings(
                protectionEnabled = true,
                https = HttpsSettings(enabled = true, browsersOnly = false, useBuiltinExclusions = false)
            )
            val handler = TcpConnectionHandler(
                settingsProvider = { settings },
                adBlockEngine = adEngine,
                browsingSecurityEngine = threatEngine,
                leafCertCache = leafCache,
                pinnedBypassStore = bypassStore,
                outboundDialer = OutboundDialer(),
                statsStore = stats,
                logBus = logBus,
                caInstalledProvider = { true }
            )
            val proxy = LocalHttpMitmProxy(handler)
            val port = proxy.start("127.0.0.1", 0)
            try {
                // 1. Plain HTTP threat warning page
                Socket("127.0.0.1", port).use { sock ->
                    sock.outputStream.write(
                        "GET http://evil-phish.example/login HTTP/1.1\r\nHost: evil-phish.example\r\nConnection: close\r\n\r\n"
                            .toByteArray()
                    )
                    sock.outputStream.flush()
                    val resp = sock.inputStream.readBytes().toString(Charsets.UTF_8)
                    assertTrue(resp.startsWith("HTTP/1.1 403"))
                    assertTrue(resp.contains("AdGod"))
                }

                // 2. HTTPS MITM ad block verified against Root CA
                Socket("127.0.0.1", port).use { sock ->
                    sock.soTimeout = 10_000
                    sock.outputStream.write("CONNECT blocked-ad.example:443 HTTP/1.1\r\nHost: blocked-ad.example:443\r\n\r\n".toByteArray())
                    sock.outputStream.flush()
                    val headerBuf = ByteArrayOutputStream()
                    var prev3 = 0; var prev2 = 0; var prev1 = 0
                    while (true) {
                        val b = sock.inputStream.read()
                        if (b < 0) break
                        headerBuf.write(b)
                        if (prev3 == '\r'.code && prev2 == '\n'.code && prev1 == '\r'.code && b == '\n'.code) break
                        prev3 = prev2; prev2 = prev1; prev1 = b
                    }
                    val connHeader = headerBuf.toString(Charsets.US_ASCII.name())
                    assertTrue("Expected 200 CONNECT response, got: $connHeader", connHeader.contains("200"))

                    val sslSock = clientSslCtx.socketFactory.createSocket(sock, "blocked-ad.example", 443, true) as javax.net.ssl.SSLSocket
                    val params = sslSock.sslParameters
                    params.serverNames = listOf(javax.net.ssl.SNIHostName("blocked-ad.example"))
                    sslSock.sslParameters = params
                    sslSock.startHandshake()
                    sslSock.outputStream.write("GET /ad.js HTTP/1.1\r\nHost: blocked-ad.example\r\nConnection: close\r\n\r\n".toByteArray())
                    sslSock.outputStream.flush()
                    val resp = sslSock.inputStream.readBytes().toString(Charsets.UTF_8)
                    assertTrue("Expected HTTP 204, got: $resp", resp.startsWith("HTTP/1.1 204"))
                }
            } finally {
                proxy.close()
            }
            assertNotNull(caCert)
        } finally {
            tmpDir.deleteRecursively()
        }
    }
}
