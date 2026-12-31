package com.adgod.core.net

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.stats.SqlExecutor
import com.adgod.core.data.stats.SqlRow
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.KotlinAdBlockEngine
import com.adgod.core.engine.KotlinDnsFilterEngine
import com.adgod.core.model.AppSettings
import com.adgod.core.model.DnsBlockingMode
import com.adgod.core.model.DnsProtocol
import com.adgod.core.model.DnsServerPreset
import com.adgod.core.model.DnsSettings
import com.adgod.core.model.ManagedAppPolicy
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.cert.RootCaManager
import com.adgod.core.net.dns.DnsCache
import com.adgod.core.net.dns.DnsMessageCodec
import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.dns.DnsUpstreamClient
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.proxy.AppFirewallEvaluator
import com.adgod.core.net.proxy.FirewallAction
import com.adgod.core.net.proxy.OutboundDialer
import com.adgod.core.net.proxy.TcpConnectionHandler
import com.adgod.core.net.tun.IpPacketCodec
import com.adgod.core.net.tun.IpProtocols
import com.adgod.core.net.tun.NonBlockingInboundStream
import com.adgod.core.net.tun.TcpFlags
import com.adgod.core.net.tun.TunPacketEngine
import com.adgod.core.net.tun.TunTcpBridge
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import javax.net.ssl.SSLServerSocket
import kotlin.concurrent.thread

private class DummySqlExecutor : SqlExecutor {
    override fun execBatch(statements: List<String>) {}
    override fun exec(sql: String, args: List<Any?>) {}
    override fun <T> query(sql: String, args: List<Any?>, mapper: (SqlRow) -> T): List<T> = emptyList()
}

private class PacketPipeInputStream : InputStream() {
    private val queue = LinkedBlockingQueue<ByteArray>()

    @Volatile
    private var closed = false

    fun enqueue(packet: ByteArray) {
        if (!closed) queue.offer(packet)
    }

    override fun read(): Int {
        val b = ByteArray(1)
        val n = read(b, 0, 1)
        return if (n <= 0) -1 else b[0].toInt() and 0xFF
    }

    override fun read(b: ByteArray, off: Int, len: Int): Int {
        while (!closed) {
            val pkt = queue.poll(50, TimeUnit.MILLISECONDS) ?: continue
            val n = minOf(len, pkt.size)
            System.arraycopy(pkt, 0, b, off, n)
            return n
        }
        return -1
    }

    override fun close() {
        closed = true
        queue.clear()
    }
}

private class PacketCaptureOutputStream : OutputStream() {
    val packets = LinkedBlockingQueue<ByteArray>()
    override fun write(b: Int) {}
    override fun write(b: ByteArray, off: Int, len: Int) {
        packets.offer(b.copyOfRange(off, off + len))
    }

    fun takePacket(timeoutMs: Long = 5000): ByteArray? = packets.poll(timeoutMs, TimeUnit.MILLISECONDS)
}

class TunEndToEndNetTests {
    @Test
    fun independentChecksumValidatorPassesForIpv4AndIpv6AndExtensionHeaders() {
        val v4Src = InetAddress.getByName("10.111.222.1").address
        val v4Dst = InetAddress.getByName("93.184.216.34").address
        val v6Src = InetAddress.getByName("fd12:3456:789a::1").address
        val v6Dst = InetAddress.getByName("2606:2800:220:1:248:1893:25c8:1946").address

        // Odd-length UDP and TCP packets + MSS option
        val oddPayload = "Hello!".plus("X").toByteArray() // 7 bytes
        val udp4 = IpPacketCodec.buildUdpPacket(4, v4Src, v4Dst, 54321, 53, oddPayload)
        assertValidIpv4HeaderChecksum(udp4)
        assertValidL4Checksum(udp4, 4, IpProtocols.UDP)

        val udp6 = IpPacketCodec.buildUdpPacket(6, v6Src, v6Dst, 54321, 53, oddPayload)
        assertValidL4Checksum(udp6, 6, IpProtocols.UDP)

        val mssOpt = byteArrayOf(0x02, 0x04, 0x05, 0x50)
        val tcp4 = IpPacketCodec.buildTcpPacket(4, v4Src, v4Dst, 40001, 443, 1234L, 5678L, TcpFlags.SYN or TcpFlags.ACK, 65535, oddPayload, mssOpt)
        assertValidIpv4HeaderChecksum(tcp4)
        assertValidL4Checksum(tcp4, 4, IpProtocols.TCP)
        val parsedTcp4 = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(tcp4)!!.payload)!!
        assertEquals(24, parsedTcp4.headerLength)
        assertArrayEquals(oddPayload, parsedTcp4.payload)

