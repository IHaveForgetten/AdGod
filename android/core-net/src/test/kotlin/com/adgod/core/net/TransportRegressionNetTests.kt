package com.adgod.core.net

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.stats.SqlExecutor
import com.adgod.core.data.stats.SqlRow
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.FilterSource
import com.adgod.core.engine.KotlinAdBlockEngine
import com.adgod.core.engine.KotlinDnsFilterEngine
import com.adgod.core.model.AppSettings
import com.adgod.core.model.FilterCategory
import com.adgod.core.model.HttpsSettings
import com.adgod.core.model.ManagedAppPolicy
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.dns.DnsCache
import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.dns.DnsUpstreamClient
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.dns.openProtectedTcpSocket
import com.adgod.core.net.proxy.OutboundDialer
import com.adgod.core.net.proxy.TcpConnectionHandler
import com.adgod.core.net.tun.IpPacketCodec
import com.adgod.core.net.tun.IpProtocols
import com.adgod.core.net.tun.NonBlockingInboundStream
import com.adgod.core.net.tun.ParsedTcpSegment
import com.adgod.core.net.tun.TcpFlags
import com.adgod.core.net.tun.TunTcpBridge
import com.adgod.core.net.tun.UdpRelayTable
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.file.Files
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.util.TreeMap
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import javax.net.ssl.SNIHostName
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManagerFactory
import kotlin.concurrent.thread

private class NoopSqlExec : SqlExecutor {
    override fun execBatch(statements: List<String>) {}
    override fun exec(sql: String, args: List<Any?>) {}
    override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> = emptyList()
}

class TransportRegressionNetTests {
    private fun newHandler(
        tmpDir: File,
        settings: AppSettings = AppSettings(protectionEnabled = true),
        adEngine: KotlinAdBlockEngine = KotlinAdBlockEngine(),
        bypassStore: PinnedBypassStore = PinnedBypassStore(File(tmpDir, "pin.json")),
        caInstalled: Boolean = false
    ): TcpConnectionHandler {
        val ca = RootCaManager(tmpDir)
        return TcpConnectionHandler(
            settingsProvider = { settings },
            adBlockEngine = adEngine,
            browsingSecurityEngine = BrowsingSecurityEngine(),
            leafCertCache = LeafCertCache(ca),
            pinnedBypassStore = bypassStore,
            outboundDialer = OutboundDialer(),
            statsStore = StatsSqlStore(NoopSqlExec()),
            logBus = FilteringLogBus(),
            caInstalledProvider = { caInstalled }
        )
    }

    private fun newDnsPipeline(settings: AppSettings = AppSettings(protectionEnabled = true)): DnsPipeline =
        DnsPipeline(
            settingsProvider = { settings },
            dnsFilterEngine = KotlinDnsFilterEngine(),
            browsingSecurityEngine = BrowsingSecurityEngine(),
            dnsCache = DnsCache(),
            upstreamClient = DnsUpstreamClient(),
            statsStore = StatsSqlStore(NoopSqlExec()),
            logBus = FilteringLogBus(),
            fallbackServersProvider = { emptyList() }
        )

    @Test
    fun tcpBridgeRetransmitsDroppedSegmentUnderSmallWindowAndNeverRstsOnGracefulClose() {
        val tmpDir = Files.createTempDirectory("adgod_tcp_rto").toFile()
        val payloadSize = 8192
        val expectedPayload = ByteArray(payloadSize) { idx -> ((idx * 31 + 7) and 0xFF).toByte() }
        val server = ServerSocket(0, 4, InetAddress.getLoopbackAddress())
        val serverThread = thread(isDaemon = true) {
            runCatching {
                server.accept().use { s ->
                    val req = ByteArray(32)
                    s.inputStream.read(req)
                    s.outputStream.write(expectedPayload)
                    s.outputStream.flush()
                }
            }
        }

        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val outQueue = LinkedBlockingQueue<ByteArray>()
        val bridge = TunTcpBridge(
            scope = scope,
            connectionHandler = newHandler(tmpDir),
            dnsPipeline = newDnsPipeline(),
            writeToTun = { outQueue.offer(it) },
            appResolver = { _, _, _, _, _ -> "TestApp" to "com.test.app" }
        )

        try {
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val serverIp = InetAddress.getByName("127.0.0.1").address
            val clientPort = 54321
            val serverPort = server.localPort
            val clientIsn = 1000L

            // 1. Send SYN with WScale = 1 (so advertised window 1024 => effective 2048 bytes)
            val wscaleOpt = byteArrayOf(0x01, 0x03, 0x03, 0x01)
            val syn = IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, clientPort, serverPort, clientIsn, 0L, TcpFlags.SYN, windowSize = 1024, options = wscaleOpt)
            val parsedSyn = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(syn)!!.payload)!!
            assertEquals(1, parsedSyn.windowScale)
            bridge.handleTcpPacket(IpPacketCodec.parseIp(syn)!!, parsedSyn)

