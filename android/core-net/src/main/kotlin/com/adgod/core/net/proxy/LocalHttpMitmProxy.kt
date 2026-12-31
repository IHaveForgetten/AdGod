package com.adgod.core.net.proxy

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.AdBlockEngine
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.BuiltinExclusions
import com.adgod.core.engine.DomainUtils
import com.adgod.core.engine.RedirectStubs
import com.adgod.core.engine.StealthEngine
import com.adgod.core.model.AppSettings
import com.adgod.core.model.CompanyDb
import com.adgod.core.model.FilterLogEvent
import com.adgod.core.model.LogStatus
import com.adgod.core.model.StatKind
import com.adgod.core.net.cert.LeafCertCache
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.tun.AbortableInputStream
import com.adgod.core.net.tun.TimedPeekInputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.BufferedInputStream
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream
import java.io.SequenceInputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.net.SocketTimeoutException
import java.net.URLDecoder
import java.nio.charset.StandardCharsets
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import java.util.zip.GZIPInputStream
import javax.net.ssl.SSLHandshakeException
import javax.net.ssl.SSLProtocolException
import javax.net.ssl.SSLSocket

private data class LoopbackTlsPair(
    val serverSocket: Socket,
    val bridgeClient: Socket,
    val doneLatch: java.util.concurrent.CountDownLatch
) : Closeable {
    override fun close() {
        runCatching { serverSocket.close() }
        runCatching { doneLatch.await(2, java.util.concurrent.TimeUnit.SECONDS) }
        runCatching { bridgeClient.close() }
    }
}

private fun openLoopbackTlsPair(combinedIn: InputStream, clientOut: OutputStream): LoopbackTlsPair {
    val tmpServer = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
    val port = tmpServer.localPort
    val rawBridgeRef = java.util.concurrent.atomic.AtomicReference<Socket?>(null)
    val connectLatch = java.util.concurrent.CountDownLatch(1)
    val doneLatch = java.util.concurrent.CountDownLatch(1)

    val connector = Thread {
        try {
            val rawBridge = Socket(InetAddress.getLoopbackAddress(), port)
            rawBridge.tcpNoDelay = true
            rawBridgeRef.set(rawBridge)
            connectLatch.countDown()

            val pumpOut = Thread {
                runCatching {
                    val buf = ByteArray(8192)
                    val dst = rawBridge.outputStream
                    while (true) {
                        val n = combinedIn.read(buf)
                        if (n <= 0) break
                        dst.write(buf, 0, n)
                        dst.flush()
                    }
                    runCatching { rawBridge.shutdownOutput() }
                }
            }.apply { isDaemon = true; start() }

            runCatching {
                val buf = ByteArray(8192)
                val src = rawBridge.inputStream
                while (true) {
                    val n = src.read(buf)
                    if (n <= 0) break
                    clientOut.write(buf, 0, n)
                    clientOut.flush()
                }
            }
            doneLatch.countDown()
            runCatching { pumpOut.join(2000) }
        } finally {
            connectLatch.countDown()
            doneLatch.countDown()
        }
    }
    connector.isDaemon = true
    connector.start()

    val backingSocket = try {
        tmpServer.soTimeout = 5000
        tmpServer.accept().apply { tcpNoDelay = true }
    } finally {
        runCatching { tmpServer.close() }
    }
    connectLatch.await(5, java.util.concurrent.TimeUnit.SECONDS)
    val rawBridge = rawBridgeRef.get() ?: run {
        runCatching { backingSocket.close() }
        error("Failed to open loopback TLS bridge")
    }
    return LoopbackTlsPair(serverSocket = backingSocket, bridgeClient = rawBridge, doneLatch = doneLatch)
}

private class SocketTimedPeekInputStream(
    private val socket: Socket,
    private val delegate: InputStream
) : InputStream(), TimedPeekInputStream {
    override fun read(): Int = delegate.read()
    override fun read(b: ByteArray, off: Int, len: Int): Int = delegate.read(b, off, len)
    override fun available(): Int = delegate.available()
    override fun close() = delegate.close()

    override fun readWithTimeout(buf: ByteArray, off: Int, len: Int, timeoutMs: Long): Int {
        val prevTimeout = runCatching { socket.soTimeout }.getOrDefault(0)
        return try {
            runCatching { socket.soTimeout = timeoutMs.toInt().coerceAtLeast(1) }
            delegate.read(buf, off, len)
        } catch (_: SocketTimeoutException) {
            0
        } finally {
            runCatching { socket.soTimeout = prevTimeout }
        }
    }
}

private data class PeekResult(
    val bytes: ByteArray,
    val timedOut: Boolean
)