        val tcp6 = IpPacketCodec.buildTcpPacket(6, v6Src, v6Dst, 40001, 443, 9999L, 1111L, TcpFlags.PSH or TcpFlags.ACK, 32768, oddPayload)
        assertValidL4Checksum(tcp6, 6, IpProtocols.TCP)

        // IPv4 with IP Options (IHL = 6 -> 24 bytes)
        val rawOptV4 = ByteArray(24 + 8 + 3)
        rawOptV4[0] = 0x46.toByte()
        rawOptV4[2] = 0; rawOptV4[3] = rawOptV4.size.toByte()
        rawOptV4[9] = IpProtocols.UDP.toByte()
        System.arraycopy(v4Src, 0, rawOptV4, 12, 4)
        System.arraycopy(v4Dst, 0, rawOptV4, 16, 4)
        rawOptV4[24] = 0x30; rawOptV4[25] = 0x39
        rawOptV4[26] = 0x00; rawOptV4[27] = 0x35
        rawOptV4[28] = 0x00; rawOptV4[29] = 11
        val parsedOptV4 = IpPacketCodec.parseIp(rawOptV4)!!
        assertEquals(24, parsedOptV4.headerLength)
        assertEquals(3, IpPacketCodec.parseUdp(parsedOptV4.payload)!!.payload.size)

        // Truncated IPv4 & non-zero fragment offset rejected cleanly
        assertNull(IpPacketCodec.parseIp(udp4, udp4.size - 1))
        val frag = udp4.copyOf()
        frag[6] = 0x00; frag[7] = 0x10 // offset = 16
        assertNull(IpPacketCodec.parseIp(frag))

