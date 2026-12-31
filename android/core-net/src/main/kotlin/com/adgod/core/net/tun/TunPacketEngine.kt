package com.adgod.core.net.tun

import com.adgod.core.model.AppSettings
import com.adgod.core.net.dns.DnsPipeline
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.proxy.TcpConnectionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import java.io.Closeable
import java.io.InputStream
import java.io.InterruptedIOException
import java.io.OutputStream
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.ThreadFactory
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

fun interface ConnectionUidResolver {
    fun resolveApp(protocol: Int, srcIp: String, srcPort: Int, dstIp: String, dstPort: Int): Pair<String, String>
}

class TunPacketEngine(
    private val settingsProvider: () -> AppSettings,
    private val dnsPipeline: DnsPipeline,
    private val connectionHandler: TcpConnectionHandler,
    private val protector: SocketProtector,
    private val uidResolver: ConnectionUidResolver = ConnectionUidResolver { _, _, _, _, _ -> "Unknown App" to "" },
    private val networkStateProvider: () -> Triple<Boolean, Boolean, Boolean> = { Triple(true, false, true) },
    private val diagLogger: ((String) -> Unit)? = null
) : Closeable {
    private var scope: CoroutineScope? = null
    private var readerExecutor: ExecutorService? = null
    private var dnsExecutor: ExecutorService? = null
    private var tcpExecutor: ExecutorService? = null
    private var udpRelay: UdpRelayTable? = null
    private var tcpBridge: TunTcpBridge? = null

    @Volatile
    private var closing = false

    @Synchronized
    fun start(tunInput: InputStream, tunOutput: OutputStream) {
        if (scope != null) return
        closing = false

        // Dedicated isolated pools prevent long-lived TCP/UDP traffic from starving DNS or TUN reads.
        val readerExec = Executors.newSingleThreadExecutor(daemonFactory("adgod-tun-reader"))
        val dnsExec = ThreadPoolExecutor(
            8,
            32,
            60L,
            TimeUnit.SECONDS,
            LinkedBlockingQueue(64),
            daemonFactory("adgod-dns"),
            ThreadPoolExecutor.DiscardOldestPolicy()
        )
        val tcpExec = ThreadPoolExecutor(
            8,
            512,
            60L,
            TimeUnit.SECONDS,
            SynchronousQueue(),
            daemonFactory("adgod-tcp")
        )
        readerExecutor = readerExec
        dnsExecutor = dnsExec
        tcpExecutor = tcpExec

        val s = CoroutineScope(SupervisorJob() + tcpExec.asCoroutineDispatcher())
        scope = s
        val writeLock = Any()
        val writer: (ByteArray) -> Unit = { packet ->
            if (!closing) {
                synchronized(writeLock) {
                    if (!closing) {
                        runCatching {
                            tunOutput.write(packet)
                            tunOutput.flush()
                        }
                    }
                }
            }
        }
        val resolver: (Int, String, Int, String, Int) -> Pair<String, String> = { p, si, sp, di, dp ->
            runCatching { uidResolver.resolveApp(p, si, sp, di, dp) }.getOrDefault("System" to "")
        }
        val udp = UdpRelayTable(
            scope = s,
            settingsProvider = settingsProvider,
            dnsPipeline = dnsPipeline,
            protector = protector,
            writeToTun = writer,
            appResolver = resolver,
            dnsExecutor = dnsExec,
            networkStateProvider = networkStateProvider
        )
        val tcp = TunTcpBridge(
            scope = s,
            connectionHandler = connectionHandler,
            dnsPipeline = dnsPipeline,
            writeToTun = writer,
            appResolver = resolver,
            workerExecutor = tcpExec,
            diagLogger = diagLogger
        )
        udpRelay = udp
        tcpBridge = tcp

        readerExec.execute {
            val buf = ByteArray(32_768)
            var spinCount = 0L
            var lastSpinLogMs = 0L
            fun backoffSpin(reason: String) {
                spinCount++
                val now = System.currentTimeMillis()
                if (now - lastSpinLogMs >= 5_000L) {
                    lastSpinLogMs = now
                    diagLogger?.invoke("tun reader backoff ($reason), count=$spinCount")
                }
                try {
                    Thread.sleep(2L)
                } catch (_: InterruptedException) {
                    Thread.currentThread().interrupt()
                }
            }
            while (!closing && !Thread.currentThread().isInterrupted) {
                val n = try {
                    tunInput.read(buf)
                } catch (_: InterruptedIOException) {
                    if (closing) break
                    backoffSpin("InterruptedIOException")
                    continue
                } catch (err: Exception) {
                    if (closing) break
                    val msg = err.message.orEmpty()
                    if (msg.contains("EBADF", ignoreCase = true) ||
                        msg.contains("closed", ignoreCase = true) ||
                        msg.contains("File descriptor", ignoreCase = true)
                    ) {
                        diagLogger?.invoke("tun reader exit: ${err.javaClass.simpleName}: $msg")
                        break
                    }
                    if (msg.contains("EAGAIN", ignoreCase = true) || msg.contains("EINTR", ignoreCase = true)) {
                        backoffSpin(msg.take(40))
                        continue
                    }
                    diagLogger?.invoke("tun reader error exit: ${err.javaClass.simpleName}: $msg")
                    break
                }
                if (n < 0) {
                    diagLogger?.invoke("tun reader EOF")
                    break
                }
                if (n == 0) {
                    backoffSpin("read=0")
                    continue
                }
                runCatching {
                    val ip = IpPacketCodec.parseIp(buf, n) ?: return@runCatching
                    when (ip.protocol) {
                        IpProtocols.UDP -> IpPacketCodec.parseUdp(ip.payload)?.let { udp.handleUdpPacket(ip, it) }
                        IpProtocols.TCP -> IpPacketCodec.parseTcp(ip.payload)?.let { tcp.handleTcpPacket(ip, it) }
                    }
                }
            }
        }
    }

    @Synchronized
    override fun close() {
        closing = true
        runCatching { udpRelay?.close() }
        runCatching { tcpBridge?.close() }
        udpRelay = null
        tcpBridge = null
        scope?.cancel()
        scope = null
        runCatching { readerExecutor?.shutdownNow() }
        runCatching { dnsExecutor?.shutdownNow() }
        runCatching { tcpExecutor?.shutdownNow() }
        readerExecutor = null
        dnsExecutor = null
        tcpExecutor = null
    }

    private fun daemonFactory(prefix: String): ThreadFactory {
        val seq = AtomicInteger(1)
        return ThreadFactory { r ->
            Thread(r, "$prefix-${seq.getAndIncrement()}").apply { isDaemon = true }
        }
    }
}
