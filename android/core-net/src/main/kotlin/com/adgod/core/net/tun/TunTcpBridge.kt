package com.adgod.core.net.tun

import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.proxy.TcpConnectionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import java.io.Closeable
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream
import java.util.ArrayDeque
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * InputStream capability allowing bounded-timeout initial packet peeking without treating
 * a read timeout (e.g., server-speaks-first protocols) as EOF.
 */
interface TimedPeekInputStream {
    /**
     * Reads up to [len] bytes into [buf] waiting at most [timeoutMs].
     * Returns >0 bytes read, 0 on timeout (stream still open), or -1 on EOF/abort.
     */
    fun readWithTimeout(buf: ByteArray, off: Int = 0, len: Int = buf.size, timeoutMs: Long): Int
}

interface AbortableInputStream {
    fun registerAbortHook(hook: () -> Unit)
    fun clearAbortHook()
    fun abortStream()
}

/**
 * Thread-safe byte queue InputStream replacing PipedInputStream/PipedOutputStream.
 * - Never binds to a specific writer thread (eliminates "Write end dead" on Dispatchers.IO).
 * - Producer offer() NEVER blocks the single TUN packet reader loop (eliminates global deadlock).
 * - Advertises remaining receive window capacity to apply clean TCP backpressure.
 */
internal class NonBlockingInboundStream(
    private val advertisedCapacityBytes: Int = 256 * 1024,
    private val hardLimitBytes: Int = 2 * 1024 * 1024
) : InputStream(), TimedPeekInputStream, AbortableInputStream {
    private val lock = ReentrantLock()
    private val notEmpty = lock.newCondition()
    private val chunks = ArrayDeque<ByteArray>()
    private var headOffset = 0
    private var bufferedBytes = 0
    private var writeClosed = false
    private var aborted = false
    private var abortHook: (() -> Unit)? = null

    override fun registerAbortHook(hook: () -> Unit) {
        val runNow = lock.withLock {
            if (aborted) {
                true
            } else {
                abortHook = hook
                false
            }
        }
        if (runNow) {
            runCatching { hook() }
        }
    }

    override fun clearAbortHook() {
        lock.withLock {
            abortHook = null
        }
    }

    fun offer(data: ByteArray): Boolean {
        if (data.isEmpty()) return true
        lock.withLock {
            if (aborted || writeClosed) return false
            if (bufferedBytes + data.size > hardLimitBytes) return false
            chunks.addLast(data.copyOf())
            bufferedBytes += data.size
            notEmpty.signalAll()
            return true
        }
    }

    fun closeWrite() {
        lock.withLock {
            if (!writeClosed) {
                writeClosed = true
                notEmpty.signalAll()
            }
        }
    }

    fun abort() {
        val hook = lock.withLock {
            aborted = true
            writeClosed = true
            chunks.clear()
            headOffset = 0
            bufferedBytes = 0
            notEmpty.signalAll()
            val h = abortHook
            abortHook = null
            h
        }
        if (hook != null) {
            runCatching { hook() }
        }
    }

    fun advertisedWindow(): Int = lock.withLock {
        (advertisedCapacityBytes - bufferedBytes).coerceIn(0, 65535)
    }

    override fun available(): Int = lock.withLock { bufferedBytes }

    override fun read(): Int {
        val single = ByteArray(1)
        val n = read(single, 0, 1)
        return if (n <= 0) -1 else (single[0].toInt() and 0xFF)
    }

    override fun read(b: ByteArray, off: Int, len: Int): Int {
        if (len == 0) return 0
        lock.withLock {
            while (bufferedBytes == 0 && !writeClosed && !aborted) {
                try {
                    notEmpty.await()
                } catch (_: InterruptedException) {
                    Thread.currentThread().interrupt()
                    return -1
                }
            }
            if (aborted && bufferedBytes == 0) return -1
            if (bufferedBytes == 0 && writeClosed) return -1
            return copyBufferedLocked(b, off, len)
        }
    }

    override fun readWithTimeout(buf: ByteArray, off: Int, len: Int, timeoutMs: Long): Int {
        if (len == 0) return 0
        var nanos = TimeUnit.MILLISECONDS.toNanos(timeoutMs.coerceAtLeast(0L))
        lock.withLock {
            while (bufferedBytes == 0 && !writeClosed && !aborted) {
                if (nanos <= 0L) return 0
                try {
                    nanos = notEmpty.awaitNanos(nanos)
                } catch (_: InterruptedException) {
                    Thread.currentThread().interrupt()
                    return -1
                }
            }
            if (aborted && bufferedBytes == 0) return -1
            if (bufferedBytes == 0 && writeClosed) return -1
            return copyBufferedLocked(buf, off, len)
        }
    }

    private fun copyBufferedLocked(b: ByteArray, off: Int, len: Int): Int {
        var totalCopied = 0
        while (totalCopied < len && bufferedBytes > 0) {
            val head = chunks.peekFirst() ?: break
            val availInHead = head.size - headOffset
            val toCopy = minOf(availInHead, len - totalCopied)
            System.arraycopy(head, headOffset, b, off + totalCopied, toCopy)
            headOffset += toCopy
            bufferedBytes -= toCopy
            totalCopied += toCopy
            if (headOffset >= head.size) {
                chunks.pollFirst()
                headOffset = 0
            }
        }
        return totalCopied
    }

    override fun abortStream() {
        abort()
    }

    override fun close() {
        // Normal InputStream.close() (e.g., SequenceInputStream advancing past client FIN EOF) must NOT
        // trigger abortHook and kill an active half-closed upstream socket.
        closeWrite()
    }
}