        // IPv6 with Hop-by-Hop (0) + Destination Options (60) wrapping UDP
        val udpInner = ByteArray(8 + 2).apply {
            this[0] = 0x10; this[1] = 0x00
            this[2] = 0x00; this[3] = 0x35
            this[4] = 0x00; this[5] = 10
        }
        val hbh = byteArrayOf(60, 0, 0, 0, 0, 0, 0, 0) // next=DestOpts(60), len=8
        val dstOpt = byteArrayOf(IpProtocols.UDP.toByte(), 0, 0, 0, 0, 0, 0, 0) // next=UDP, len=8
        val ipv6WithExt = ByteArray(40 + 8 + 8 + udpInner.size)
        ipv6WithExt[0] = 0x60
        val pl = hbh.size + dstOpt.size + udpInner.size
        ipv6WithExt[4] = ((pl ushr 8) and 0xFF).toByte()
        ipv6WithExt[5] = (pl and 0xFF).toByte()
        ipv6WithExt[6] = 0 // Hop-by-Hop
        System.arraycopy(v6Src, 0, ipv6WithExt, 8, 16)
        System.arraycopy(v6Dst, 0, ipv6WithExt, 24, 16)
        System.arraycopy(hbh, 0, ipv6WithExt, 40, 8)
        System.arraycopy(dstOpt, 0, ipv6WithExt, 48, 8)
        System.arraycopy(udpInner, 0, ipv6WithExt, 56, udpInner.size)
        val parsedV6Ext = IpPacketCodec.parseIp(ipv6WithExt)!!
        assertEquals(IpProtocols.UDP, parsedV6Ext.protocol)
        assertEquals(56, parsedV6Ext.headerLength)
        assertEquals(53, IpPacketCodec.parseUdp(parsedV6Ext.payload)!!.dstPort)
    }

    @Test
    fun tcpBridgeHandlesOptionsDupSynCrossThreadOutOfOrderLargePayloadAndHalfClose() {
        val uploadSize = 160 * 1024
        val uploadBytes = ByteArray(uploadSize) { (it * 31 + 7).toByte() }
        val responseBytes = ByteArray(uploadSize) { (it * 17 + 3).toByte() }
        val serverReceived = ByteArrayOutputStream()
        val serverSawClientEof = CountDownLatch(1)

        val server = ServerSocket(0, 4, InetAddress.getLoopbackAddress())
        val serverThread = thread(isDaemon = true) {
            server.accept().use { sock ->
                sock.soTimeout = 10_000
                val inp = sock.inputStream
                val buf = ByteArray(8192)
                while (true) {
                    val n = inp.read(buf)
                    if (n < 0) {
                        serverSawClientEof.countDown()
                        break
                    }
                    serverReceived.write(buf, 0, n)
                }
                // Wait briefly after seeing client FIN to prove half-close keeps downlink alive
                Thread.sleep(60)
                sock.outputStream.write(responseBytes)
                sock.outputStream.flush()
            }
        }

        val tmpDir = Files.createTempDirectory("adgod_tun_tcp").toFile()
        val tunIn = PacketPipeInputStream()
        val tunOut = PacketCaptureOutputStream()
        val engine = buildTestTunEngine(tmpDir, AppSettings(protectionEnabled = true))

        try {
            engine.start(tunIn, tunOut)
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val serverIp = InetAddress.getByName("127.0.0.1").address
            val srcPort = 45678
            val dstPort = server.localPort
            val clientIsn = 1000L

            // SYN with 20 bytes of Android-style options (MSS=1460, SACK, TS, NOP, WScale)
            val synOpts = byteArrayOf(
                0x02, 0x04, 0x05, 0xB4.toByte(), // MSS=1460
                0x04, 0x02, // SACK permitted
                0x08, 0x0A, 0, 0, 0, 1, 0, 0, 0, 0, // Timestamps
                0x01, // NOP
                0x03, 0x03, 0x07 // Window scale = 7
            )
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, clientIsn, 0L, TcpFlags.SYN, options = synOpts))
            val synAckRaw = tunOut.takePacket()!!
            assertValidIpv4HeaderChecksum(synAckRaw)
            assertValidL4Checksum(synAckRaw, 4, IpProtocols.TCP)
            val synAck = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(synAckRaw)!!.payload)!!
            assertEquals(TcpFlags.SYN or TcpFlags.ACK, synAck.flags)
            assertEquals(clientIsn + 1L, synAck.ackNum)
            assertEquals(28, synAck.headerLength) // includes 4-byte MSS + 1-byte NOP + 3-byte WScale(0)
            assertEquals(0, synAck.windowScale)

            // Duplicate SYN retransmission must return same server seq idempotently
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, clientIsn, 0L, TcpFlags.SYN, options = synOpts))
            val dupSynAckRaw = tunOut.takePacket()!!
            val dupSynAck = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(dupSynAckRaw)!!.payload)!!
            assertEquals(synAck.seqNum, dupSynAck.seqNum)

            // Final handshake ACK
            var nextSeq = clientIsn + 1L
            val serverNextSeq = (synAck.seqNum + 1L) and 0xFFFFFFFFL
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, nextSeq, serverNextSeq, TcpFlags.ACK))

            // Split 160 KB upload into 1200-byte segments; swap adjacent pairs + duplicate first segment + send across threads
            val segs = mutableListOf<Pair<Long, ByteArray>>()
            var off = 0
            while (off < uploadBytes.size) {
                val len = minOf(1200, uploadBytes.size - off)
                segs.add(nextSeq to uploadBytes.copyOfRange(off, off + len))
                nextSeq = (nextSeq + len.toLong()) and 0xFFFFFFFFL
                off += len
            }
            val reordered = mutableListOf<Pair<Long, ByteArray>>()
            var i = 0
            while (i < segs.size) {
                if (i + 1 < segs.size) {
                    reordered.add(segs[i + 1])
                    reordered.add(segs[i])
                } else {
                    reordered.add(segs[i])
                }
                i += 2
            }
            // Add a duplicate copy of segment 0
            reordered.add(3, segs[0])

            val tA = thread {
                for (idx in 0 until reordered.size / 2) {
                    val (seq, data) = reordered[idx]
                    tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, seq, serverNextSeq, TcpFlags.PSH or TcpFlags.ACK, data = data))
                }
            }
            val tB = thread {
                for (idx in reordered.size / 2 until reordered.size) {
                    val (seq, data) = reordered[idx]
                    tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, seq, serverNextSeq, TcpFlags.PSH or TcpFlags.ACK, data = data))
                }
            }
            tA.join(5000)
            tB.join(5000)

            // Client half-closes immediately with FIN after final upload byte
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, nextSeq, serverNextSeq, TcpFlags.FIN or TcpFlags.ACK))

            // Collect server response packets until server FIN
            val downlink = ByteArrayOutputStream()
            var expectedServerSeq = serverNextSeq
            var sawServerFin = false
            val deadline = System.currentTimeMillis() + 12_000L
            while (!sawServerFin && System.currentTimeMillis() < deadline) {
                val raw = tunOut.takePacket(1000) ?: continue
                assertValidIpv4HeaderChecksum(raw)
                assertValidL4Checksum(raw, 4, IpProtocols.TCP)
                val seg = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(raw)!!.payload)!!
                if (seg.payload.isNotEmpty() && seg.seqNum == expectedServerSeq) {
                    downlink.write(seg.payload)
                    expectedServerSeq = (expectedServerSeq + seg.payload.size.toLong()) and 0xFFFFFFFFL
                }
                if ((seg.flags and TcpFlags.FIN) != 0) {
                    sawServerFin = true
                }
            }

            serverThread.join(5000)
            assertTrue("Server should observe client FIN half-close EOF", serverSawClientEof.await(2, TimeUnit.SECONDS))
            assertTrue("Client should receive server FIN after response", sawServerFin)
            assertArrayEquals("Upload mismatch", uploadBytes, serverReceived.toByteArray())
            assertArrayEquals("Downlink response mismatch", responseBytes, downlink.toByteArray())
        } finally {
            engine.close()
            tunIn.close()
            server.close()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun tcpBridgePassthroughHandlesFragmentedLargeTlsClientHelloUsingRealDstIp() {
        val tmpDir = Files.createTempDirectory("adgod_tun_tls").toFile()
        val rawServer = ServerSocket(0, 2, InetAddress.getLoopbackAddress())
        val rawGotFullHello = CountDownLatch(1)
        val rawReceived = ByteArrayOutputStream()
        val clientHello = buildSyntheticTlsClientHello("nonexistent-sni.invalid", paddingBytes = 1650)
        val rawThread = thread(isDaemon = true) {
            rawServer.accept().use { sock ->
                sock.soTimeout = 5000
                val inp = sock.inputStream
                val buf = ByteArray(4096)
                while (rawReceived.size() < clientHello.size) {
                    val n = inp.read(buf)
                    if (n < 0) break
                    rawReceived.write(buf, 0, n)
                }
                if (rawReceived.size() == clientHello.size) {
                    rawGotFullHello.countDown()
                }
                sock.outputStream.write(byteArrayOf(0x16, 0x03, 0x03, 0x00, 0x04, 0x02, 0x00, 0x00, 0x00))
                sock.outputStream.flush()
            }
        }

        val tunIn = PacketPipeInputStream()
        val tunOut = PacketCaptureOutputStream()
        val engine = buildTestTunEngine(tmpDir, AppSettings(protectionEnabled = true))

        try {
            engine.start(tunIn, tunOut)
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val serverIp = InetAddress.getByName("127.0.0.1").address
            val srcPort = 49123
            val dstPort = rawServer.localPort

            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, 500L, 0L, TcpFlags.SYN))
            val synAck = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(tunOut.takePacket()!!)!!.payload)!!
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, 501L, synAck.seqNum + 1L, TcpFlags.ACK))

            // Deliberately fragment the ~1.8KB ClientHello across 3 segments: 3 bytes, 700 bytes, rest
            val part1 = clientHello.copyOfRange(0, 3)
            val part2 = clientHello.copyOfRange(3, 703)
            val part3 = clientHello.copyOfRange(703, clientHello.size)
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, 501L, synAck.seqNum + 1L, TcpFlags.PSH or TcpFlags.ACK, data = part1))
            Thread.sleep(20)
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, 504L, synAck.seqNum + 1L, TcpFlags.PSH or TcpFlags.ACK, data = part2))
            Thread.sleep(20)
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, serverIp, srcPort, dstPort, 1204L, synAck.seqNum + 1L, TcpFlags.PSH or TcpFlags.ACK, data = part3))

            assertTrue("Server must receive full fragmented ClientHello via real dstIp", rawGotFullHello.await(5, TimeUnit.SECONDS))
            assertArrayEquals(clientHello, rawReceived.toByteArray())

            var gotServerHello = false
            val deadline = System.currentTimeMillis() + 5000L
            while (!gotServerHello && System.currentTimeMillis() < deadline) {
                val pkt = tunOut.takePacket(1000) ?: continue
                val seg = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(pkt)!!.payload)!!
                if (seg.payload.isNotEmpty() && seg.payload[0] == 0x16.toByte()) {
                    gotServerHello = true
                }
            }
            assertTrue("Client must receive ServerHello back through TUN", gotServerHello)
            rawThread.join(3000)
        } finally {
            engine.close()
            tunIn.close()
            rawServer.close()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun tcpBridgeFastFailsVirtualDnsPort853WithRst() {
        val tmpDir = Files.createTempDirectory("adgod_tun_rst").toFile()
        val tunIn = PacketPipeInputStream()
        val tunOut = PacketCaptureOutputStream()
        val engine = buildTestTunEngine(tmpDir, AppSettings(protectionEnabled = true))
        try {
            engine.start(tunIn, tunOut)
            val clientIp = InetAddress.getByName("10.111.222.1").address
            val virtualDns = InetAddress.getByName("10.111.222.2").address
            tunIn.enqueue(IpPacketCodec.buildTcpPacket(4, clientIp, virtualDns, 51000, 853, 777L, 0L, TcpFlags.SYN))
            val raw = tunOut.takePacket(3000)!!
            assertValidIpv4HeaderChecksum(raw)
            assertValidL4Checksum(raw, 4, IpProtocols.TCP)
            val tcp = IpPacketCodec.parseTcp(IpPacketCodec.parseIp(raw)!!.payload)!!
            assertEquals(TcpFlags.RST or TcpFlags.ACK, tcp.flags)
        } finally {
            engine.close()
            tunIn.close()
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun udpDnsRestoresDohTxIdFallsBackOnDeadPrimaryAndRelaysNonDnsUdpAndIpv6Dns() {
        val tmpDir = Files.createTempDirectory("adgod_tun_udp").toFile()
        // 1. Mock DoH server returning TX ID = 0 (strict RFC 8484)
        val dohServer = ServerSocket(0, 4, InetAddress.getLoopbackAddress())
        val dohHits = AtomicInteger(0)
        val dohThread = thread(isDaemon = true) {
            repeat(2) {
                runCatching {
                    dohServer.accept().use { sock ->
                        sock.soTimeout = 4000
                        val inp = BufferedInputStream(sock.inputStream)
                        var cl = 0
                        while (true) {
                            val line = readAsciiLine(inp) ?: break
                            if (line.isEmpty()) break
                            if (line.startsWith("Content-Length:", ignoreCase = true)) {
                                cl = line.substringAfter(':').trim().toIntOrNull() ?: 0
                            }
                        }
                        val query = inp.readNBytes(cl)
                        dohHits.incrementAndGet()
                        val canned = DnsMessageCodec.rewriteTransactionId(
                            DnsMessageCodec.buildBlockedResponse(query, DnsBlockingMode.ZERO_IP),
                            0 // deliberately zero TX ID per RFC 8484
                        )
                        val hdr = "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: ${canned.size}\r\nConnection: close\r\n\r\n"
                        sock.outputStream.write(hdr.toByteArray(Charsets.ISO_8859_1))
                        sock.outputStream.write(canned)
                        sock.outputStream.flush()
                    }
                }
            }
        }

        // 2. Fallback UDP DNS server
        val fallbackDns = DatagramSocket(0, InetAddress.getLoopbackAddress())
        val fallbackThread = thread(isDaemon = true) {
            val buf = ByteArray(1024)
            runCatching {
                fallbackDns.soTimeout = 5000
                val pkt = DatagramPacket(buf, buf.size)
                fallbackDns.receive(pkt)
                val q = buf.copyOf(pkt.length)
                val reply = DnsMessageCodec.buildBlockedResponse(q, DnsBlockingMode.ZERO_IP)
                fallbackDns.send(DatagramPacket(reply, reply.size, pkt.address, pkt.port))
            }
        }

        // 3. Non-DNS UDP echo server
        val echoUdp = DatagramSocket(0, InetAddress.getLoopbackAddress())
        val echoThread = thread(isDaemon = true) {
            val buf = ByteArray(1024)
            runCatching {
                echoUdp.soTimeout = 15_000
                val pkt = DatagramPacket(buf, buf.size)
                echoUdp.receive(pkt)
                val msg = ("echo:" + String(buf, 0, pkt.length)).toByteArray()
                echoUdp.send(DatagramPacket(msg, msg.size, pkt.address, pkt.port))
            }
        }

        try {
            // Verify DoH TX ID restoration
            val upstream = DnsUpstreamClient()
            val dohPreset = DnsServerPreset(
                id = "mock-doh",
                name = "Mock DoH",
                protocol = DnsProtocol.DOH,
                endpoint = "http://127.0.0.1:${dohServer.localPort}/dns-query",
                bootstrapIp = "127.0.0.1"
            )
            val q1 = DnsMessageCodec.buildQuery("a.example.com", txId = 0xBEEF)
            val r1 = upstream.resolve(q1, dohPreset)
            assertEquals(0xBEEF, DnsMessageCodec.parseResponse(r1)!!.transactionId)
            val q2 = DnsMessageCodec.buildQuery("b.example.com", txId = 0xCAFE)
            val r2 = upstream.resolve(q2, dohPreset)
            assertEquals(0xCAFE, DnsMessageCodec.parseResponse(r2)!!.transactionId)
            assertEquals(2, dohHits.get())

            // Verify fallback chain when primary DNS is dead (use closed port)
            val deadPort = ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { it.localPort }
            val fallbackPreset = DnsServerPreset(
                id = "fb-udp",
                name = "Local Fallback",
                protocol = DnsProtocol.UDP,
                endpoint = "127.0.0.1:${fallbackDns.localPort}",
                bootstrapIp = "127.0.0.1"
            )
            val settings = AppSettings(
                protectionEnabled = true,
                dns = DnsSettings(
                    selectedServerId = "dead-udp",
                    servers = listOf(
                        DnsServerPreset("dead-udp", "Dead", protocol = DnsProtocol.UDP, endpoint = "127.0.0.1:$deadPort", bootstrapIp = "127.0.0.1")
                    ),
                    cacheEnabled = false
                )
            )
            val dnsPipe = DnsPipeline(
                settingsProvider = { settings },
                dnsFilterEngine = KotlinDnsFilterEngine(),
                browsingSecurityEngine = BrowsingSecurityEngine(),
                dnsCache = DnsCache(),
                upstreamClient = upstream,
                statsStore = StatsSqlStore(DummySqlExecutor()),
                logBus = FilteringLogBus(),
                fallbackServersProvider = { listOf(fallbackPreset) }
            )
            val fbReply = dnsPipe.handleQuery(DnsMessageCodec.buildQuery("fallback.test", txId = 0x1357))
            val parsedFb = DnsMessageCodec.parseResponse(fbReply)!!
            assertEquals(0x1357, parsedFb.transactionId)
            assertEquals(DnsMessageCodec.RCODE_NOERROR, parsedFb.rcode)

            // Verify non-DNS UDP NAT relay & IPv6 DNS reply checksum via TunPacketEngine
            val tunIn = PacketPipeInputStream()
            val tunOut = PacketCaptureOutputStream()
            val tunDnsPipe = DnsPipeline(
                settingsProvider = { AppSettings(protectionEnabled = true) },
                dnsFilterEngine = KotlinDnsFilterEngine().apply { reload(listOf("t" to "||ad.example^"), emptyList()) },
                browsingSecurityEngine = BrowsingSecurityEngine(),
                dnsCache = DnsCache(),
                upstreamClient = upstream,
                statsStore = StatsSqlStore(DummySqlExecutor()),
                logBus = FilteringLogBus(),
                fallbackServersProvider = { emptyList() }
            )
            val engine2 = buildTestTunEngine(tmpDir, AppSettings(protectionEnabled = true), customDnsPipeline = tunDnsPipe)
            try {
                engine2.start(tunIn, tunOut)
                val v4Client = InetAddress.getByName("10.111.222.1").address
                val v4Echo = InetAddress.getByName("127.0.0.1").address
                tunIn.enqueue(IpPacketCodec.buildUdpPacket(4, v4Client, v4Echo, 52000, echoUdp.localPort, "ping".toByteArray()))
                val echoRaw = tunOut.takePacket(4000)!!
                assertValidIpv4HeaderChecksum(echoRaw)
                assertValidL4Checksum(echoRaw, 4, IpProtocols.UDP)
                val echoParsed = IpPacketCodec.parseUdp(IpPacketCodec.parseIp(echoRaw)!!.payload)!!
                assertEquals("echo:ping", String(echoParsed.payload))

                // IPv6 DNS query to virtual IPv6 DNS server
                val v6Client = InetAddress.getByName("fd12:3456:789a::1").address
                val v6Dns = InetAddress.getByName("fd12:3456:789a::2").address
                val v6Query = DnsMessageCodec.buildQuery("ad.example", DnsMessageCodec.TYPE_AAAA, txId = 0x2468)
                tunIn.enqueue(IpPacketCodec.buildUdpPacket(6, v6Client, v6Dns, 53000, 53, v6Query))
                val v6Raw = tunOut.takePacket(4000)!!
                assertValidL4Checksum(v6Raw, 6, IpProtocols.UDP)
                val v6Resp = IpPacketCodec.parseUdp(IpPacketCodec.parseIp(v6Raw)!!.payload)!!
                assertEquals(0x2468, DnsMessageCodec.parseResponse(v6Resp.payload)!!.transactionId)
            } finally {
                engine2.close()
                tunIn.close()
            }
        } finally {
            dohServer.close()
            fallbackDns.close()
            echoUdp.close()
            dohThread.join(2000)
            fallbackThread.join(2000)
            echoThread.join(2000)
            tmpDir.deleteRecursively()
        }
    }

    @Test
    fun appFirewallAlwaysAllowsUnknownAndSystemPackagesAndSeqDiffWrapsCorrectly() {
        val restrictive = AppSettings(
            protectionEnabled = true,
            https = com.adgod.core.model.HttpsSettings(enabled = true, browsersOnly = true),
            appPolicies = listOf(
                ManagedAppPolicy("", "Blank", allowWifi = false, allowCellular = false, allowScreenOff = false, filterHttps = true),
                ManagedAppPolicy("android", "Android System", allowWifi = false, allowCellular = false, allowScreenOff = false, filterHttps = true)
            )
        )
        val blankDec = AppFirewallEvaluator.evaluate("", isWifi = true, isCellular = true, isScreenOn = false, settings = restrictive)
        assertEquals(FirewallAction.ALLOW, blankDec.action)
        assertFalse(blankDec.filterHttps)

        val sysDec = AppFirewallEvaluator.evaluate("android", isWifi = false, isCellular = true, isScreenOn = false, settings = restrictive)
        assertEquals(FirewallAction.ALLOW, sysDec.action)
        assertFalse(sysDec.filterHttps)

        // RFC 1982 32-bit wrap-around sequence arithmetic
        assertTrue(TunTcpBridge.seqDiff(0x00000005L, 0xFFFFFFFDL) == 8)
        assertTrue(TunTcpBridge.seqDiff(0xFFFFFFFDL, 0x00000005L) == -8)
        assertTrue(TunTcpBridge.seqDiff(0xFFFFFFFFL, 0xFFFFFFFFL) == 0)

        // NonBlockingInboundStream multi-thread producer safety (no Write end dead)
        val inbound = NonBlockingInboundStream()
        val writers = (0 until 4).map { id ->
            thread {
                repeat(50) {
                    assertTrue(inbound.offer(byteArrayOf(id.toByte(), it.toByte())))
                }
            }
        }
        writers.forEach { it.join(3000) }
        inbound.closeWrite()
        val drained = inbound.readBytes()
        assertEquals(4 * 50 * 2, drained.size)
    }

    private fun buildTestTunEngine(
        tmpDir: File,
        settings: AppSettings,
        customDnsPipeline: DnsPipeline? = null
    ): TunPacketEngine {
        val ca = RootCaManager(tmpDir)
        val stats = StatsSqlStore(DummySqlExecutor())
        val logBus = FilteringLogBus()
        val dnsPipe = customDnsPipeline ?: DnsPipeline(
            settingsProvider = { settings },
            dnsFilterEngine = KotlinDnsFilterEngine(),
            browsingSecurityEngine = BrowsingSecurityEngine(),
            dnsCache = DnsCache(),
            upstreamClient = DnsUpstreamClient(),
            statsStore = stats,
            logBus = logBus,
            fallbackServersProvider = { emptyList() }
        )
        val handler = TcpConnectionHandler(
            settingsProvider = { settings },
            adBlockEngine = KotlinAdBlockEngine(),
            browsingSecurityEngine = BrowsingSecurityEngine(),
            leafCertCache = LeafCertCache(ca),
            pinnedBypassStore = PinnedBypassStore(File(tmpDir, "pin.json")),
            outboundDialer = OutboundDialer(),
            statsStore = stats,
            logBus = logBus,
            caInstalledProvider = { false }
        )
        return TunPacketEngine(
            settingsProvider = { settings },
            dnsPipeline = dnsPipe,
            connectionHandler = handler,
            protector = SocketProtector.NOOP
        )
    }

    private fun buildSyntheticTlsClientHello(sniHost: String, paddingBytes: Int): ByteArray {
        val host = sniHost.toByteArray(Charsets.US_ASCII)
        val sniEntry = ByteArrayOutputStream().apply {
            write(0x00)
            write((host.size ushr 8) and 0xFF); write(host.size and 0xFF)
            write(host)
        }.toByteArray()
        val sniExt = ByteArrayOutputStream().apply {
            write(0x00); write(0x00)
            val extLen = 2 + sniEntry.size
            write((extLen ushr 8) and 0xFF); write(extLen and 0xFF)
            write((sniEntry.size ushr 8) and 0xFF); write(sniEntry.size and 0xFF)
            write(sniEntry)
        }.toByteArray()
        val padExt = ByteArrayOutputStream().apply {
            write(0x00); write(0x15) // padding extension
            write((paddingBytes ushr 8) and 0xFF); write(paddingBytes and 0xFF)
            write(ByteArray(paddingBytes))
        }.toByteArray()
        val extBytes = ByteArrayOutputStream().apply {
            write(padExt)
            write(sniExt) // place SNI AFTER huge padding so > 1650 bytes!
        }.toByteArray()
        val body = ByteArrayOutputStream().apply {
            write(0x03); write(0x03)
            write(ByteArray(32))
            write(0x00)
            write(0x00); write(0x02); write(0x13); write(0x01)
            write(0x01); write(0x00)
            write((extBytes.size ushr 8) and 0xFF); write(extBytes.size and 0xFF)
            write(extBytes)
        }.toByteArray()
        val handshake = ByteArrayOutputStream().apply {
            write(0x01)
            write((body.size ushr 16) and 0xFF)
            write((body.size ushr 8) and 0xFF)
            write(body.size and 0xFF)
            write(body)
        }.toByteArray()
        return ByteArrayOutputStream().apply {
            write(0x16); write(0x03); write(0x01)
            write((handshake.size ushr 8) and 0xFF); write(handshake.size and 0xFF)
            write(handshake)
        }.toByteArray()
    }

    private fun readAsciiLine(inp: BufferedInputStream): String? {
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

    private fun assertValidIpv4HeaderChecksum(pkt: ByteArray) {
        val ihl = (pkt[0].toInt() and 0x0F) * 4
        assertEquals("Invalid IPv4 header checksum", 0, independentInternetChecksum(pkt, 0, ihl))
    }

    private fun assertValidL4Checksum(pkt: ByteArray, version: Int, protocol: Int) {
        val parsed = IpPacketCodec.parseIp(pkt)
        assertNotNull(parsed)
        val seg = parsed!!.payload
        val pseudo = ByteArrayOutputStream()
        pseudo.write(parsed.srcIp)
        pseudo.write(parsed.dstIp)
        if (version == 4) {
            pseudo.write(0)
            pseudo.write(protocol and 0xFF)
            pseudo.write((seg.size ushr 8) and 0xFF)
            pseudo.write(seg.size and 0xFF)
        } else {
            pseudo.write((seg.size ushr 24) and 0xFF)
            pseudo.write((seg.size ushr 16) and 0xFF)
            pseudo.write((seg.size ushr 8) and 0xFF)
            pseudo.write(seg.size and 0xFF)
            pseudo.write(0); pseudo.write(0); pseudo.write(0)
            pseudo.write(protocol and 0xFF)
        }
        pseudo.write(seg)
        val all = pseudo.toByteArray()
        val result = independentInternetChecksum(all, 0, all.size)
        assertEquals("Invalid IPv$version L4(proto=$protocol) checksum", 0, result)
    }

    private fun independentInternetChecksum(buf: ByteArray, offset: Int, length: Int): Int {
        var sum = 0L
        var i = offset
        val end = offset + length
        while (i + 1 < end) {
            sum += ((buf[i].toInt() and 0xFF) shl 8) or (buf[i + 1].toInt() and 0xFF)
            i += 2
        }
        if (i < end) sum += ((buf[i].toInt() and 0xFF) shl 8)
        while ((sum ushr 16) != 0L) sum = (sum and 0xFFFFL) + (sum ushr 16)
        return (sum.inv() and 0xFFFFL).toInt()
    }
}