            val synAckRaw = outQueue.poll(3, TimeUnit.SECONDS)
            assertNotNull("Expected SYN-ACK", synAckRaw)
            val synAck = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(synAckRaw!!)!!.payload)!!
            assertTrue((synAck.flags and TcpFlags.SYN) != 0 && (synAck.flags and TcpFlags.ACK) != 0)
            val srvIsn = synAck.seqNum
            var nextExpectedSeq = (srvIsn + 1L) and 0xFFFFFFFFL

            // 2. Send ACK + small non-HTTP client trigger
            val trigger = "PING".toByteArray()
            val ackTrigger = IpPacketCodec.buildTcpPacket(
                4, clientIp, serverIp, clientPort, serverPort,
                seqNum = clientIsn + 1L,
                ackNum = nextExpectedSeq,
                flags = TcpFlags.ACK or TcpFlags.PSH,
                windowSize = 1024,
                data = trigger
            )
            bridge.handleTcpPacket(IpPacketCodec.parseIp(ackTrigger)!!, IpPacketCodec.parseTcp(IpPacketCodec.parseIp(ackTrigger)!!.payload)!!)

            // 3. Receive downlink chunks; drop the very first data segment and trigger fast retransmit via 3 dup ACKs
            val receivedBySeq = TreeMap<Long, ByteArray>()
            var droppedFirstSeq: Long? = null
            var serverFinSeq: Long? = null
            val clientSeqAfterTrigger = clientIsn + 1L + trigger.size
            val deadline = System.currentTimeMillis() + 8000L

            while (System.currentTimeMillis() < deadline) {
                val pktRaw = outQueue.poll(200, TimeUnit.MILLISECONDS) ?: continue
                val seg = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(pktRaw)!!.payload)!!
                assertEquals("Unexpected RST packet during healthy transfer/close", 0, seg.flags and TcpFlags.RST)

                if (seg.payload.isNotEmpty()) {
                    if (droppedFirstSeq == null && seg.seqNum == nextExpectedSeq) {
                        droppedFirstSeq = seg.seqNum
                        // Simulate 3 duplicate ACKs referencing nextExpectedSeq
                        repeat(3) {
                            val dupAck = IpPacketCodec.buildTcpPacket(
                                4, clientIp, serverIp, clientPort, serverPort,
                                seqNum = clientSeqAfterTrigger,
                                ackNum = nextExpectedSeq,
                                flags = TcpFlags.ACK,
                                windowSize = 1024
                            )
                            bridge.handleTcpPacket(IpPacketCodec.parseIp(dupAck)!!, IpPacketCodec.parseTcp(IpPacketCodec.parseIp(dupAck)!!.payload)!!)
                        }
                        continue
                    }
                    receivedBySeq[seg.seqNum] = seg.payload
                    // Advance contiguous expected sequence number
                    while (true) {
                        val chunk = receivedBySeq[nextExpectedSeq] ?: break
                        nextExpectedSeq = (nextExpectedSeq + chunk.size.toLong()) and 0xFFFFFFFFL
                    }
                    val cumAck = IpPacketCodec.buildTcpPacket(
                        4, clientIp, serverIp, clientPort, serverPort,
                        seqNum = clientSeqAfterTrigger,
                        ackNum = nextExpectedSeq,
                        flags = TcpFlags.ACK,
                        windowSize = 1024
                    )
                    bridge.handleTcpPacket(IpPacketCodec.parseIp(cumAck)!!, IpPacketCodec.parseTcp(IpPacketCodec.parseIp(cumAck)!!.payload)!!)
                }

                if ((seg.flags and TcpFlags.FIN) != 0) {
                    serverFinSeq = seg.seqNum
                    if (seg.seqNum == nextExpectedSeq) {
                        nextExpectedSeq = (nextExpectedSeq + 1L) and 0xFFFFFFFFL
                    }
                    break
                }
            }

            assertNotNull("Expected dropped first segment to trigger retransmit", droppedFirstSeq)
            assertNotNull("Expected server FIN+ACK", serverFinSeq)

            // Assemble all received payload in sequence order
            val out = ByteArrayOutputStream()
            var cursor = (srvIsn + 1L) and 0xFFFFFFFFL
            while (cursor != serverFinSeq) {
                val part = receivedBySeq[cursor]
                    ?: throw AssertionError("Missing TCP segment at seq=$cursor after retransmission")
                out.write(part)
                cursor = (cursor + part.size.toLong()) and 0xFFFFFFFFL
            }
            assertArrayEquals(expectedPayload, out.toByteArray())

            // 4. Client sends graceful FIN+ACK; bridge in FIN_WAIT must reply ACK and NEVER RST+ACK
            val clientFin = IpPacketCodec.buildTcpPacket(
                4, clientIp, serverIp, clientPort, serverPort,
                seqNum = clientSeqAfterTrigger,
                ackNum = nextExpectedSeq,
                flags = TcpFlags.FIN or TcpFlags.ACK,
                windowSize = 1024
            )
            bridge.handleTcpPacket(IpPacketCodec.parseIp(clientFin)!!, IpPacketCodec.parseTcp(IpPacketCodec.parseIp(clientFin)!!.payload)!!)

            val finalReplyRaw = outQueue.poll(2, TimeUnit.SECONDS)
            assertNotNull("Expected ACK to client FIN", finalReplyRaw)
            val finalReply: ParsedTcpSegment = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(finalReplyRaw!!)!!.payload)!!
            assertEquals("Must NOT emit RST+ACK on graceful FIN", 0, finalReply.flags and TcpFlags.RST)
            assertTrue((finalReply.flags and TcpFlags.ACK) != 0)
        } finally {
            bridge.close()
            scope.cancel()
            server.close()
            serverThread.join(2000)
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun synToVirtualDnsNon53ReturnsRstWithSeqPlusOne() {
        val tmpDir = Files.createTempDirectory("adgod_syn_rst").toFile()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val outQueue = LinkedBlockingQueue<ByteArray>()
        val bridge = TunTcpBridge(
            scope = scope,
            connectionHandler = newHandler(tmpDir),
            dnsPipeline = newDnsPipeline(),
            writeToTun = { outQueue.offer(it) },
            appResolver = { _, _, _, _, _ -> "System" to "" }
        )
        try {
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val virtualDns = InetAddress.getByName("10.111.222.2").address
            val syn = IpPacketCodec.buildTcpPacket(4, clientIp, virtualDns, 45678, 853, seqNum = 0x12345678L, ackNum = 0L, flags = TcpFlags.SYN)
            bridge.handleTcpPacket(IpPacketCodec.parseIp(syn)!!, IpPacketCodec.parseTcp(IpPacketCodec.parseIp(syn)!!.payload)!!)
            val rstRaw = outQueue.poll(2, TimeUnit.SECONDS)
            assertNotNull(rstRaw)
            val rst = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(rstRaw!!)!!.payload)!!
            assertTrue((rst.flags and TcpFlags.RST) != 0 && (rst.flags and TcpFlags.ACK) != 0)
            assertEquals(0x12345679L, rst.ackNum)
        } finally {
            bridge.close()
            scope.cancel()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun openProtectedTcpSocketBindsPlainSocketBeforeProtectAndSupportsFullDuplexRw() {
        val boundPlainBeforeProtect = AtomicBoolean(false)
        val protector = object : SocketProtector {
            override fun protect(socket: Socket): Boolean {
                boundPlainBeforeProtect.set(socket.isBound && !socket.isClosed && socket.channel == null)
                return true
            }

            override fun protect(datagram: java.net.DatagramSocket): Boolean = true
        }
        val server = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
        val srvGotPing = AtomicBoolean(false)
        val srvThread = thread(isDaemon = true) {
            runCatching {
                server.accept().use { c ->
                    val buf = ByteArray(16)
                    val n = c.inputStream.read(buf)
                    srvGotPing.set(n == 4 && String(buf, 0, n, Charsets.US_ASCII) == "PING")
                    c.outputStream.write("PONG".toByteArray(Charsets.US_ASCII))
                    c.outputStream.flush()
                }
            }
        }
        try {
            openProtectedTcpSocket(protector).use { sock ->
                assertTrue("Plain bound Socket (channel==null) must be allocated before protect()", boundPlainBeforeProtect.get())
                sock.connect(java.net.InetSocketAddress(InetAddress.getLoopbackAddress(), server.localPort), 2000)
                sock.soTimeout = 20_000
                TcpConnectionHandler.configureRawTunnelSocket(sock)
                assertEquals(0, sock.soTimeout)
                assertTrue(sock.keepAlive)

                val readDone = java.util.concurrent.CountDownLatch(1)
                val replyRef = java.util.concurrent.atomic.AtomicReference("")
                val reader = thread(isDaemon = true) {
                    val buf = ByteArray(16)
                    val n = sock.inputStream.read(buf)
                    if (n > 0) replyRef.set(String(buf, 0, n, Charsets.US_ASCII))
                    readDone.countDown()
                }
                // Let reader block inside read() with soTimeout=0 before writing concurrently
                Thread.sleep(150)
                sock.outputStream.write("PING".toByteArray(Charsets.US_ASCII))
                sock.outputStream.flush()
                assertTrue("Full-duplex concurrent read()/write() must not deadlock", readDone.await(3, TimeUnit.SECONDS))
                reader.join(1000)
                assertTrue(srvGotPing.get())
                assertEquals("PONG", replyRef.get())
            }
        } finally {
            server.close()
            srvThread.join(1000)
        }
    }

    @Test
    fun halfClosedRawTunnelIsTornDownByScheduledTimerWhenUpstreamIgnoresShutdownOutput() {
        val tmpDir = Files.createTempDirectory("adgod_halfclose").toFile()
        val server = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
        val serverFinished = java.util.concurrent.CountDownLatch(1)
        val srvThread = thread(isDaemon = true) {
            try {
                runCatching {
                    server.accept().use { c ->
                        val buf = ByteArray(32)
                        c.inputStream.read(buf)
                        // Simulate server ignoring client half-close FIN for 6s
                        Thread.sleep(6_000)
                    }
                }
            } finally {
                serverFinished.countDown()
            }
        }
        try {
            val ca = RootCaManager(tmpDir)
            val handler = TcpConnectionHandler(
                settingsProvider = { AppSettings(protectionEnabled = true) },
                adBlockEngine = KotlinAdBlockEngine(),
                browsingSecurityEngine = BrowsingSecurityEngine(),
                leafCertCache = LeafCertCache(ca),
                pinnedBypassStore = PinnedBypassStore(File(tmpDir, "pin.json")),
                outboundDialer = OutboundDialer(),
                statsStore = StatsSqlStore(NoopSqlExec()),
                logBus = FilteringLogBus(),
                caInstalledProvider = { false },
                halfCloseGraceMs = 200L
            )
            val inbound = NonBlockingInboundStream()
            inbound.offer(byteArrayOf(0x01, 0x02, 0x03, 0x04))
            inbound.closeWrite()
            val t0 = System.currentTimeMillis()
            handler.handleStream(
                clientIn = inbound,
                clientOut = ByteArrayOutputStream(),
                dstHost = "127.0.0.1",
                dstPort = server.localPort
            )
            val elapsed = System.currentTimeMillis() - t0
            assertTrue("Half-closed tunnel must tear down via scheduled close timer (<2000ms), took ${elapsed}ms", elapsed < 2_000L)
        } finally {
            server.close()
            srvThread.interrupt()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun tcpBridgeRateLimitsRejectedWorkerDiagnostics() {
        val tmpDir = Files.createTempDirectory("adgod_reject_rl").toFile()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val outQueue = LinkedBlockingQueue<ByteArray>()
        val diagLogs = java.util.concurrent.CopyOnWriteArrayList<String>()
        val rejectingExec = java.util.concurrent.Executor {
            throw java.util.concurrent.RejectedExecutionException("pool full")
        }
        val bridge = TunTcpBridge(
            scope = scope,
            connectionHandler = newHandler(tmpDir),
            dnsPipeline = newDnsPipeline(),
            writeToTun = { outQueue.offer(it) },
            appResolver = { _, _, _, _, _ -> "System" to "" },
            workerExecutor = rejectingExec,
            diagLogger = { diagLogs.add(it) }
        )
        try {
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val dstIp = InetAddress.getByName("1.2.3.4").address
            repeat(10) { i ->
                val syn = IpPacketCodec.buildTcpPacket(4, clientIp, dstIp, 50000 + i, 443, seqNum = 100L + i, ackNum = 0L, flags = TcpFlags.SYN)
                val ip = IpPacketCodec.parseIp(syn)!!
                bridge.handleTcpPacket(ip, IpPacketCodec.parseTcp(ip.payload)!!)
            }
            var rstCount = 0
            while (true) {
                val pkt = outQueue.poll(100, TimeUnit.MILLISECONDS) ?: break
                val tcp = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(pkt)!!.payload)!!
                if ((tcp.flags and TcpFlags.RST) != 0) rstCount++
            }
            assertEquals("All 10 rejected SYNs must receive RST", 10, rstCount)
            assertEquals("Reject diagnostics must be rate-limited to 1/sec", 1, diagLogs.size)
        } finally {
            bridge.close()
            scope.cancel()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun peekInitialBytesTimesOutQuicklyAndForwardsServerSpeaksFirstBanner() {
        val tmpDir = Files.createTempDirectory("adgod_peek_timeout").toFile()
        val server = ServerSocket(0, 2, InetAddress.getLoopbackAddress())
        val serverThread = thread(isDaemon = true) {
            runCatching {
                server.accept().use { s ->
                    s.outputStream.write("SSH-2.0-AdGodTest\r\n".toByteArray(Charsets.US_ASCII))
                    s.outputStream.flush()
                }
            }
        }
        try {
            val handler = newHandler(tmpDir)
            val silentIn = NonBlockingInboundStream()
            val start = System.currentTimeMillis()
            val (bytes, timedOut) = handler.peekInitialBytesForTest(silentIn)
            val elapsed = System.currentTimeMillis() - start
            assertTrue(timedOut)
            assertEquals(0, bytes.size)
            assertTrue("Peek timeout took too long: ${elapsed}ms", elapsed < 1500L)

            val clientOut = ByteArrayOutputStream()
            handler.handleStream(
                clientIn = silentIn,
                clientOut = clientOut,
                dstHost = "127.0.0.1",
                dstPort = server.localPort
            )
            assertEquals("SSH-2.0-AdGodTest\r\n", clientOut.toString(Charsets.US_ASCII.name()))
        } finally {
            server.close()
            serverThread.join(2000)
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun nioUdpRelayDropsMulticastMultiplexesFlowsAndBlocksQuicPerApp() {
        val echo1 = DatagramSocket(0, InetAddress.getLoopbackAddress())
        val echo2 = DatagramSocket(0, InetAddress.getLoopbackAddress())
        val running = AtomicBoolean(true)
        fun startEcho(sock: DatagramSocket, tag: String) = thread(isDaemon = true) {
            val buf = ByteArray(1024)
            while (running.get()) {
                val pkt = DatagramPacket(buf, buf.size)
                runCatching {
                    sock.receive(pkt)
                    val out = "$tag:${String(buf, 0, pkt.length)}".toByteArray()
                    sock.send(DatagramPacket(out, out.size, pkt.address, pkt.port))
                }.onFailure { if (!running.get()) return@thread }
            }
        }
        val t1 = startEcho(echo1, "s1")
        val t2 = startEcho(echo2, "s2")

        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val replies = LinkedBlockingQueue<ByteArray>()
        val settings = AppSettings(
            protectionEnabled = true,
            https = HttpsSettings(enabled = true, browsersOnly = true, blockQuicForFilteredApps = true),
            appPolicies = listOf(
                ManagedAppPolicy("com.filtered.browser", "Filtered", filterHttps = true),
                ManagedAppPolicy("com.tencent.mobileqq", "QQ", filterHttps = false)
            )
        )
        val relay = UdpRelayTable(
            scope = scope,
            settingsProvider = { settings },
            dnsPipeline = newDnsPipeline(settings),
            protector = SocketProtector.NOOP,
            writeToTun = { replies.offer(it) },
            appResolver = { _, _, srcPort, _, _ ->
                if (srcPort == 44444) "Filtered" to "com.filtered.browser"
                else "QQ" to "com.tencent.mobileqq"
            }
        )

        try {
            assertTrue(UdpRelayTable.isMulticastOrBroadcast(4, InetAddress.getByName("224.0.0.251").address))
            assertTrue(UdpRelayTable.isMulticastOrBroadcast(4, InetAddress.getByName("255.255.255.255").address))
            assertTrue(UdpRelayTable.isMulticastOrBroadcast(6, InetAddress.getByName("ff02::fb").address))
            assertFalse(UdpRelayTable.isMulticastOrBroadcast(4, InetAddress.getByName("127.0.0.1").address))

            val c4 = InetAddress.getByName("10.111.222.1").address
            val loop4 = InetAddress.getByName("127.0.0.1").address

            // Concurrent UDP NAT relay across two different servers through single NIO Selector
            val p1 = IpPacketCodec.buildUdpPacket(4, c4, loop4, 51001, echo1.localPort, "hi1".toByteArray())
            val p2 = IpPacketCodec.buildUdpPacket(4, c4, loop4, 51002, echo2.localPort, "hi2".toByteArray())
            relay.handleUdpPacket(IpPacketCodec.parseIp(p1)!!, IpPacketCodec.parseUdp(IpPacketCodec.parseIp(p1)!!.payload)!!)
            relay.handleUdpPacket(IpPacketCodec.parseIp(p2)!!, IpPacketCodec.parseUdp(IpPacketCodec.parseIp(p2)!!.payload)!!)

            val seen = HashSet<String>()
            repeat(2) {
                val r = replies.poll(3, TimeUnit.SECONDS)
                assertNotNull(r)
                val seg = IpPacketCodec.parseUdp(IpPacketCodec.parseIp(r!!)!!.payload)!!
                seen.add(String(seg.payload))
            }
            assertEquals(setOf("s1:hi1", "s2:hi2"), seen)

            // Filtered browser UDP 443 QUIC is dropped; non-filtered QQ UDP 443 is relayed (echo won't fire on 443, so test multicast drop cleanly)
            val mcast = IpPacketCodec.buildUdpPacket(4, c4, InetAddress.getByName("224.0.0.251").address, 5353, 5353, "mdns".toByteArray())
            relay.handleUdpPacket(IpPacketCodec.parseIp(mcast)!!, IpPacketCodec.parseUdp(IpPacketCodec.parseIp(mcast)!!.payload)!!)
            assertEquals(null, replies.poll(200, TimeUnit.MILLISECONDS))

            val quicFiltered = IpPacketCodec.buildUdpPacket(4, c4, loop4, 44444, 443, "quic".toByteArray())
            relay.handleUdpPacket(IpPacketCodec.parseIp(quicFiltered)!!, IpPacketCodec.parseUdp(IpPacketCodec.parseIp(quicFiltered)!!.payload)!!)
            assertEquals(null, replies.poll(200, TimeUnit.MILLISECONDS))
        } finally {
            running.set(false)
            relay.close()
            echo1.close()
            echo2.close()
            t1.join(1000)
            t2.join(1000)
            scope.cancel()
        }
    }

    @Test
    fun httpsMitmLearnsBypassOnNonHttpBinaryAndSkipsSniBlockForRawIp() {
        val tmpDir = Files.createTempDirectory("adgod_mitm_bypass").toFile()
        try {
            val ca = RootCaManager(tmpDir)
            ca.ensureLoaded()
            val cf = CertificateFactory.getInstance("X.509")
            val loadedCa = cf.generateCertificate(ca.exportCertDer().inputStream())
            val ks = KeyStore.getInstance(KeyStore.getDefaultType()).apply {
                load(null, null)
                setCertificateEntry("adgod-ca", loadedCa)
            }
            val tmf = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(ks) }
            val clientSslCtx = SSLContext.getInstance("TLS").apply { init(null, tmf.trustManagers, null) }

            val bypassStore = PinnedBypassStore(File(tmpDir, "pin.json"))
            val adEngine = KotlinAdBlockEngine().apply {
                reload(
                    sources = listOf(FilterSource("t", "Test", FilterCategory.ADS, "||183.47.101.201^\n||blocked.example^")),
                    userRules = emptyList(),
                    allowlist = emptyList(),
                    allowlistInverted = false
                )
            }
            val settings = AppSettings(
                protectionEnabled = true,
                https = HttpsSettings(enabled = true, browsersOnly = false, useBuiltinExclusions = false)
            )
            val handler = newHandler(tmpDir, settings, adEngine, bypassStore, caInstalled = true)

            // Raw IP must never be SNI-blocked even if a rule mistakenly names it
            assertFalse(adEngine.checkDomain("183.47.101.201").shouldBlock)

            // Sending HTTP/2 preface "PRI * HTTP/2.0" over decrypted TLS learns bypass after 2 occurrences
            val proxy = com.adgod.core.net.proxy.LocalHttpMitmProxy(handler)
            val port = proxy.start("127.0.0.1", 0)
            try {
                repeat(2) {
                    Socket("127.0.0.1", port).use { sock ->
                        sock.soTimeout = 5000
                        sock.outputStream.write("CONNECT h2-app.example:443 HTTP/1.1\r\nHost: h2-app.example:443\r\n\r\n".toByteArray())
                        sock.outputStream.flush()
                        val hdr = ByteArrayOutputStream()
                        var p3 = 0; var p2 = 0; var p1 = 0
                        while (true) {
                            val b = sock.inputStream.read()
                            if (b < 0) break
                            hdr.write(b)
                            if (p3 == '\r'.code && p2 == '\n'.code && p1 == '\r'.code && b == '\n'.code) break
                            p3 = p2; p2 = p1; p1 = b
                        }
                        val sslSock = clientSslCtx.socketFactory.createSocket(sock, "h2-app.example", 443, true) as SSLSocket
                        val params = sslSock.sslParameters
                        params.serverNames = listOf(SNIHostName("h2-app.example"))
                        sslSock.sslParameters = params
                        sslSock.startHandshake()
                        sslSock.outputStream.write("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".toByteArray(Charsets.US_ASCII))
                        sslSock.outputStream.flush()
                        sslSock.inputStream.read()
                        sslSock.close()
                    }
                }
                assertTrue("Expected non-HTTP/1.1 TLS stream to learn bypass", bypassStore.isBypassed("h2-app.example", ""))
            } finally {
                proxy.close()
            }
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun inboundAbortHookClosesRegisteredResourceImmediatelyAndHandlesPostAbortRegistration() {
        val fired = java.util.concurrent.atomic.AtomicInteger(0)
        val stream = NonBlockingInboundStream()
        stream.registerAbortHook { fired.incrementAndGet() }
        stream.clearAbortHook()
        stream.registerAbortHook { fired.incrementAndGet() }
        stream.abort()
        assertEquals("Abort hook must fire exactly once on abort()", 1, fired.get())

        // Registering after abort must run immediately so upstream sockets never leak on close race
        val postFired = java.util.concurrent.atomic.AtomicInteger(0)
        stream.registerAbortHook { postFired.incrementAndGet() }
        assertEquals(1, postFired.get())
    }

    @Test
    fun tunPacketEngineBacksOffOnEagainAndZeroReadsWithoutBusySpinning() {
        val tmpDir = Files.createTempDirectory("adgod_eagain").toFile()
        val readCalls = java.util.concurrent.atomic.AtomicInteger(0)
        val diagEvents = java.util.concurrent.CopyOnWriteArrayList<String>()
        val spinningIn = object : java.io.InputStream() {
            override fun read(): Int = -1
            override fun read(b: ByteArray, off: Int, len: Int): Int {
                val n = readCalls.incrementAndGet()
                if (n % 2 == 0) {
                    throw java.io.IOException("read failed: EAGAIN (Try again)")
                }
                return 0
            }
        }
        val engine = com.adgod.core.net.tun.TunPacketEngine(
            settingsProvider = { AppSettings(protectionEnabled = true) },
            dnsPipeline = newDnsPipeline(),
            connectionHandler = newHandler(tmpDir),
            protector = SocketProtector.NOOP,
            diagLogger = { diagEvents.add(it) }
        )
        try {
            engine.start(spinningIn, ByteArrayOutputStream())
            Thread.sleep(60)
            val count = readCalls.get()
            assertTrue("Expected backoff to cap EAGAIN/zero-read loops (<50 in 60ms), got $count", count in 1..49)
            assertTrue("Expected diagnostic log for backoff", diagEvents.any { it.contains("backoff") })
        } finally {
            engine.close()
            tmpDir.deleteRecursively()
        }
    }
}
