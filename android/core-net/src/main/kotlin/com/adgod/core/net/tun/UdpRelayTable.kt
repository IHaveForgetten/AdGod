package com.adgod.core.net.tun

import com.adgod.core.model.AppSettings
import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.proxy.AppFirewallEvaluator
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import java.io.Closeable
import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.StandardProtocolFamily
import java.nio.ByteBuffer
import java.nio.channels.DatagramChannel
import java.nio.channels.SelectionKey
import java.nio.channels.Selector
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executor
import java.util.concurrent.atomic.AtomicBoolean

class UdpRelayTable(
    private val scope: CoroutineScope,
    private val settingsProvider: () -> AppSettings,
    private val dnsPipeline: DnsPipeline,
    private val protector: SocketProtector,
    private val writeToTun: (ByteArray) -> Unit,
    private val appResolver: (protocol: Int, srcIp: String, srcPort: Int, dstIp: String, dstPort: Int) -> Pair<String, String>,
    private val dnsExecutor: Executor? = null,
    private val networkStateProvider: () -> Triple<Boolean, Boolean, Boolean> = { Triple(true, false, true) }
) : Closeable {
    private data class NatKey(
        val version: Int,
        val srcIp: String,
        val srcPort: Int,
        val dstIp: String,
        val dstPort: Int
    )

    private class NatEntry(
        val key: NatKey,
        val channel: DatagramChannel,
        val srcIpBytes: ByteArray,
        @Volatile var lastActiveMs: Long = System.currentTimeMillis()
    )

    private val table = ConcurrentHashMap<NatKey, NatEntry>()
    private val pendingRegistrations = ConcurrentLinkedQueue<NatEntry>()
    private val closed = AtomicBoolean(false)
    private val virtualDnsV4 = setOf("10.111.222.2")
    private val virtualDnsV6 = setOf("fd12:3456:789a::2")

    @Volatile
    private var selector: Selector? = null

    @Volatile
    private var selectorThread: Thread? = null

    private fun ensureSelectorStarted(): Selector? {
        if (closed.get()) return null
        selector?.let { return it }
        synchronized(this) {
            if (closed.get()) return null
            selector?.let { return it }
            val sel = runCatching { Selector.open() }.getOrNull() ?: return null
            selector = sel
            val t = Thread({ runSelectorLoop(sel) }, "adgod-udp-selector").apply {
                isDaemon = true
                start()
            }
            selectorThread = t
            return sel
        }
    }

    fun handleUdpPacket(ip: ParsedIpPacket, udp: ParsedUdpSegment) {
        if (closed.get()) return
        // Drop LAN multicast, broadcast, and unspecified destinations (e.g., mDNS/SSDP/IGMP-like noise)
        if (isMulticastOrBroadcast(ip.version, ip.dstIp)) return

        val settings = settingsProvider()
        val srcAddr = ip.srcAddress
        val dstAddr = ip.dstAddress

        // 1. Intercept DNS queries (port 53 or virtual TUN DNS IP) on isolated DNS executor
        if (udp.dstPort == 53 || dstAddr in virtualDnsV4 || dstAddr in virtualDnsV6) {
            val task = Runnable {
                runCatching {
                    val (appName, pkg) = runCatching {
                        appResolver(IpProtocols.UDP, srcAddr, udp.srcPort, dstAddr, udp.dstPort)
                    }.getOrDefault("System" to "")
                    val dnsReply = dnsPipeline.handleQuery(udp.payload, appName = appName, packageName = pkg)
                    val packet = IpPacketCodec.buildUdpPacket(
                        version = ip.version,
                        srcIp = ip.dstIp,
                        dstIp = ip.srcIp,
                        srcPort = udp.dstPort,
                        dstPort = udp.srcPort,
                        data = dnsReply
                    )
                    writeToTun(packet)
                }
            }
            val exec = dnsExecutor
            if (exec != null) {
                runCatching { exec.execute(task) }
            } else {
                scope.launch(Dispatchers.IO) { task.run() }
            }
            return
        }

        // 2. Optionally block QUIC (UDP 443) ONLY for apps where AppFirewallEvaluator enables filterHttps
        if (settings.protectionEnabled && settings.https.enabled && settings.https.blockQuicForFilteredApps && udp.dstPort == 443) {
            val (_, pkg) = runCatching {
                appResolver(IpProtocols.UDP, srcAddr, udp.srcPort, dstAddr, udp.dstPort)
            }.getOrDefault("System" to "")
            val (isWifi, isCellular, isScreenOn) = networkStateProvider()
            val decision = AppFirewallEvaluator.evaluate(pkg, isWifi, isCellular, isScreenOn, settings)
            if (decision.filterTraffic && decision.filterHttps) {
                return
            }
        }

        // 3. Multiplexed NIO DatagramChannel UDP NAT relay (IPv4 & IPv6)
        val sel = ensureSelectorStarted() ?: return
        val key = NatKey(ip.version, srcAddr, udp.srcPort, dstAddr, udp.dstPort)
        val existing = table[key]?.takeIf { it.channel.isOpen }
        var isNewEntry = false
        val entry = existing ?: runCatching {
            val family = if (ip.version == 6) StandardProtocolFamily.INET6 else StandardProtocolFamily.INET
            val ch = runCatching { DatagramChannel.open(family) }.getOrElse { DatagramChannel.open() }
            ch.configureBlocking(false)
            protector.protect(ch.socket())
            // Bind ephemerally before OP_READ registration so Android/Windows NIO selectors never race unbound sockets.
            runCatching { ch.bind(null) }
            val created = NatEntry(key, ch, ip.srcIp.copyOf())
            val prev = table.putIfAbsent(key, created)
            if (prev != null && prev.channel.isOpen) {
                runCatching { ch.close() }
                prev
            } else {
                if (prev != null) table[key] = created
                isNewEntry = true
                created
            }
        }.getOrNull() ?: return

        entry.lastActiveMs = System.currentTimeMillis()
        runCatching {
            val dstInet = InetAddress.getByAddress(ip.dstIp)
            entry.channel.send(ByteBuffer.wrap(udp.payload), InetSocketAddress(dstInet, udp.dstPort))
        }
        if (isNewEntry) {
            // Register OP_READ after initial send; any ultra-fast reply stays buffered in the OS socket until select().
            pendingRegistrations.offer(entry)
            sel.wakeup()
        }
    }

    private fun runSelectorLoop(sel: Selector) {
        val readBuf = ByteBuffer.allocate(16_384)
        var lastEvictMs = System.currentTimeMillis()
        try {
            while (!closed.get() && sel.isOpen) {
                drainPendingRegistrations(sel)
                sel.select(1_000L)
                if (closed.get() || !sel.isOpen) break

                val iter = sel.selectedKeys().iterator()
                while (iter.hasNext()) {
                    val selKey = iter.next()
                    iter.remove()
                    if (!selKey.isValid || !selKey.isReadable) continue
                    val entry = selKey.attachment() as? NatEntry ?: continue
                    readChannelPackets(selKey, entry, readBuf)
                }

                val now = System.currentTimeMillis()
                if (now - lastEvictMs >= EVICT_INTERVAL_MS) {
                    lastEvictMs = now
                    runCatching { evictIdle(now) }
                }
            }
        } catch (_: Exception) {
            // Selector closed during shutdown
        } finally {
            table.values.forEach { runCatching { it.channel.close() } }
            table.clear()
            runCatching { sel.close() }
        }
    }

    private fun drainPendingRegistrations(sel: Selector) {
        while (true) {
            val entry = pendingRegistrations.poll() ?: break
            if (!entry.channel.isOpen || closed.get()) continue
            runCatching {
                entry.channel.register(sel, SelectionKey.OP_READ, entry)
            }.onFailure {
                table.remove(entry.key, entry)
                runCatching { entry.channel.close() }
            }
        }
    }

    private fun readChannelPackets(selKey: SelectionKey, entry: NatEntry, readBuf: ByteBuffer) {
        try {
            while (!closed.get() && entry.channel.isOpen) {
                readBuf.clear()
                val sender = entry.channel.receive(readBuf) as? InetSocketAddress ?: break
                val len = readBuf.position()
                if (len <= 0) continue
                entry.lastActiveMs = System.currentTimeMillis()
                val data = ByteArray(len)
                readBuf.flip()
                readBuf.get(data)

                // Reply using the actual remote packet source IP & port (STUN/ICE/game compatible)
                val srcIpBytes = normalizeSenderIpBytes(entry.key.version, sender.address) ?: continue
                val reply = IpPacketCodec.buildUdpPacket(
                    version = entry.key.version,
                    srcIp = srcIpBytes,
                    dstIp = entry.srcIpBytes,
                    srcPort = sender.port,
                    dstPort = entry.key.srcPort,
                    data = data
                )
                writeToTun(reply)
            }
        } catch (_: Exception) {
            selKey.cancel()
            table.remove(entry.key, entry)
            runCatching { entry.channel.close() }
        }
    }

    private fun normalizeSenderIpBytes(expectedVersion: Int, addr: InetAddress?): ByteArray? {
        if (addr == null) return null
        val raw = addr.address
        return when (expectedVersion) {
            4 -> when {
                addr is Inet4Address && raw.size == 4 -> raw
                addr is Inet6Address && raw.size == 16 && isIpv4MappedIpv6(raw) -> raw.copyOfRange(12, 16)
                else -> null
            }
            6 -> when {
                addr is Inet6Address && raw.size == 16 -> raw
                addr is Inet4Address && raw.size == 4 -> toIpv4MappedIpv6(raw)
                else -> null
            }
            else -> null
        }
    }

    private fun evictIdle(now: Long) {
        val cutoff = now - IDLE_TIMEOUT_MS
        table.entries.removeIf { (_, entry) ->
            if (entry.lastActiveMs < cutoff || !entry.channel.isOpen) {
                runCatching { entry.channel.close() }
                true
            } else {
                false
            }
        }
        // Soft cap to prevent FD exhaustion under heavy UDP bursts
        if (table.size > MAX_NAT_ENTRIES) {
            val sorted = table.entries.sortedBy { it.value.lastActiveMs }
            val removeCount = table.size - MAX_NAT_ENTRIES
            for (i in 0 until removeCount) {
                val victim = sorted.getOrNull(i) ?: break
                if (table.remove(victim.key, victim.value)) {
                    runCatching { victim.value.channel.close() }
                }
            }
        }
    }

    override fun close() {
        if (closed.compareAndSet(false, true)) {
            selector?.wakeup()
            table.values.forEach { runCatching { it.channel.close() } }
            table.clear()
            runCatching { selectorThread?.join(500) }
            runCatching { selector?.close() }
            selector = null
            selectorThread = null
        }
    }

    companion object {
        private const val MAX_NAT_ENTRIES = 512
        private const val IDLE_TIMEOUT_MS = 60_000L
        private const val EVICT_INTERVAL_MS = 5_000L

        internal fun isMulticastOrBroadcast(version: Int, dstIp: ByteArray): Boolean = when (version) {
            4 -> if (dstIp.size < 4) true else {
                val b0 = dstIp[0].toInt() and 0xFF
                val b1 = dstIp[1].toInt() and 0xFF
                val b2 = dstIp[2].toInt() and 0xFF
                val b3 = dstIp[3].toInt() and 0xFF
                // 224.0.0.0/4 multicast, 255.255.255.255 limited broadcast, 0.0.0.0 unspecified
                (b0 and 0xF0) == 0xE0 ||
                    (b0 == 255 && b1 == 255 && b2 == 255 && b3 == 255) ||
                    (b0 == 0 && b1 == 0 && b2 == 0 && b3 == 0)
            }
            6 -> dstIp.size < 16 || (dstIp[0].toInt() and 0xFF) == 0xFF
            else -> true
        }

        private fun isIpv4MappedIpv6(b: ByteArray): Boolean =
            b.size == 16 &&
                (0 until 10).all { b[it] == 0.toByte() } &&
                b[10] == 0xFF.toByte() &&
                b[11] == 0xFF.toByte()

        private fun toIpv4MappedIpv6(v4: ByteArray): ByteArray = ByteArray(16).apply {
            this[10] = 0xFF.toByte()
            this[11] = 0xFF.toByte()
            System.arraycopy(v4, 0, this, 12, 4)
        }
    }
}