class TcpConnectionHandler(
    private val settingsProvider: () -> AppSettings,
    private val adBlockEngine: AdBlockEngine,
    private val browsingSecurityEngine: BrowsingSecurityEngine,
    private val leafCertCache: LeafCertCache,
    private val pinnedBypassStore: PinnedBypassStore,
    private val outboundDialer: OutboundDialer,
    private val statsStore: StatsSqlStore,
    private val logBus: FilteringLogBus,
    private val caInstalledProvider: () -> Boolean = { true },
    private val networkStateProvider: () -> Triple<Boolean, Boolean, Boolean> = { Triple(true, false, true) },
    private val statsRecorder: ((StatKind, String, String, String, String, String, Long) -> Unit)? = null,
    private val halfCloseGraceMs: Long = HALF_CLOSE_GRACE_MS
) {
    private fun recordStat(
        kind: StatKind,
        company: String,
        category: String,
        appName: String,
        appPackage: String,
        domain: String,
        bytesSaved: Long
    ) {
        val recorder = statsRecorder
        if (recorder != null) {
            recorder(kind, company, category, appName, appPackage, domain, bytesSaved)
        } else {
            runCatching { statsStore.record(kind, company, category, appName, appPackage, domain, bytesSaved) }
        }
    }

    /**
     * Handles an arbitrary TCP connection (from either TUN bridge or standalone local proxy).
     */
    fun handleStream(
        clientIn: InputStream,
        clientOut: OutputStream,
        dstHost: String,
        dstPort: Int,
        appName: String = "Unknown App",
        packageName: String = ""
    ) {
        val settings = settingsProvider()
        val (isWifi, isCellular, isScreenOn) = networkStateProvider()
        val decision = AppFirewallEvaluator.evaluate(packageName, isWifi, isCellular, isScreenOn, settings)
        if (decision.action == FirewallAction.BLOCK_NETWORK) {
            logBus.push(
                FilterLogEvent(
                    protocol = "FIREWALL",
                    method = "BLOCK",
                    url = "$dstHost:$dstPort",
                    domain = DomainUtils.normalizeHost(dstHost),
                    requestType = "firewall",
                    status = LogStatus.BLOCKED,
                    appName = appName,
                    packageName = packageName,
                    rule = "app-firewall",
                    filterList = "App Management"
                )
            )
            return
        }

        val abortable = clientIn as? AbortableInputStream
        val peekResult = peekInitialBytes(clientIn)
        if (peekResult.timedOut) {
            // Server-speaks-first protocol (no client bytes within 250ms): pass straight through without deadlocking.
            tunnelRaw(clientIn, clientOut, dstHost, dstHost, dstPort, settings, abortable)
            return
        }
        val peeked = peekResult.bytes
        if (peeked.isEmpty()) return
        val peekedLen = peeked.size
        val combinedIn = SequenceInputStream(ByteArrayInputStream(peeked), clientIn)

        val looksTls = isTlsRecordHeader(peeked, peekedLen)
        if (looksTls) {
            val sni = TlsSniParser.peekSni(peeked, peekedLen) ?: DomainUtils.normalizeHost(dstHost)
            handleTlsConnection(
                combinedIn = combinedIn,
                clientOut = clientOut,
                targetHost = sni.ifEmpty { dstHost },
                connectIp = dstHost,
                targetPort = dstPort,
                appName = appName,
                packageName = packageName,
                filterTraffic = decision.filterTraffic,
                filterHttps = decision.filterHttps,
                settings = settings,
                abortable = abortable
            )
        } else {
            val firstText = String(peeked, 0, minOf(peekedLen, 32), Charsets.US_ASCII)
            if (isHttpStart(firstText)) {
                handleHttpLoop(
                    clientIn = combinedIn,
                    clientOut = clientOut,
                    scheme = "http",
                    defaultHost = dstHost,
                    connectIp = dstHost,
                    defaultPort = dstPort,
                    appName = appName,
                    packageName = packageName,
                    filterTraffic = decision.filterTraffic,
                    settings = settings,
                    isProxyMode = false,
                    abortable = abortable
                )
            } else {
                // Non-HTTP raw TCP tunnel directly to real dstHost IP
                tunnelRaw(combinedIn, clientOut, dstHost, dstHost, dstPort, settings, abortable)
            }
        }
    }

    /**
     * Reads the initial segment(s) cleanly with a short timeout (250ms) so server-speaks-first
     * protocols never deadlock waiting for a client preamble. Only gathers continuation segments
     * when the header is a valid TLS record (0x16 0x03 0x00..0x04), up to 16 KB for PQ ClientHello.
     */
    internal fun peekInitialBytesForTest(clientIn: InputStream): Pair<ByteArray, Boolean> {
        val r = peekInitialBytes(clientIn)
        return r.bytes to r.timedOut
    }

    private fun peekInitialBytes(clientIn: InputStream): PeekResult {
        val firstBuf = ByteArray(4096)
        val firstLen = readWithPeekTimeout(clientIn, firstBuf, PEEK_INITIAL_TIMEOUT_MS)
        if (firstLen == 0) return PeekResult(ByteArray(0), timedOut = true)
        if (firstLen < 0) return PeekResult(ByteArray(0), timedOut = false)
        if ((firstBuf[0].toInt() and 0xFF) != 0x16) {
            return PeekResult(firstBuf.copyOf(firstLen), timedOut = false)
        }
        val out = ByteArrayOutputStream(maxOf(firstLen, 2048))
        out.write(firstBuf, 0, firstLen)
        val tmp = ByteArray(4096)

        // Ensure at least 5 bytes for TLS record header
        while (out.size() < 5) {
            val n = readWithPeekTimeout(clientIn, tmp, PEEK_TLS_CONTINUATION_TIMEOUT_MS)
            if (n <= 0) break
            out.write(tmp, 0, n)
        }
        val header = out.toByteArray()
        if (header.size >= 5 && isTlsRecordHeader(header, header.size)) {
            val recordLen = ((header[3].toInt() and 0xFF) shl 8) or (header[4].toInt() and 0xFF)
            val targetLen = (5 + recordLen).coerceAtMost(16_384)
            while (out.size() < targetLen) {
                val n = readWithPeekTimeout(clientIn, tmp, PEEK_TLS_CONTINUATION_TIMEOUT_MS)
                if (n <= 0) break
                out.write(tmp, 0, n)
            }
        }
        return PeekResult(out.toByteArray(), timedOut = false)
    }

    private fun isTlsRecordHeader(buf: ByteArray, len: Int): Boolean {
        if (len < 3) return false
        val b0 = buf[0].toInt() and 0xFF
        val b1 = buf[1].toInt() and 0xFF
        val b2 = buf[2].toInt() and 0xFF
        return b0 == 0x16 && b1 == 0x03 && b2 in 0..4
    }

    /**
     * Handles HTTP proxy connections (supports absolute URI GET/POST and CONNECT tunneling).
     */
    fun handleHttpProxyClient(
        clientSocket: Socket,
        appName: String = "Proxy Client",
        packageName: String = ""
    ) {
        clientSocket.use { sock ->
            val settings = settingsProvider()
            val inp = BufferedInputStream(sock.inputStream)
            val out = sock.outputStream
            val firstLine = readLine(inp) ?: return
            val parts = firstLine.split(' ')
            if (parts.size < 3) return
            val method = parts[0].uppercase()
            val target = parts[1]

            if (method == "CONNECT") {
                val headers = readHeaders(inp)
                val (host, port) = parseAuthority(target, 443)
                out.write("HTTP/1.1 200 Connection Established\r\n\r\n".toByteArray(Charsets.US_ASCII))
                out.flush()
                handleStream(SocketTimedPeekInputStream(sock, inp), out, host, port, appName, packageName)
                @Suppress("UNUSED_VARIABLE")
                val ignored = headers
            } else {
                val pushed = ByteArrayInputStream("$firstLine\r\n".toByteArray(Charsets.US_ASCII))
                val combined = SequenceInputStream(pushed, inp)
                val (host, port) = parseUrlHostPort(target, 80)
                handleHttpLoop(
                    clientIn = combined,
                    clientOut = out,
                    scheme = "http",
                    defaultHost = host,
                    connectIp = null,
                    defaultPort = port,
                    appName = appName,
                    packageName = packageName,
                    filterTraffic = settings.protectionEnabled,
                    settings = settings,
                    isProxyMode = true
                )
            }
        }
    }

    private fun handleTlsConnection(
        combinedIn: InputStream,
        clientOut: OutputStream,
        targetHost: String,
        connectIp: String,
        targetPort: Int,
        appName: String,
        packageName: String,
        filterTraffic: Boolean,
        filterHttps: Boolean,
        settings: AppSettings,
        abortable: AbortableInputStream? = null
    ) {
        val cleanHost = DomainUtils.normalizeHost(targetHost)
        val company = CompanyDb.lookupCompany(cleanHost)

        // Domain-level threat / ad block works even WITHOUT HTTPS MITM decryption!
        if (filterTraffic && settings.browsingSecurity.enabled) {
            browsingSecurityEngine.checkUrl(null, cleanHost)?.let { threat ->
                recordStat(StatKind.THREAT_BLOCKED, company.name, company.category, appName, packageName, cleanHost, 512L)
                logBus.push(
                    FilterLogEvent(
                        protocol = "HTTPS",
                        method = "TLS",
                        url = "https://$cleanHost/",
                        domain = cleanHost,
                        requestType = "threat",
                        status = LogStatus.THREAT,
                        appName = appName,
                        packageName = packageName,
                        company = company.name,
                        category = company.category,
                        rule = threat.indicator,
                        filterList = threat.source,
                        bytesSaved = 512L
                    )
                )
                return
            }
        }

        val excluded = BuiltinExclusions.isHostHttpsExcluded(
            host = cleanHost,
            userExclusions = settings.https.exclusions,
            useBuiltin = settings.https.useBuiltinExclusions
        )
        val pinnedBypass = settings.https.bypassPinnedCerts && pinnedBypassStore.isBypassed(cleanHost, packageName)
        val canDecrypt = filterTraffic && filterHttps && caInstalledProvider() && !excluded && !pinnedBypass

        if (!canDecrypt) {
            // Check SNI pure-domain block before passthrough; never apply SNI blocking to raw IP literals.
            if (filterTraffic && settings.adBlocker.enabled && !DomainUtils.isIpAddress(cleanHost)) {
                val m = adBlockEngine.checkDomain(cleanHost)
                if (m.shouldBlock) {
                    val kind = if (m.isTracker) StatKind.TRACKER_BLOCKED else StatKind.AD_BLOCKED
                    recordStat(kind, company.name, company.category, appName, packageName, cleanHost, 1024L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = "HTTPS",
                            method = "SNI",
                            url = "https://$cleanHost/",
                            domain = cleanHost,
                            requestType = "sni",
                            status = LogStatus.BLOCKED,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = m.rule,
                            filterList = m.filterList,
                            bytesSaved = 1024L
                        )
                    )
                    return
                }
            }

            recordStat(StatKind.ALLOWED, company.name, company.category, appName, packageName, cleanHost, 0L)
            logBus.push(
                FilterLogEvent(
                    protocol = "HTTPS",
                    method = "TLS",
                    url = "https://$cleanHost/",
                    domain = cleanHost,
                    requestType = "tunnel",
                    status = if (excluded || pinnedBypass) LogStatus.BYPASSED else LogStatus.ALLOWED,
                    appName = appName,
                    packageName = packageName,
                    company = company.name,
                    category = company.category
                )
            )
            tunnelRaw(combinedIn, clientOut, cleanHost, connectIp, targetPort, settings, abortable)
            return
        }

        // Perform HTTPS MITM decryption over a real connected loopback socket pair
        val sslCtx = leafCertCache.sslContextFor(cleanHost)
        val pair = openLoopbackTlsPair(combinedIn, clientOut)
        val backingSocket = pair.serverSocket
        val sslSocket = (sslCtx.socketFactory.createSocket(backingSocket, cleanHost, targetPort, true) as SSLSocket)
        sslSocket.useClientMode = false

        val firstRequestReceived = AtomicBoolean(false)
        val nonHttpLearned = AtomicBoolean(false)

        try {
            sslSocket.startHandshake()
            sslSocket.use { decrypted ->
                handleHttpLoop(
                    clientIn = BufferedInputStream(decrypted.inputStream),
                    clientOut = decrypted.outputStream,
                    scheme = "https",
                    defaultHost = cleanHost,
                    connectIp = connectIp,
                    defaultPort = targetPort,
                    appName = appName,
                    packageName = packageName,
                    filterTraffic = true,
                    settings = settings,
                    isProxyMode = false,
                    firstRequestReceived = firstRequestReceived,
                    clientSocketForKeepAlive = decrypted,
                    onNonHttpStream = {
                        nonHttpLearned.set(true)
                        recordLearnedBypass(cleanHost, packageName, company, appName, "non-http-tls-bypass")
                    },
                    abortable = abortable
                )
                if (firstRequestReceived.get() && !nonHttpLearned.get()) {
                    pinnedBypassStore.recordHandshakeSuccess(cleanHost, packageName)
                } else if (!nonHttpLearned.get()) {
                    // Client closed immediately after TLS handshake without sending an HTTP/1.1 request (e.g., pinning).
                    recordLearnedBypass(cleanHost, packageName, company, appName, "pinned-bypass-learned")
                }
            }
        } catch (ex: SSLHandshakeException) {
            recordLearnedBypass(cleanHost, packageName, company, appName, "pinned-bypass-learned", ex)
        } catch (ex: SSLProtocolException) {
            recordLearnedBypass(cleanHost, packageName, company, appName, "pinned-bypass-learned", ex)
        } catch (ex: EOFException) {
            if (!firstRequestReceived.get()) {
                recordLearnedBypass(cleanHost, packageName, company, appName, "pinned-bypass-learned", ex)
            }
        } catch (ex: SocketException) {
            if (!firstRequestReceived.get()) {
                recordLearnedBypass(cleanHost, packageName, company, appName, "pinned-bypass-learned", ex)
            }
        } catch (ex: Exception) {
            System.err.println("AdGod proxy TLS error ($cleanHost): ${ex.javaClass.simpleName}: ${ex.message}")
        } finally {
            runCatching { sslSocket.close() }
            pair.close()
        }
    }

    private fun recordLearnedBypass(
        cleanHost: String,
        packageName: String,
        company: com.adgod.core.model.CompanyInfo,
        appName: String,
        rule: String,
        ex: Exception? = null
    ) {
        pinnedBypassStore.recordHandshakeFailure(cleanHost, packageName)
        logBus.push(
            FilterLogEvent(
                protocol = "HTTPS",
                method = "TLS_ERR",
                url = "https://$cleanHost/",
                domain = cleanHost,
                requestType = "tls",
                status = LogStatus.BYPASSED,
                appName = appName,
                packageName = packageName,
                company = company.name,
                category = company.category,
                rule = rule
            )
        )
        if (ex != null) {
            System.err.println("AdGod proxy TLS bypass ($cleanHost, $rule): ${ex.javaClass.simpleName}: ${ex.message}")
        }
    }

    private fun handleHttpLoop(
        clientIn: InputStream,
        clientOut: OutputStream,
        scheme: String,
        defaultHost: String,
        connectIp: String?,
        defaultPort: Int,
        appName: String,
        packageName: String,
        filterTraffic: Boolean,
        settings: AppSettings,
        isProxyMode: Boolean,
        firstRequestReceived: AtomicBoolean = AtomicBoolean(false),
        clientSocketForKeepAlive: Socket? = null,
        onNonHttpStream: (() -> Unit)? = null,
        abortable: AbortableInputStream? = null
    ) {
        val buffered = if (clientIn is BufferedInputStream) clientIn else BufferedInputStream(clientIn)
        while (true) {
            val startNs = System.nanoTime()
            val reqLine = readLine(buffered) ?: break
            if (reqLine.isBlank()) continue
            if (!firstRequestReceived.get() && scheme == "https" && !isHttpStart(reqLine)) {
                // Non-HTTP/1.1 decrypted payload (e.g., HTTP/2 preface "PRI * HTTP/2.0" or MSF-over-TLS binary)
                onNonHttpStream?.invoke()
                break
            }
            val parts = reqLine.split(' ')
            if (parts.size < 3) {
                if (!firstRequestReceived.get() && scheme == "https") {
                    onNonHttpStream?.invoke()
                }
                break
            }
            firstRequestReceived.set(true)
            val method = parts[0].uppercase()
            val rawTarget = parts[1]
            val reqHeaders = readHeaders(buffered)

            val hostHeader = reqHeaders.firstOrNull { it.first.equals("Host", ignoreCase = true) }?.second
            val (reqHost, reqPort, pathPart) = resolveRequestTarget(rawTarget, hostHeader, defaultHost, defaultPort)
            val cleanHost = DomainUtils.normalizeHost(reqHost)
            val fullUrl = "$scheme://$cleanHost${if (isDefaultPort(scheme, reqPort)) "" else ":$reqPort"}$pathPart"
            val company = CompanyDb.lookupCompany(cleanHost)

            // Handle 15-minute temp bypass link from warning page
            if (pathPart.startsWith("/__adgod/bypass?")) {
                val targetDomain = parseQueryParam(pathPart, "domain").orEmpty()
                if (targetDomain.isNotEmpty()) {
                    browsingSecurityEngine.addTempBypass(targetDomain)
                    writeSimpleHttpResponse(
                        clientOut,
                        302,
                        "Found",
                        "text/plain",
                        ByteArray(0),
                        listOf("Location" to "http://$targetDomain/")
                    )
                    break
                }
            }

            // Read request body if Content-Length present; stream large or chunked bodies untouched
            val contentLength = reqHeaders.firstOrNull { it.first.equals("Content-Length", ignoreCase = true) }
                ?.second?.trim()?.toLongOrNull() ?: 0L
            val isReqChunked = reqHeaders.any {
                it.first.equals("Transfer-Encoding", ignoreCase = true) && it.second.contains("chunked", ignoreCase = true)
            }
            val streamReqBody = isReqChunked || contentLength > 2L * 1024L * 1024L

            val reqBody = if (!streamReqBody && contentLength > 0L) {
                readExactBytes(buffered, contentLength.toInt())
            } else {
                ByteArray(0)
            }

            // WebSocket / large-upload passthrough (long-lived: disable read timeout)
            val isWebSocket = reqHeaders.any {
                it.first.equals("Upgrade", ignoreCase = true) && it.second.contains("websocket", ignoreCase = true)
            }
            if (isWebSocket || streamReqBody) {
                runCatching {
                    outboundDialer.dial(cleanHost, reqPort, settings.outboundProxy, directHostOverride = connectIp).use { raw ->
                        configureRawTunnelSocket(raw)
                        runCatching { clientSocketForKeepAlive?.soTimeout = 0 }
                        val upstream = if (scheme == "https") {
                            wrapTlsClient(raw, cleanHost, reqPort).also { configureRawTunnelSocket(it) }
                        } else raw
                        upstream.use { up ->
                            abortable?.registerAbortHook { runCatching { up.close() } }
                            val halfCloseTimer = AtomicReference<ScheduledFuture<*>?>(null)
                            try {
                                writeHttpRequest(up.outputStream, method, pathPart, reqHeaders, reqBody)
                                recordStat(StatKind.ALLOWED, company.name, company.category, appName, packageName, cleanHost, 0L)
                                pipeBidirectional(
                                    buffered,
                                    clientOut,
                                    up.inputStream,
                                    up.outputStream,
                                    onAtoBEof = {
                                        runCatching { up.shutdownOutput() }
                                        scheduleHalfCloseTeardown(up, halfCloseTimer, halfCloseGraceMs)
                                    },
                                    closeA = { runCatching { buffered.close() } }
                                )
                            } finally {
                                halfCloseTimer.getAndSet(null)?.cancel(false)
                                abortable?.clearAbortHook()
                            }
                        }
                    }
                }.onFailure { err ->
                    System.err.println("AdGod passthrough error ($cleanHost:$reqPort): ${err.javaClass.simpleName}: ${err.message}")
                }
                break
            }

            // 1. Browsing Security check
            if (filterTraffic && settings.browsingSecurity.enabled) {
                browsingSecurityEngine.checkUrl(fullUrl, cleanHost)?.let { threat ->
                    val html = buildThreatWarningHtml(cleanHost, threat.indicator)
                    val bytes = html.toByteArray(Charsets.UTF_8)
                    writeSimpleHttpResponse(clientOut, 403, "Forbidden", "text/html; charset=utf-8", bytes)
                    recordStat(StatKind.THREAT_BLOCKED, company.name, company.category, appName, packageName, cleanHost, 2048L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = scheme.uppercase(),
                            method = method,
                            url = fullUrl,
                            domain = cleanHost,
                            requestType = "document",
                            status = LogStatus.THREAT,
                            statusCode = 403,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = threat.indicator,
                            filterList = threat.source,
                            bytesSaved = 2048L,
                            durationMs = (System.nanoTime() - startNs) / 1_000_000L,
                            requestHeaders = reqHeaders
                        )
                    )
                    return
                }
            }

            val refererHost = reqHeaders.firstOrNull { it.first.equals("Referer", ignoreCase = true) }
                ?.second?.let { DomainUtils.extractHost(it) }
            val reqType = inferRequestType(pathPart, reqHeaders)

            // 2. AdBlockEngine check
            var extraRemoveParams = emptyList<String>()
            if (filterTraffic && settings.adBlocker.enabled) {
                val match = adBlockEngine.checkRequest(fullUrl, refererHost?.let { "https://$it/" }, reqType)
                if (match.shouldBlock) {
                    val redirectStub = match.redirectResource?.let { RedirectStubs.resolve(it) }
                    if (redirectStub != null) {
                        writeSimpleHttpResponse(clientOut, 200, "OK", redirectStub.contentType, redirectStub.body)
                    } else if (reqType == "image") {
                        val gif = RedirectStubs.resolve("1x1.gif")!!
                        writeSimpleHttpResponse(clientOut, 200, "OK", gif.contentType, gif.body)
                    } else {
                        writeSimpleHttpResponse(clientOut, 204, "No Content", "text/plain", ByteArray(0))
                    }
                    val kind = if (match.isTracker) StatKind.TRACKER_BLOCKED else StatKind.AD_BLOCKED
                    val saved = 2048L
                    recordStat(kind, company.name, company.category, appName, packageName, cleanHost, saved)
                    logBus.push(
                        FilterLogEvent(
                            protocol = scheme.uppercase(),
                            method = method,
                            url = fullUrl,
                            domain = cleanHost,
                            requestType = reqType,
                            status = LogStatus.BLOCKED,
                            statusCode = if (redirectStub != null || reqType == "image") 200 else 204,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = match.rule,
                            filterList = match.filterList,
                            bytesSaved = saved,
                            durationMs = (System.nanoTime() - startNs) / 1_000_000L,
                            requestHeaders = reqHeaders
                        )
                    )
                    break
                }
                if (match.removeParams.isNotEmpty()) {
                    extraRemoveParams = match.removeParams
                }
            }

            // 3. Stealth Engine request transforms
            val stealthOutcome = if (filterTraffic) {
                StealthEngine.applyRequestStealth(
                    fullUrl = fullUrl,
                    headers = reqHeaders,
                    reqHost = cleanHost,
                    sourceHost = refererHost,
                    cfg = settings.stealth,
                    extraRemoveParams = extraRemoveParams
                )
            } else {
                com.adgod.core.engine.StealthRequestOutcome(fullUrl, reqHeaders.toMutableList(), emptyList())
            }
            val finalPath = if (stealthOutcome.updatedUrl != fullUrl) {
                extractPathFromUrl(stealthOutcome.updatedUrl)
            } else {
                pathPart
            }
            val finalReqHeaders = stealthOutcome.updatedHeaders.toMutableList()
            replaceHeader(finalReqHeaders, "Connection", "close")
            replaceHeader(finalReqHeaders, "Proxy-Connection", "close")

            // 4. Upstream HTTP(S) call (connect direct to real dstIp to avoid redundant/failing DNS lookups)
            var headersWritten = false
            val upstreamResult = runCatching {
                val raw = outboundDialer.dial(cleanHost, reqPort, settings.outboundProxy, directHostOverride = connectIp)
                val up = if (scheme == "https") wrapTlsClient(raw, cleanHost, reqPort) else raw
                up.use { socket ->
                    writeHttpRequest(socket.outputStream, method, finalPath, finalReqHeaders, reqBody)
                    val upIn = BufferedInputStream(socket.inputStream)
                    val statusLine = readLine(upIn) ?: throw EOFException("Upstream closed")
                    val statusCode = statusLine.split(' ').getOrNull(1)?.toIntOrNull() ?: 200
                    val respHeaders = readHeaders(upIn).toMutableList()

                    val stealthRespActions = if (filterTraffic) {
                        StealthEngine.applyResponseStealth(respHeaders, cleanHost, refererHost, settings.stealth)
                    } else emptyList()
                    val allActions = stealthOutcome.actions + stealthRespActions

                    val contentType = respHeaders.firstOrNull { it.first.equals("Content-Type", ignoreCase = true) }?.second.orEmpty()
                    val respLenLong = respHeaders.firstOrNull { it.first.equals("Content-Length", ignoreCase = true) }?.second?.trim()?.toLongOrNull() ?: -1L
                    val isHtml = contentType.contains("text/html", ignoreCase = true)
                    val isSse = contentType.contains("text/event-stream", ignoreCase = true)
                    val isChunked = respHeaders.any {
                        it.first.equals("Transfer-Encoding", ignoreCase = true) && it.second.contains("chunked", ignoreCase = true)
                    }
                    val encoding = respHeaders.firstOrNull { it.first.equals("Content-Encoding", ignoreCase = true) }?.second.orEmpty()

                    if (filterTraffic && isHtml && !isSse && !isChunked && respLenLong in 1L..(2L * 1024L * 1024L) &&
                        (encoding.isEmpty() || encoding.equals("gzip", ignoreCase = true))
                    ) {
                        val rawBytes = readExactBytes(upIn, respLenLong.toInt())
                        val decodedHtml = if (encoding.equals("gzip", ignoreCase = true)) {
                            runCatching { GZIPInputStream(ByteArrayInputStream(rawBytes)).readBytes() }.getOrDefault(rawBytes)
                        } else rawBytes
                        val injected = injectHtmlProtection(
                            html = String(decodedHtml, Charsets.UTF_8),
                            domain = cleanHost,
                            settings = settings
                        )
                        val outBytes = injected.toByteArray(Charsets.UTF_8)
                        respHeaders.removeAll { it.first.equals("Content-Encoding", ignoreCase = true) }
                        replaceHeader(respHeaders, "Content-Length", outBytes.size.toString())
                        replaceHeader(respHeaders, "Connection", "close")
                        headersWritten = true
                        writeHttpResponse(clientOut, statusLine, respHeaders, outBytes)
                    } else {
                        // Streaming passthrough: honor exact Content-Length when known to avoid waiting for socket EOF/timeout
                        replaceHeader(respHeaders, "Connection", "close")
                        writeHttpResponseHeaders(clientOut, statusLine, respHeaders)
                        headersWritten = true
                        if (method == "HEAD" || statusCode == 204 || statusCode == 304 || statusCode in 100..199) {
                            // No response body per HTTP semantics
                        } else if (!isChunked && !isSse && respLenLong >= 0L) {
                            copyExactBytes(upIn, clientOut, respLenLong)
                        } else {
                            upIn.copyTo(clientOut, bufferSize = 16 * 1024)
                        }
                        clientOut.flush()
                    }

                    recordStat(StatKind.ALLOWED, company.name, company.category, appName, packageName, cleanHost, 0L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = scheme.uppercase(),
                            method = method,
                            url = stealthOutcome.updatedUrl,
                            domain = cleanHost,
                            requestType = reqType,
                            status = if (allActions.isNotEmpty()) LogStatus.MODIFIED else LogStatus.ALLOWED,
                            statusCode = statusCode,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            stealthActions = allActions,
                            durationMs = (System.nanoTime() - startNs) / 1_000_000L,
                            requestHeaders = finalReqHeaders,
                            responseHeaders = respHeaders
                        )
                    )
                }
            }

            if (upstreamResult.isFailure) {
                if (!headersWritten) {
                    val msg = upstreamResult.exceptionOrNull()?.message ?: "Bad Gateway"
                    runCatching {
                        writeSimpleHttpResponse(clientOut, 502, "Bad Gateway", "text/plain; charset=utf-8", msg.toByteArray(Charsets.UTF_8))
                    }
                }
                break
            }

            if (!isProxyMode) break
            break // Connection: close enforced cleanly per request loop
        }
    }

    private fun injectHtmlProtection(html: String, domain: String, settings: AppSettings): String {
        val sb = StringBuilder()
        if (settings.adBlocker.enabled) {
            val selectors = adBlockEngine.cosmeticSelectorsFor(domain).take(200)
            if (selectors.isNotEmpty()) {
                sb.append("<style data-adgod=\"cosmetic\">")
                sb.append(selectors.joinToString(","))
                sb.append("{display:none!important;visibility:hidden!important;}</style>")
            }
        }
        if (settings.stealth.enabled && settings.stealth.blockWebrtc) {
            sb.append("<script data-adgod=\"webrtc\">")
            sb.append(StealthEngine.webrtcBlockerScript())
            sb.append("</script>")
        }
        if (sb.isEmpty()) return html
        val headCloseIdx = html.indexOf("</head>", ignoreCase = true)
        return if (headCloseIdx >= 0) {
            html.substring(0, headCloseIdx) + sb.toString() + html.substring(headCloseIdx)
        } else {
            sb.toString() + html
        }
    }

    private fun buildThreatWarningHtml(domain: String, indicator: String): String = """
        <!doctype html>
        <html lang="zh-CN">
        <head>
          <meta charset="utf-8"/>
          <meta name="viewport" content="width=device-width,initial-scale=1"/>
          <title>AdGod 安全警告</title>
          <style>
            body{font-family:system-ui,sans-serif;background:#111417;color:#f1f5f9;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:20px}
            .card{max-width:460px;background:#1c2128;border:1px solid #a78bfa;border-radius:16px;padding:28px;text-align:center}
            h1{color:#a78bfa;font-size:22px;margin:0 0 12px}
            p{color:#cbd5e1;font-size:14px;line-height:1.6}
            code{background:#0d1117;padding:2px 6px;border-radius:6px;color:#e2e8f0}
            a.btn{display:inline-block;margin-top:18px;padding:10px 18px;border-radius:10px;background:#374151;color:#fff;text-decoration:none;font-size:13px}
          </style>
        </head>
        <body>
          <div class="card">
            <h1>AdGod 浏览安全已拦截</h1>
            <p>目标域名 <code>$domain</code> 命中威胁库规则 <code>$indicator</code>，可能存在钓鱼、恶意软件或挖矿风险。</p>
            <a class="btn" href="/__adgod/bypass?domain=$domain">临时放行 15 分钟</a>
          </div>
        </body>
        </html>
    """.trimIndent()

    private fun tunnelRaw(
        clientIn: InputStream,
        clientOut: OutputStream,
        sniHost: String,
        connectIp: String,
        port: Int,
        settings: AppSettings,
        abortable: AbortableInputStream? = null
    ) {
        runCatching {
            val targetForProxy = sniHost.ifBlank { connectIp }
            outboundDialer.dial(
                targetHost = targetForProxy,
                targetPort = port,
                proxySettings = settings.outboundProxy,
                directHostOverride = connectIp
            ).use { up ->
                // Long-lived raw tunnels (e.g., QQ MSF 60-270s heartbeat, SSH, IM push) must never hit 20s read timeout.
                configureRawTunnelSocket(up)
                // Wire session abort (RST / idle eviction / shutdown) to immediately close upstream socket so threads never leak.
                abortable?.registerAbortHook { runCatching { up.close() } }
                val halfCloseTimer = AtomicReference<ScheduledFuture<*>?>(null)
                try {
                    pipeBidirectional(
                        inA = clientIn,
                        outA = clientOut,
                        inB = up.inputStream,
                        outB = up.outputStream,
                        onAtoBEof = {
                            runCatching { up.shutdownOutput() }
                            // Schedule real socket close instead of mutating soTimeout (cross-thread soTimeout
                            // changes do not wake an active Socket.read() on Android).
                            scheduleHalfCloseTeardown(up, halfCloseTimer, halfCloseGraceMs)
                        },
                        closeA = { abortable?.abortStream() ?: runCatching { clientIn.close() } }
                    )
                } finally {
                    halfCloseTimer.getAndSet(null)?.cancel(false)
                    abortable?.clearAbortHook()
                }
            }
        }.onFailure { err ->
            System.err.println("AdGod tunnelRaw error ($connectIp:$port): ${err.javaClass.simpleName}: ${err.message}")
        }
    }

    private fun wrapTlsClient(raw: Socket, host: String, port: Int): SSLSocket {
        val sf = javax.net.ssl.SSLSocketFactory.getDefault() as javax.net.ssl.SSLSocketFactory
        val ssl = sf.createSocket(raw, host, port, true) as SSLSocket
        val params = ssl.sslParameters
        if (!DomainUtils.isIpAddress(host)) {
            params.serverNames = listOf(javax.net.ssl.SNIHostName(host))
        }
        ssl.sslParameters = params
        ssl.startHandshake()
        return ssl
    }

    private fun pipeBidirectional(
        inA: InputStream,
        outA: OutputStream,
        inB: InputStream,
        outB: OutputStream,
        onAtoBEof: () -> Unit = {},
        onBtoAEof: () -> Unit = {},
        closeA: () -> Unit = {}
    ) {
        val t = Thread({
            runCatching {
                inA.copyTo(outB, 8192)
                outB.flush()
            }
            onAtoBEof()
        }, "adgod-pipe-up")
        t.isDaemon = true
        t.start()
        runCatching {
            inB.copyTo(outA, 8192)
            outA.flush()
        }
        onBtoAEof()
        // Actively unblock the local-to-upstream pump thread when upstream closes (avoids 1.5s hang).
        closeA()
        runCatching { t.join(250) }
        if (t.isAlive) runCatching { t.interrupt() }
    }

    private fun copyExactBytes(inp: InputStream, out: OutputStream, totalBytes: Long) {
        var remaining = totalBytes
        val buf = ByteArray(16 * 1024)
        while (remaining > 0L) {
            val toRead = minOf(buf.size.toLong(), remaining).toInt()
            val n = inp.read(buf, 0, toRead)
            if (n <= 0) break
            out.write(buf, 0, n)
            remaining -= n.toLong()
        }
    }

    private fun extractPathFromUrl(url: String): String {
        val afterScheme = url.substringAfter("://", "")
        if (afterScheme.isEmpty()) return if (url.startsWith("/")) url else "/$url"
        val slashIdx = afterScheme.indexOf('/')
        return if (slashIdx >= 0) afterScheme.substring(slashIdx) else "/"
    }

    private fun readWithPeekTimeout(inp: InputStream, buf: ByteArray, timeoutMs: Long): Int =
        if (inp is TimedPeekInputStream) {
            runCatching { inp.readWithTimeout(buf, 0, buf.size, timeoutMs) }.getOrDefault(-1)
        } else {
            runCatching { inp.read(buf) }.getOrDefault(-1)
        }

    companion object {
        internal const val PEEK_INITIAL_TIMEOUT_MS = 250L
        private const val PEEK_TLS_CONTINUATION_TIMEOUT_MS = 1_500L
        internal const val HALF_CLOSE_GRACE_MS = 5_000L

        private val halfCloseScheduler = Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "adgod-halfclose-timer").apply { isDaemon = true }
        }

        internal fun scheduleHalfCloseTeardown(
            socket: Socket,
            holder: AtomicReference<ScheduledFuture<*>?>,
            graceMs: Long
        ) {
            val delayMs = graceMs.coerceAtLeast(1L)
            val future = runCatching {
                halfCloseScheduler.schedule({ runCatching { socket.close() } }, delayMs, TimeUnit.MILLISECONDS)
            }.getOrNull() ?: return
            val prev = holder.getAndSet(future)
            prev?.cancel(false)
        }

        internal fun configureRawTunnelSocket(socket: Socket) {
            runCatching { socket.soTimeout = 0 }
            runCatching { socket.keepAlive = true }
        }
    }

    private fun readLine(inp: InputStream): String? {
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

    private fun readHeaders(inp: InputStream): List<Pair<String, String>> {
        val headers = ArrayList<Pair<String, String>>()
        while (true) {
            val line = readLine(inp) ?: break
            if (line.isEmpty()) break
            val idx = line.indexOf(':')
            if (idx > 0) {
                headers.add(line.substring(0, idx).trim() to line.substring(idx + 1).trim())
            }
        }
        return headers
    }

    private fun readExactBytes(inp: InputStream, length: Int): ByteArray {
        val out = ByteArray(length)
        var read = 0
        while (read < length) {
            val n = inp.read(out, read, length - read)
            if (n <= 0) break
            read += n
        }
        return if (read == length) out else out.copyOf(read)
    }

    private fun writeHttpRequest(
        out: OutputStream,
        method: String,
        path: String,
        headers: List<Pair<String, String>>,
        body: ByteArray
    ) {
        val sb = StringBuilder()
        sb.append("$method $path HTTP/1.1\r\n")
        for ((k, v) in headers) {
            if (!k.equals("Proxy-Connection", ignoreCase = true)) {
                sb.append("$k: $v\r\n")
            }
        }
        sb.append("\r\n")
        out.write(sb.toString().toByteArray(Charsets.ISO_8859_1))
        if (body.isNotEmpty()) out.write(body)
        out.flush()
    }

    private fun writeHttpResponseHeaders(
        out: OutputStream,
        statusLine: String,
        headers: List<Pair<String, String>>
    ) {
        val sb = StringBuilder()
        sb.append("$statusLine\r\n")
        for ((k, v) in headers) sb.append("$k: $v\r\n")
        sb.append("\r\n")
        out.write(sb.toString().toByteArray(Charsets.ISO_8859_1))
        out.flush()
    }

    private fun writeHttpResponse(
        out: OutputStream,
        statusLine: String,
        headers: List<Pair<String, String>>,
        body: ByteArray
    ) {
        writeHttpResponseHeaders(out, statusLine, headers)
        if (body.isNotEmpty()) out.write(body)
        out.flush()
    }

    private fun writeSimpleHttpResponse(
        out: OutputStream,
        code: Int,
        reason: String,
        contentType: String,
        body: ByteArray,
        extraHeaders: List<Pair<String, String>> = emptyList()
    ) {
        val headers = mutableListOf(
            "Content-Type" to contentType,
            "Content-Length" to body.size.toString(),
            "Connection" to "close"
        )
        headers.addAll(extraHeaders)
        writeHttpResponse(out, "HTTP/1.1 $code $reason", headers, body)
    }

    private fun replaceHeader(headers: MutableList<Pair<String, String>>, name: String, value: String) {
        headers.removeAll { it.first.equals(name, ignoreCase = true) }
        headers.add(name to value)
    }

    private fun isHttpStart(prefix: String): Boolean =
        listOf("GET ", "POST ", "PUT ", "DELETE ", "HEAD ", "OPTIONS ", "PATCH ", "TRACE ", "CONNECT ").any { prefix.startsWith(it) }

    private fun resolveRequestTarget(
        rawTarget: String,
        hostHeader: String?,
        defaultHost: String,
        defaultPort: Int
    ): Triple<String, Int, String> {
        if (rawTarget.startsWith("http://", ignoreCase = true) || rawTarget.startsWith("https://", ignoreCase = true)) {
            val (h, p) = parseUrlHostPort(rawTarget, defaultPort)
            val afterScheme = rawTarget.substringAfter("://")
            val pathIdx = afterScheme.indexOf('/')
            val path = if (pathIdx >= 0) afterScheme.substring(pathIdx) else "/"
            return Triple(h, p, path)
        }
        val (h, p) = if (!hostHeader.isNullOrBlank()) parseAuthority(hostHeader, defaultPort) else (defaultHost to defaultPort)
        return Triple(h, p, if (rawTarget.startsWith("/")) rawTarget else "/$rawTarget")
    }

    private fun parseUrlHostPort(url: String, defaultPort: Int): Pair<String, Int> {
        val afterScheme = url.substringAfter("://", url)
        val authority = afterScheme.substringBefore('/')
        val fallback = if (url.startsWith("https://", ignoreCase = true)) 443 else defaultPort
        return parseAuthority(authority, fallback)
    }

    private fun parseAuthority(authority: String, defaultPort: Int): Pair<String, Int> =
        if (authority.startsWith("[")) {
            val host = authority.substringAfter('[').substringBefore(']')
            val port = authority.substringAfter(']').removePrefix(":").toIntOrNull() ?: defaultPort
            host to port
        } else {
            val parts = authority.split(':')
            if (parts.size >= 2) parts[0] to (parts[1].toIntOrNull() ?: defaultPort) else parts[0] to defaultPort
        }

    private fun isDefaultPort(scheme: String, port: Int): Boolean =
        (scheme == "http" && port == 80) || (scheme == "https" && port == 443)

    private fun inferRequestType(path: String, headers: List<Pair<String, String>>): String {
        val cleanPath = path.substringBefore('?').lowercase()
        val accept = headers.firstOrNull { it.first.equals("Accept", ignoreCase = true) }?.second.orEmpty().lowercase()
        return when {
            cleanPath.endsWith(".js") || cleanPath.endsWith(".mjs") -> "script"
            cleanPath.endsWith(".css") -> "stylesheet"
            cleanPath.endsWith(".png") || cleanPath.endsWith(".jpg") || cleanPath.endsWith(".jpeg") ||
                cleanPath.endsWith(".gif") || cleanPath.endsWith(".webp") || cleanPath.endsWith(".svg") ||
                cleanPath.endsWith(".ico") -> "image"
            cleanPath.endsWith(".woff") || cleanPath.endsWith(".woff2") || cleanPath.endsWith(".ttf") -> "font"
            cleanPath.endsWith(".mp4") || cleanPath.endsWith(".webm") || cleanPath.endsWith(".m3u8") -> "media"
            accept.contains("text/html") -> "document"
            accept.contains("application/json") -> "xmlhttprequest"
            else -> "other"
        }
    }

    private fun parseQueryParam(path: String, key: String): String? {
        val q = path.substringAfter('?', "")
        for (pair in q.split('&')) {
            if (pair.substringBefore('=') == key) {
                return runCatching {
                    URLDecoder.decode(pair.substringAfter('=', ""), StandardCharsets.UTF_8.name())
                }.getOrNull()
            }
        }
        return null
    }
}

class LocalHttpMitmProxy(
    private val handler: TcpConnectionHandler
) : Closeable {
    private var serverSocket: ServerSocket? = null
    private var scope: CoroutineScope? = null

    val boundPort: Int
        get() = serverSocket?.localPort ?: -1

    @Synchronized
    fun start(host: String = "127.0.0.1", port: Int = 18080): Int {
        if (serverSocket != null) return boundPort
        val ss = ServerSocket(port, 64, InetAddress.getByName(host))
        serverSocket = ss
        val s = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        scope = s
        s.launch {
            while (isActive && !ss.isClosed) {
                val client = runCatching { ss.accept() }.getOrNull() ?: break
                launch {
                    runCatching { handler.handleHttpProxyClient(client) }
                        .onFailure {
                            if (it !is EOFException) {
                                System.err.println("AdGod proxy error: ${it.message}")
                            }
                        }
                }
            }
        }
        return ss.localPort
    }

    @Synchronized
    override fun close() {
        runCatching { serverSocket?.close() }
        serverSocket = null
        scope?.cancel()
        scope = null
    }
}