class TunTcpBridge(
    private val scope: CoroutineScope,
    private val connectionHandler: TcpConnectionHandler,
    private val dnsPipeline: DnsPipeline,
    private val writeToTun: (ByteArray) -> Unit,
    private val appResolver: (protocol: Int, srcIp: String, srcPort: Int, dstIp: String, dstPort: Int) -> Pair<String, String>,
    private val workerExecutor: Executor? = null,
    private val diagLogger: ((String) -> Unit)? = null
) : Closeable {
    private data class FlowKey(
        val version: Int,
        val srcIp: String,
        val srcPort: Int,
        val dstIp: String,
        val dstPort: Int
    )

    private enum class SessionState {
        ESTABLISHED,
        FIN_WAIT,
        TIME_WAIT,
        CLOSED
    }

    private class UnackedSegment(
        val seq: Long,
        val flags: Int,
        val payload: ByteArray,
        @Volatile var sentAtMs: Long,
        var retransmitCount: Int = 0
    ) {
        val seqLen: Long
            get() = payload.size.toLong() + if ((flags and TcpFlags.FIN) != 0) 1L else 0L
    }

    private class TcpSession(
        val key: FlowKey,
        val srcIpBytes: ByteArray,
        val dstIpBytes: ByteArray,
        val clientIsn: Long,
        val initServerSeq: Long,
        val peerWindowScale: Int,
        val synAckOptions: ByteArray,
        var serverSeq: Long,
        var clientAck: Long,
        var peerAck: Long,
        var peerWindowBytes: Long,
        val inbound: NonBlockingInboundStream = NonBlockingInboundStream(),
        val outOfOrder: LinkedHashMap<Long, ByteArray> = LinkedHashMap(),
        val unacked: ArrayDeque<UnackedSegment> = ArrayDeque(),
        var inFlightBytes: Long = 0L,
        var dupAckCount: Int = 0,
        var pendingFinSeq: Long? = null,
        var clientFinProcessed: Boolean = false,
        var serverFinSent: Boolean = false,
        @Volatile var state: SessionState = SessionState.ESTABLISHED,
        @Volatile var closeDeadlineMs: Long = Long.MAX_VALUE,
        val closed: AtomicBoolean = AtomicBoolean(false),
        val lock: ReentrantLock = ReentrantLock(),
        val txCond: java.util.concurrent.locks.Condition = lock.newCondition(),
        @Volatile var lastActiveMs: Long = System.currentTimeMillis()
    )

    private val sessions = ConcurrentHashMap<FlowKey, TcpSession>()
    private val lastRejectLogMs = AtomicLong(0L)
    private val suppressedRejectLogs = AtomicInteger(0)
    private val virtualDnsIps = setOf("10.111.222.2", "fd12:3456:789a::2")
    private val retransmitScheduler = Executors.newSingleThreadScheduledExecutor { r ->
        Thread(r, "adgod-tcp-rto").apply { isDaemon = true }
    }

    init {
        retransmitScheduler.scheduleWithFixedDelay(
            { runCatching { maintenanceTick() } },
            RTO_TICK_MS,
            RTO_TICK_MS,
            TimeUnit.MILLISECONDS
        )
    }

    fun handleTcpPacket(ip: ParsedIpPacket, tcp: ParsedTcpSegment) {
        val now = System.currentTimeMillis()
        val key = FlowKey(ip.version, ip.srcAddress, tcp.srcPort, ip.dstAddress, tcp.dstPort)
        val isSyn = (tcp.flags and TcpFlags.SYN) != 0 && (tcp.flags and TcpFlags.ACK) == 0
        val isAck = (tcp.flags and TcpFlags.ACK) != 0
        val isFin = (tcp.flags and TcpFlags.FIN) != 0
        val isRst = (tcp.flags and TcpFlags.RST) != 0

        if (isSyn) {
            // Fast-fail non-53 probes to virtual DNS IP (e.g., Android Private DNS DoT port 853 probe)
            if (key.dstIp in virtualDnsIps && key.dstPort != 53) {
                sendRst(ip, tcp)
                return
            }

            // Handle duplicate SYN retransmission idempotently without tearing down an active session
            val current = sessions[key]
            if (current != null && !current.closed.get() && current.state == SessionState.ESTABLISHED && current.clientIsn == tcp.seqNum) {
                current.lock.withLock {
                    val synAckPkt = IpPacketCodec.buildTcpPacket(
                        version = current.key.version,
                        srcIp = current.dstIpBytes,
                        dstIp = current.srcIpBytes,
                        srcPort = current.key.dstPort,
                        dstPort = current.key.srcPort,
                        seqNum = current.initServerSeq,
                        ackNum = (current.clientIsn + 1L) and 0xFFFFFFFFL,
                        flags = TcpFlags.SYN or TcpFlags.ACK,
                        windowSize = current.inbound.advertisedWindow(),
                        options = current.synAckOptions
                    )
                    writeToTun(synAckPkt)
                }
                return
            }

            val existing = sessions.remove(key)
            existing?.let(::closeSession)

            val initSeq = (System.nanoTime() and 0x7FFFFFFFL)
            // Negotiate RFC 7323 WScale(0) only when client advertised WScale so our receive window stays exact 1:1
            val offeredWScale = tcp.windowScale
            val peerWScale = offeredWScale?.coerceIn(0, 14) ?: 0
            val synAckOpts = if (offeredWScale != null) SYN_ACK_MSS_WSCALE0_OPTION else SYN_ACK_MSS_OPTION
            // Per RFC 7323 §2.2, window size inside SYN itself is never scaled
            val initialPeerWin = tcp.windowSize.toLong().coerceAtLeast(1L)

            val session = TcpSession(
                key = key,
                srcIpBytes = ip.srcIp.copyOf(),
                dstIpBytes = ip.dstIp.copyOf(),
                clientIsn = tcp.seqNum,
                initServerSeq = initSeq,
                peerWindowScale = peerWScale,
                synAckOptions = synAckOpts,
                serverSeq = initSeq,
                clientAck = (tcp.seqNum + 1L) and 0xFFFFFFFFL,
                peerAck = initSeq,
                peerWindowBytes = initialPeerWin,
                lastActiveMs = now
            )
            sessions[key] = session

            session.lock.withLock {
                sendPacketLocked(session, TcpFlags.SYN or TcpFlags.ACK, options = synAckOpts)
                session.serverSeq = (session.serverSeq + 1L) and 0xFFFFFFFFL
            }

            val exec = workerExecutor
            if (exec != null) {
                runCatching { exec.execute { runSessionWorker(session) } }
                    .onFailure { err ->
                        val prev = lastRejectLogMs.get()
                        if (now - prev >= REJECT_LOG_INTERVAL_MS && lastRejectLogMs.compareAndSet(prev, now)) {
                            val suppressed = suppressedRejectLogs.getAndSet(0)
                            val suffix = if (suppressed > 0) " (suppressed=$suppressed)" else ""
                            diagLogger?.invoke("tcp worker rejected (${sessions.size} sessions): ${err.javaClass.simpleName}$suffix")
                        } else {
                            suppressedRejectLogs.incrementAndGet()
                        }
                        sessions.remove(key, session)
                        closeSession(session)
                        sendRst(ip, tcp)
                    }
            } else {
                scope.launch(Dispatchers.IO) {
                    runSessionWorker(session)
                }
            }
            return
        }

        val session = sessions[key] ?: run {
            if (!isRst && (tcp.payload.isNotEmpty() || isFin || !isAck)) {
                sendRst(ip, tcp)
            }
            return
        }

        session.lastActiveMs = now
        if (isRst) {
            sessions.remove(key, session)
            closeSession(session)
            return
        }

        var shouldAck = false
        session.lock.withLock {
            if (session.closed.get()) return

            // 1. Process peer ACK, window updates, and duplicate-ACK fast retransmission
            if (isAck) {
                val newWin = tcp.windowSize.toLong() shl session.peerWindowScale
                val prevWin = session.peerWindowBytes
                val ackDiff = seqDiff(tcp.ackNum, session.peerAck)
                val withinSent = seqDiff(tcp.ackNum, session.serverSeq) <= 0
                if (ackDiff > 0 && withinSent) {
                    session.peerAck = tcp.ackNum
                    session.dupAckCount = 0
                    session.peerWindowBytes = newWin
                    drainAckedSegmentsLocked(session)
                    if (session.state == SessionState.FIN_WAIT &&
                        session.clientFinProcessed &&
                        seqDiff(session.peerAck, session.serverSeq) == 0
                    ) {
                        session.state = SessionState.TIME_WAIT
                        session.closeDeadlineMs = now + TIME_WAIT_MS
                    }
                    session.txCond.signalAll()
                } else if (ackDiff == 0) {
                    val isPureDupAck = tcp.payload.isEmpty() && !isFin && !isRst && newWin == prevWin
                    session.peerWindowBytes = newWin
                    if (newWin != prevWin) {
                        session.txCond.signalAll()
                    }
                    if (isPureDupAck && session.unacked.isNotEmpty()) {
                        session.dupAckCount++
                        if (session.dupAckCount == 3 || (session.dupAckCount > 3 && (session.dupAckCount - 3) % 3 == 0)) {
                            retransmitHeadLocked(session, now)
                        }
                    }
                } else {
                    session.peerWindowBytes = newWin
                    if (newWin != prevWin) {
                        session.txCond.signalAll()
                    }
                }
            }

            // 2. Process inbound payload (only while ESTABLISHED)
            if (tcp.payload.isNotEmpty() && session.state == SessionState.ESTABLISHED) {
                shouldAck = true
                ingestPayloadLocked(session, tcp.seqNum, tcp.payload)
                drainOutOfOrderLocked(session)
            }

            // 3. Process peer FIN cleanly across ESTABLISHED, FIN_WAIT, and TIME_WAIT (never send RST!)
            if (isFin) {
                shouldAck = true
                val finSeq = (tcp.seqNum + tcp.payload.size.toLong()) and 0xFFFFFFFFL
                if (!session.clientFinProcessed) {
                    val finDiff = seqDiff(finSeq, session.clientAck)
                    if (finDiff == 0) {
                        session.clientAck = (session.clientAck + 1L) and 0xFFFFFFFFL
                        session.clientFinProcessed = true
                        session.inbound.closeWrite()
                        if (session.state == SessionState.FIN_WAIT) {
                            session.state = SessionState.TIME_WAIT
                            session.closeDeadlineMs = now + TIME_WAIT_MS
                        }
                    } else if (finDiff > 0 && finDiff < MAX_REORDER_WINDOW) {
                        session.pendingFinSeq = finSeq
                    }
                }
            }

            // Re-check pending FIN after any in-order drain
            val pendingFin = session.pendingFinSeq
            if (pendingFin != null && !session.clientFinProcessed && seqDiff(pendingFin, session.clientAck) == 0) {
                session.clientAck = (session.clientAck + 1L) and 0xFFFFFFFFL
                session.clientFinProcessed = true
                session.pendingFinSeq = null
                session.inbound.closeWrite()
                if (session.state == SessionState.FIN_WAIT) {
                    session.state = SessionState.TIME_WAIT
                    session.closeDeadlineMs = now + TIME_WAIT_MS
                }
            }

            if (shouldAck) {
                sendPacketLocked(session, TcpFlags.ACK)
            }
        }
    }

    private fun drainAckedSegmentsLocked(session: TcpSession) {
        while (session.unacked.isNotEmpty()) {
            val head = session.unacked.peekFirst() ?: break
            val segEnd = (head.seq + head.seqLen) and 0xFFFFFFFFL
            if (seqDiff(segEnd, session.peerAck) <= 0) {
                session.unacked.pollFirst()
                session.inFlightBytes = (session.inFlightBytes - head.payload.size.toLong()).coerceAtLeast(0L)
            } else {
                break
            }
        }
    }

    private fun retransmitHeadLocked(session: TcpSession, now: Long) {
        val head = session.unacked.peekFirst() ?: return
        val pkt = IpPacketCodec.buildTcpPacket(
            version = session.key.version,
            srcIp = session.dstIpBytes,
            dstIp = session.srcIpBytes,
            srcPort = session.key.dstPort,
            dstPort = session.key.srcPort,
            seqNum = head.seq,
            ackNum = session.clientAck,
            flags = head.flags,
            windowSize = session.inbound.advertisedWindow(),
            data = head.payload
        )
        head.sentAtMs = now
        head.retransmitCount++
        writeToTun(pkt)
    }

    private fun ingestPayloadLocked(session: TcpSession, segSeq: Long, data: ByteArray) {
        val diff = seqDiff(segSeq, session.clientAck)
        when {
            diff == 0 -> {
                if (session.inbound.offer(data)) {
                    session.clientAck = (session.clientAck + data.size.toLong()) and 0xFFFFFFFFL
                }
            }
            diff < 0 -> {
                val overlap = -diff.toLong()
                if (data.size > overlap && overlap < data.size) {
                    val fresh = data.copyOfRange(overlap.toInt(), data.size)
                    if (session.inbound.offer(fresh)) {
                        session.clientAck = (session.clientAck + fresh.size.toLong()) and 0xFFFFFFFFL
                    }
                }
            }
            diff in 1..MAX_REORDER_WINDOW -> {
                val prev = session.outOfOrder[segSeq]
                if (prev == null || data.size > prev.size) {
                    if (session.outOfOrder.size < MAX_OUT_OF_ORDER_SEGMENTS || prev != null) {
                        session.outOfOrder[segSeq] = data.copyOf()
                    }
                }
            }
        }
    }

    private fun drainOutOfOrderLocked(session: TcpSession) {
        while (session.outOfOrder.isNotEmpty()) {
            var nextKey: Long? = null
            var bestDiff = Int.MAX_VALUE
            for (seq in session.outOfOrder.keys) {
                val d = seqDiff(seq, session.clientAck)
                if (d < bestDiff) {
                    bestDiff = d
                    nextKey = seq
                }
            }
            if (nextKey == null || bestDiff > 0) break

            val seg = session.outOfOrder.remove(nextKey) ?: break
            val overlap = (-bestDiff).toLong()
            if (seg.size > overlap) {
                val tail = if (overlap == 0L) seg else seg.copyOfRange(overlap.toInt(), seg.size)
                if (session.inbound.offer(tail)) {
                    session.clientAck = (session.clientAck + tail.size.toLong()) and 0xFFFFFFFFL
                } else {
                    session.outOfOrder[session.clientAck] = tail
                    break
                }
            }
        }
    }

    private fun runSessionWorker(session: TcpSession) {
        val k = session.key
        val tunOut = object : OutputStream() {
            override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)
            override fun write(b: ByteArray, off: Int, len: Int) {
                if (session.closed.get() || len <= 0) return
                var pos = off
                val end = off + len
                while (pos < end && !session.closed.get()) {
                    session.lock.withLock {
                        while (pos < end && !session.closed.get() && !session.serverFinSent && session.state == SessionState.ESTABLISHED) {
                            val effectiveWin = session.peerWindowBytes.coerceAtLeast(0L)
                            val maxWindow = minOf(effectiveWin, MAX_SEND_BUFFER_BYTES)
                            val avail = maxWindow - session.inFlightBytes
                            if (avail <= 0L) {
                                // Backpressure wait; woken by peer ACK/window update or closeSession
                                val waitMs = if (effectiveWin == 0L && session.unacked.isEmpty()) ZERO_WIN_PROBE_MS else 100L
                                val signaled = try {
                                    session.txCond.await(waitMs, TimeUnit.MILLISECONDS)
                                } catch (_: InterruptedException) {
                                    Thread.currentThread().interrupt()
                                    return
                                }
                                // Send 1-byte zero-window probe if peer stayed at window=0 with nothing in flight
                                if (!signaled && effectiveWin == 0L && session.unacked.isEmpty() && !session.closed.get()) {
                                    val probe = b.copyOfRange(pos, pos + 1)
                                    val seq = session.serverSeq
                                    val now = System.currentTimeMillis()
                                    sendPacketLocked(session, TcpFlags.PSH or TcpFlags.ACK, probe)
                                    session.unacked.addLast(UnackedSegment(seq, TcpFlags.PSH or TcpFlags.ACK, probe, now))
                                    session.inFlightBytes += 1L
                                    session.serverSeq = (seq + 1L) and 0xFFFFFFFFL
                                    session.lastActiveMs = now
                                    pos += 1
                                }
                                continue
                            }
                            val chunkLen = minOf(MAX_TCP_SEGMENT_PAYLOAD.toLong(), avail, (end - pos).toLong()).toInt()
                            val chunk = b.copyOfRange(pos, pos + chunkLen)
                            val seq = session.serverSeq
                            val now = System.currentTimeMillis()
                            sendPacketLocked(session, TcpFlags.PSH or TcpFlags.ACK, chunk)
                            session.unacked.addLast(UnackedSegment(seq, TcpFlags.PSH or TcpFlags.ACK, chunk, now))
                            session.inFlightBytes += chunkLen.toLong()
                            session.serverSeq = (seq + chunkLen.toLong()) and 0xFFFFFFFFL
                            session.lastActiveMs = now
                            pos += chunkLen
                        }
                        if (session.serverFinSent || session.state != SessionState.ESTABLISHED) return
                    }
                }
            }
        }

        try {
            val (appName, pkg) = runCatching {
                appResolver(IpProtocols.TCP, k.srcIp, k.srcPort, k.dstIp, k.dstPort)
            }.getOrDefault("System" to "")
            if (k.dstPort == 53) {
                handleDnsOverTcp(session, tunOut, appName, pkg)
            } else {
                connectionHandler.handleStream(
                    clientIn = session.inbound,
                    clientOut = tunOut,
                    dstHost = k.dstIp,
                    dstPort = k.dstPort,
                    appName = appName,
                    packageName = pkg
                )
            }
        } catch (_: Exception) {
            // Stream closed or reset
        } finally {
            val now = System.currentTimeMillis()
            session.lock.withLock {
                if (!session.closed.get() && !session.serverFinSent) {
                    val finSeq = session.serverSeq
                    sendPacketLocked(session, TcpFlags.FIN or TcpFlags.ACK)
                    session.unacked.addLast(UnackedSegment(finSeq, TcpFlags.FIN or TcpFlags.ACK, ByteArray(0), now))
                    session.serverSeq = (finSeq + 1L) and 0xFFFFFFFFL
                    session.serverFinSent = true
                    session.lastActiveMs = now
                }
                if (!session.closed.get()) {
                    // Retain session briefly in FIN_WAIT / TIME_WAIT so normal closing FIN/ACK never elicits RST+ACK
                    session.state = if (session.clientFinProcessed) SessionState.TIME_WAIT else SessionState.FIN_WAIT
                    session.closeDeadlineMs = now + if (session.clientFinProcessed) TIME_WAIT_MS else FIN_WAIT_MS
                    session.inbound.closeWrite()
                    session.txCond.signalAll()
                }
            }
        }
    }

    private fun handleDnsOverTcp(session: TcpSession, tunOut: OutputStream, appName: String, pkg: String) {
        val dis = DataInputStream(session.inbound)
        val dos = DataOutputStream(tunOut)
        while (!session.closed.get()) {
            val len = try {
                dis.readUnsignedShort()
            } catch (_: EOFException) {
                break
            }
            if (len <= 0 || len > 65535) break
            val query = ByteArray(len)
            dis.readFully(query)
            val reply = dnsPipeline.handleQuery(query, appName = appName, packageName = pkg)
            dos.writeShort(reply.size)
            dos.write(reply)
            dos.flush()
        }
    }

    private fun sendRst(ip: ParsedIpPacket, tcp: ParsedTcpSegment) {
        val isSynFlag = (tcp.flags and TcpFlags.SYN) != 0
        val isFin = (tcp.flags and TcpFlags.FIN) != 0
        // SYN and FIN each consume 1 sequence number (RFC 793 §3.4)
        val ackInc = tcp.payload.size.toLong() + (if (isSynFlag) 1L else 0L) + (if (isFin) 1L else 0L)
        val rst = IpPacketCodec.buildTcpPacket(
            version = ip.version,
            srcIp = ip.dstIp,
            dstIp = ip.srcIp,
            srcPort = tcp.dstPort,
            dstPort = tcp.srcPort,
            seqNum = tcp.ackNum,
            ackNum = (tcp.seqNum + ackInc) and 0xFFFFFFFFL,
            flags = TcpFlags.RST or TcpFlags.ACK,
            windowSize = 0
        )
        writeToTun(rst)
    }

    private fun sendPacketLocked(
        session: TcpSession,
        flags: Int,
        payload: ByteArray = ByteArray(0),
        options: ByteArray = ByteArray(0)
    ) {
        val pkt = IpPacketCodec.buildTcpPacket(
            version = session.key.version,
            srcIp = session.dstIpBytes,
            dstIp = session.srcIpBytes,
            srcPort = session.key.dstPort,
            dstPort = session.key.srcPort,
            seqNum = session.serverSeq,
            ackNum = session.clientAck,
            flags = flags,
            windowSize = session.inbound.advertisedWindow(),
            data = payload,
            options = options
        )
        writeToTun(pkt)
    }

    private fun closeSession(session: TcpSession) {
        if (session.closed.compareAndSet(false, true)) {
            session.lock.withLock {
                session.state = SessionState.CLOSED
                session.unacked.clear()
                session.inFlightBytes = 0L
                session.txCond.signalAll()
            }
            session.inbound.abort()
        }
    }

    private fun maintenanceTick() {
        val now = System.currentTimeMillis()
        val idleCutoff = now - IDLE_TIMEOUT_MS
        var toClose: ArrayList<Pair<FlowKey, TcpSession>>? = null

        for ((key, session) in sessions) {
            if (session.closed.get()) {
                (toClose ?: ArrayList<Pair<FlowKey, TcpSession>>().also { toClose = it }).add(key to session)
                continue
            }
            val st = session.state
            if (st == SessionState.FIN_WAIT || st == SessionState.TIME_WAIT) {
                if (now >= session.closeDeadlineMs) {
                    (toClose ?: ArrayList<Pair<FlowKey, TcpSession>>().also { toClose = it }).add(key to session)
                    continue
                }
            } else if (session.lastActiveMs < idleCutoff) {
                (toClose ?: ArrayList<Pair<FlowKey, TcpSession>>().also { toClose = it }).add(key to session)
                continue
            }

            session.lock.withLock {
                if (session.closed.get()) return@withLock
                val head = session.unacked.peekFirst() ?: return@withLock
                val rtoMs = (INITIAL_RTO_MS shl head.retransmitCount.coerceAtMost(4)).coerceAtMost(MAX_RTO_MS)
                if (now - head.sentAtMs >= rtoMs) {
                    if (head.retransmitCount >= MAX_RETRANSMITS) {
                        (toClose ?: ArrayList<Pair<FlowKey, TcpSession>>().also { toClose = it }).add(key to session)
                    } else {
                        retransmitHeadLocked(session, now)
                    }
                }
            }
        }

        toClose?.forEach { (key, session) ->
            sessions.remove(key, session)
            closeSession(session)
        }
    }

    override fun close() {
        retransmitScheduler.shutdownNow()
        sessions.values.forEach(::closeSession)
        sessions.clear()
    }

    companion object {
        // TCP MSS = 1360 bytes (safe inside 1500 MTU for both IPv4 & IPv6 without fragmentation)
        private val SYN_ACK_MSS_OPTION = byteArrayOf(0x02, 0x04, 0x05, 0x50)
        // MSS=1360 + NOP + WScale(0) so client WScale is honored while our receive window stays exact 1:1
        private val SYN_ACK_MSS_WSCALE0_OPTION = byteArrayOf(0x02, 0x04, 0x05, 0x50, 0x01, 0x03, 0x03, 0x00)
        private const val MAX_TCP_SEGMENT_PAYLOAD = 1360
        private const val MAX_SEND_BUFFER_BYTES = 256 * 1024L
        private const val MAX_REORDER_WINDOW = 2 * 1024 * 1024
        private const val MAX_OUT_OF_ORDER_SEGMENTS = 128
        private const val IDLE_TIMEOUT_MS = 300_000L // 5 min for QQ MSF / IM heartbeats
        private const val FIN_WAIT_MS = 8_000L
        private const val TIME_WAIT_MS = 8_000L
        private const val RTO_TICK_MS = 200L
        private const val INITIAL_RTO_MS = 300L
        private const val MAX_RTO_MS = 5_000L
        private const val ZERO_WIN_PROBE_MS = 300L
        private const val MAX_RETRANSMITS = 12
        private const val REJECT_LOG_INTERVAL_MS = 1_000L

        /** RFC 1982 signed 32-bit modular sequence difference (a - b). */
        internal fun seqDiff(a: Long, b: Long): Int = a.toInt() - b.toInt()
    }
}
