package com.adgod.core.net.dns

import com.adgod.core.data.log.FilteringLogBus
import com.adgod.core.data.stats.StatsSqlStore
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.engine.DnsFilterEngine
import com.adgod.core.engine.DomainUtils
import com.adgod.core.model.AppSettings
import com.adgod.core.model.CompanyDb
import com.adgod.core.model.DnsProtocol
import com.adgod.core.model.DnsServerPreset
import com.adgod.core.model.FilterLogEvent
import com.adgod.core.model.LogStatus
import com.adgod.core.model.StatKind
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.ConnectionPool
import okhttp3.Dispatcher
import okhttp3.Dns
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import tech.kwik.core.QuicClientConnection
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.DatagramSocket
import java.net.Inet6Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.net.StandardProtocolFamily
import java.net.URI
import java.nio.ByteBuffer
import java.nio.channels.DatagramChannel
import java.nio.channels.SelectionKey
import java.nio.channels.Selector
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import javax.net.SocketFactory
import javax.net.ssl.SNIHostName
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory

interface SocketProtector {
    fun protect(socket: Socket): Boolean
    fun protect(datagram: DatagramSocket): Boolean

    companion object {
        val NOOP = object : SocketProtector {
            override fun protect(socket: Socket): Boolean = true
            override fun protect(datagram: DatagramSocket): Boolean = true
        }
    }
}

/**
 * Allocates a plain java.net.Socket and binds it to an ephemeral local port BEFORE VpnService.protect(socket).
 * Binding forces the OS file descriptor to be created immediately (avoiding fd=-1 silent failures on Android 15 OEM ROMs)
 * without using SocketChannel.open().socket() (whose SocketAdaptor deadlocks concurrent full-duplex read()/write()
 * on Channels.writeFully / blockingLock() and ignores cross-thread soTimeout mutations).
 */
fun openProtectedTcpSocket(protector: SocketProtector, targetIsIpv6: Boolean = false): Socket {
    val socket = Socket()
    val bound = if (targetIsIpv6) {
        runCatching { socket.bind(InetSocketAddress("::", 0)) }.isSuccess
    } else {
        false
    }
    if (!bound) {
        runCatching { socket.bind(null) }
    }
    protector.protect(socket)
    return socket
}

private class ProtectingSocketFactory(
    private val protector: SocketProtector
) : SocketFactory() {
    override fun createSocket(): Socket = openProtectedTcpSocket(protector)
    override fun createSocket(host: String, port: Int): Socket =
        openProtectedTcpSocket(protector, targetIsIpv6 = host.contains(':')).apply {
            connect(InetSocketAddress(host, port), 3500)
        }
    override fun createSocket(host: String, port: Int, localHost: InetAddress, localPort: Int): Socket =
        Socket().apply {
            bind(InetSocketAddress(localHost, localPort))
            protector.protect(this)
            connect(InetSocketAddress(host, port), 3500)
        }
    override fun createSocket(host: InetAddress, port: Int): Socket =
        openProtectedTcpSocket(protector, targetIsIpv6 = host is Inet6Address).apply {
            connect(InetSocketAddress(host, port), 3500)
        }
    override fun createSocket(address: InetAddress, port: Int, localAddress: InetAddress, localPort: Int): Socket =
        Socket().apply {
            bind(InetSocketAddress(localAddress, localPort))
            protector.protect(this)
            connect(InetSocketAddress(address, port), 3500)
        }
}

class DnsUpstreamClient(
    private val protector: SocketProtector = SocketProtector.NOOP
) {
    private data class DohClientKey(
        val targetHost: String,
        val bootstrapIp: String?,
        val allowInsecureTls: Boolean
    )

    private val dnsMediaType = "application/dns-message".toMediaType()
    private val socketFactory = ProtectingSocketFactory(protector)

    // Shared pool & dispatcher eliminate per-query OkHttpClient thread/FD leaks.
    private val sharedDispatcher = Dispatcher().apply {
        maxRequests = 64
        maxRequestsPerHost = 16
    }
    private val sharedPool = ConnectionPool(16, 2, TimeUnit.MINUTES)
    private val dohClients = ConcurrentHashMap<DohClientKey, OkHttpClient>()
    private val insecureSslContext by lazy { InsecureTlsHelper.createSslContext() }

    fun resolve(query: ByteArray, server: DnsServerPreset): ByteArray = when (server.protocol) {
        DnsProtocol.DOH -> resolveDoh(query, server)
        DnsProtocol.DOT -> resolveDot(query, server)
        DnsProtocol.DOQ -> resolveDoq(query, server)
        DnsProtocol.UDP -> resolveUdp(query, server)
        DnsProtocol.TCP -> resolveTcp(query, server)
    }

    suspend fun testLatency(server: DnsServerPreset): Result<Long> = withContext(Dispatchers.IO) {
        runCatching {
            val probe = DnsMessageCodec.buildQuery("example.com", DnsMessageCodec.TYPE_A)
            val start = System.nanoTime()
            val response = resolve(probe, server)
            if (response.size < 12) error("Invalid DNS response")
            (System.nanoTime() - start) / 1_000_000L
        }
    }

    private fun getOrCreateDohClient(
        targetHost: String,
        bootstrap: String?,
        allowInsecureTls: Boolean
    ): OkHttpClient {
        val key = DohClientKey(targetHost.lowercase(), bootstrap, allowInsecureTls)
        dohClients[key]?.let { return it }

        if (dohClients.size > 16) {
            dohClients.clear()
        }

        val customDns = object : Dns {
            override fun lookup(hostname: String): List<InetAddress> {
                if (bootstrap != null && hostname.equals(targetHost, ignoreCase = true)) {
                    return listOf(InetAddress.getByName(bootstrap))
                }
                return Dns.SYSTEM.lookup(hostname)
            }
        }

        val clientBuilder = OkHttpClient.Builder()
            .dispatcher(sharedDispatcher)
            .connectionPool(sharedPool)
            .protocols(listOf(Protocol.HTTP_1_1))
            .socketFactory(socketFactory)
            .dns(customDns)
            .callTimeout(3, TimeUnit.SECONDS)
            .connectTimeout(2500, TimeUnit.MILLISECONDS)
            .readTimeout(2500, TimeUnit.MILLISECONDS)
            .writeTimeout(2500, TimeUnit.MILLISECONDS)
            .retryOnConnectionFailure(false)
        if (allowInsecureTls) {
            clientBuilder.sslSocketFactory(insecureSslContext.socketFactory, InsecureTlsHelper.trustAllManager)
            clientBuilder.hostnameVerifier(InsecureTlsHelper.acceptAllHostnameVerifier)
        }
        val created = clientBuilder.build()
        return dohClients.putIfAbsent(key, created) ?: created
    }

    private fun resolveDoh(query: ByteArray, server: DnsServerPreset): ByteArray {
        val uri = URI(server.endpoint)
        val targetHost = uri.host ?: error("Invalid DoH endpoint: ${server.endpoint}")
        val bootstrap = server.bootstrapIp?.takeIf { it.isNotBlank() }
        val client = getOrCreateDohClient(targetHost, bootstrap, server.allowInsecureTls)

        // RFC 8484 §4.1: send TX ID = 0 for HTTP cache compatibility and restore client's TX ID on response
        val origTxId = readTxId(query)
        val wireQuery = if (query.size >= 2) DnsMessageCodec.rewriteTransactionId(query, 0) else query

        val req = Request.Builder()
            .url(server.endpoint)
            .header("Accept", "application/dns-message")
            .post(wireQuery.toRequestBody(dnsMediaType))
            .build()

        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) error("DoH HTTP ${resp.code}")
            val bytes = resp.body?.bytes() ?: error("Empty DoH response")
            if (bytes.size < 12) error("Short DoH response: ${bytes.size}")
            return DnsMessageCodec.rewriteTransactionId(bytes, origTxId)
        }
    }

    private fun resolveDot(query: ByteArray, server: DnsServerPreset): ByteArray {
        val (host, port) = parseHostPort(server.endpoint, defaultPort = 853, stripSchemes = listOf("tls://"))
        val connectHost = server.bootstrapIp?.takeIf { it.isNotBlank() } ?: host

        val rawSocket = openProtectedTcpSocket(protector, targetIsIpv6 = connectHost.trim('[', ']').contains(':'))
        rawSocket.connect(InetSocketAddress(connectHost, port), 3500)
        rawSocket.soTimeout = 3500

        val sslFactory = if (server.allowInsecureTls) {
            insecureSslContext.socketFactory
        } else {
            SSLSocketFactory.getDefault() as SSLSocketFactory
        }
        (sslFactory.createSocket(rawSocket, host, port, true) as SSLSocket).use { ssl ->
            if (!DomainUtils.isIpAddress(host)) {
                val params = ssl.sslParameters
                params.serverNames = listOf(SNIHostName(host))
                ssl.sslParameters = params
            }
            ssl.startHandshake()

            val dos = DataOutputStream(ssl.outputStream)
            dos.writeShort(query.size)
            dos.write(query)
            dos.flush()

            val dis = DataInputStream(ssl.inputStream)
            val len = dis.readUnsignedShort()
            if (len < 12) error("Short DoT response: $len")
            val reply = ByteArray(len)
            dis.readFully(reply)
            return reply
        }
    }

    internal fun buildDoqConnectionBuilder(server: DnsServerPreset): QuicClientConnection.Builder {
        val (host, port) = parseHostPort(server.endpoint, defaultPort = 853, stripSchemes = listOf("quic://"))
        val connectHost = server.bootstrapIp?.takeIf { it.isNotBlank() } ?: host
        val uri = URI("https://$connectHost:$port")

        val builder = QuicClientConnection.newBuilder()
            .uri(uri)
            .applicationProtocol("doq")
            .connectTimeout(java.time.Duration.ofSeconds(4))
        if (connectHost != host) {
            builder.uri(URI("https://$host:$port"))
        }
        if (server.allowInsecureTls) {
            builder.noServerCertificateCheck()
        }
        return builder
    }

    private fun resolveDoq(query: ByteArray, server: DnsServerPreset): ByteArray {
        val connection = buildDoqConnectionBuilder(server).build()
        try {
            connection.connect()
            val stream = connection.createStream(true)
            val out = DataOutputStream(stream.outputStream)
            val origTxId = readTxId(query)
            val zeroTxQuery = if (query.size >= 2) DnsMessageCodec.rewriteTransactionId(query, 0) else query
            out.writeShort(zeroTxQuery.size)
            out.write(zeroTxQuery)
            out.flush()
            stream.outputStream.close()

            val inp = DataInputStream(stream.inputStream)
            val len = inp.readUnsignedShort()
            if (len < 12) error("Short DoQ response: $len")
            val reply = ByteArray(len)
            inp.readFully(reply)
            return DnsMessageCodec.rewriteTransactionId(reply, origTxId)
        } finally {
            runCatching { connection.close() }
        }
    }

    private fun resolveUdp(query: ByteArray, server: DnsServerPreset): ByteArray {
        val (host, port) = parseHostPort(server.endpoint, defaultPort = 53, stripSchemes = listOf("udp://"))
        val connectHost = (server.bootstrapIp?.takeIf { it.isNotBlank() } ?: host).trim('[', ']')
        val origTxId = readTxId(query)
        val addr = InetAddress.getByName(connectHost)
        val family = if (addr is Inet6Address) StandardProtocolFamily.INET6 else StandardProtocolFamily.INET
        val channel = runCatching { DatagramChannel.open(family) }.getOrElse { DatagramChannel.open() }
        channel.use { ch ->
            ch.configureBlocking(false)
            protector.protect(ch.socket())
            ch.bind(null)
            ch.send(ByteBuffer.wrap(query), InetSocketAddress(addr, port))
            Selector.open().use { sel ->
                ch.register(sel, SelectionKey.OP_READ)
                val ready = sel.select(2500L)
                if (ready <= 0) throw SocketTimeoutException("UDP DNS timeout: $connectHost:$port")
                val buf = ByteBuffer.allocate(4096)
                ch.receive(buf) ?: throw SocketTimeoutException("Empty UDP DNS packet: $connectHost:$port")
                val len = buf.position()
                if (len < 12) error("Short UDP DNS response: $len")
                buf.flip()
                val reply = ByteArray(len)
                buf.get(reply)
                return DnsMessageCodec.rewriteTransactionId(reply, origTxId)
            }
        }
    }

    private fun resolveTcp(query: ByteArray, server: DnsServerPreset): ByteArray {
        val (host, port) = parseHostPort(server.endpoint, defaultPort = 53, stripSchemes = listOf("tcp://"))
        val connectHost = (server.bootstrapIp?.takeIf { it.isNotBlank() } ?: host).trim('[', ']')
        openProtectedTcpSocket(protector, targetIsIpv6 = connectHost.contains(':')).use { socket ->
            socket.connect(InetSocketAddress(connectHost, port), 3500)
            socket.soTimeout = 3500
            val dos = DataOutputStream(socket.outputStream)
            dos.writeShort(query.size)
            dos.write(query)
            dos.flush()
            val dis = DataInputStream(socket.inputStream)
            val len = dis.readUnsignedShort()
            if (len < 12) error("Short TCP DNS response: $len")
            val reply = ByteArray(len)
            dis.readFully(reply)
            return reply
        }
    }

    private fun readTxId(query: ByteArray): Int =
        if (query.size >= 2) ((query[0].toInt() and 0xFF) shl 8) or (query[1].toInt() and 0xFF) else 0

    private fun parseHostPort(endpoint: String, defaultPort: Int, stripSchemes: List<String>): Pair<String, Int> {
        var clean = endpoint.trim()
        stripSchemes.forEach { scheme ->
            if (clean.startsWith(scheme, ignoreCase = true)) {
                clean = clean.substring(scheme.length)
            }
        }
        clean = clean.substringBefore('/')
        return if (clean.startsWith("[")) {
            val host = clean.substringAfter('[').substringBefore(']')
            val after = clean.substringAfter(']')
            val port = after.removePrefix(":").toIntOrNull() ?: defaultPort
            host to port
        } else {
            val parts = clean.split(':')
            if (parts.size >= 2) {
                parts[0] to (parts[1].toIntOrNull() ?: defaultPort)
            } else {
                parts[0] to defaultPort
            }
        }
    }
}

class DnsPipeline(
    private val settingsProvider: () -> AppSettings,
    private val dnsFilterEngine: DnsFilterEngine,
    private val browsingSecurityEngine: BrowsingSecurityEngine,
    private val dnsCache: DnsCache,
    private val upstreamClient: DnsUpstreamClient,
    private val statsStore: StatsSqlStore,
    private val logBus: FilteringLogBus,
    private val fallbackServersProvider: () -> List<DnsServerPreset> = { defaultFallbackServers() },
    private val clockMs: () -> Long = { System.currentTimeMillis() },
    private val statsRecorder: ((StatKind, String, String, String, String, String, Long) -> Unit)? = null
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
            statsStore.record(kind, company, category, appName, appPackage, domain, bytesSaved)
        }
    }
    @Volatile
    private var lastPrimaryId: String = ""

    @Volatile
    private var primaryFailedUntilMs: Long = 0L

    fun handleQuery(queryBytes: ByteArray, appName: String = "System", packageName: String = ""): ByteArray {
        val startNs = System.nanoTime()
        val settings = settingsProvider()
        val q = DnsMessageCodec.parseQuestion(queryBytes)
            ?: return DnsMessageCodec.buildServFailResponse(queryBytes)

        val domain = q.qname
        val company = CompanyDb.lookupCompany(domain)
        val server = settings.dns.activeServer()

        // 1. Browsing Security threat block
        if (settings.protectionEnabled && settings.browsingSecurity.enabled) {
            val threat = browsingSecurityEngine.checkUrl(null, domain)
            if (threat != null) {
                val reply = DnsMessageCodec.buildBlockedResponse(queryBytes, settings.dns.blockingMode)
                val dur = (System.nanoTime() - startNs) / 1_000_000L
                runCatching {
                    recordStat(StatKind.THREAT_BLOCKED, company.name, company.category, appName, packageName, domain, 512L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = "DNS",
                            method = qtypeName(q.qtype),
                            url = "dns://$domain",
                            domain = domain,
                            requestType = "dns",
                            status = LogStatus.THREAT,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = threat.indicator,
                            filterList = threat.source,
                            bytesSaved = 512L,
                            durationMs = dur
                        )
                    )
                }
                return reply
            }
        }

        // 2. DNS filter rules
        if (settings.protectionEnabled && settings.dns.enabled) {
            val dnsMatch = dnsFilterEngine.checkDomain(domain)
            if (dnsMatch != null && dnsMatch.blocked) {
                val reply = DnsMessageCodec.buildBlockedResponse(queryBytes, settings.dns.blockingMode)
                val dur = (System.nanoTime() - startNs) / 1_000_000L
                runCatching {
                    recordStat(StatKind.DNS_BLOCKED, company.name, company.category, appName, packageName, domain, 256L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = "DNS",
                            method = qtypeName(q.qtype),
                            url = "dns://$domain",
                            domain = domain,
                            requestType = "dns",
                            status = LogStatus.BLOCKED,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = dnsMatch.rule,
                            filterList = dnsMatch.filterList,
                            bytesSaved = 256L,
                            durationMs = dur
                        )
                    )
                }
                return reply
            }
        }

        // 3. TTL cache
        if (settings.dns.cacheEnabled) {
            dnsCache.get(domain, q.qtype, q.transactionId)?.let { cached ->
                val dur = (System.nanoTime() - startNs) / 1_000_000L
                runCatching {
                    recordStat(StatKind.ALLOWED, company.name, company.category, appName, packageName, domain, 0L)
                    logBus.push(
                        FilterLogEvent(
                            protocol = "DNS",
                            method = qtypeName(q.qtype),
                            url = "dns://$domain",
                            domain = domain,
                            requestType = "dns",
                            status = LogStatus.ALLOWED,
                            appName = appName,
                            packageName = packageName,
                            company = company.name,
                            category = company.category,
                            rule = "cache-hit",
                            filterList = server.name,
                            durationMs = dur
                        )
                    )
                }
                return cached
            }
        }

        // 4. Resilient upstream resolution with circuit breaker + fallback chain
        val (response, usedServer, usedFallback) = resolveWithFallback(queryBytes, server)
        val dur = (System.nanoTime() - startNs) / 1_000_000L

        if (settings.dns.cacheEnabled) {
            DnsMessageCodec.parseResponse(response)?.let { parsed ->
                if (parsed.rcode == DnsMessageCodec.RCODE_NOERROR || parsed.rcode == DnsMessageCodec.RCODE_NXDOMAIN) {
                    dnsCache.put(domain, q.qtype, response, parsed.minTtlSeconds)
                }
            }
        }

        runCatching {
            recordStat(StatKind.ALLOWED, company.name, company.category, appName, packageName, domain, 0L)
            logBus.push(
                FilterLogEvent(
                    protocol = usedServer.protocol.name,
                    method = qtypeName(q.qtype),
                    url = "dns://$domain",
                    domain = domain,
                    requestType = "dns",
                    status = LogStatus.ALLOWED,
                    appName = appName,
                    packageName = packageName,
                    company = company.name,
                    category = company.category,
                    filterList = if (usedFallback) "${usedServer.name} (fallback)" else usedServer.name,
                    durationMs = dur
                )
            )
        }
        return response
    }

    private fun resolveWithFallback(
        queryBytes: ByteArray,
        primary: DnsServerPreset
    ): Triple<ByteArray, DnsServerPreset, Boolean> {
        val now = clockMs()
        if (lastPrimaryId != primary.id) {
            lastPrimaryId = primary.id
            primaryFailedUntilMs = 0L
        }

        val fallbacks = runCatching { fallbackServersProvider() }
            .getOrDefault(emptyList())
            .filterNot { it.protocol == primary.protocol && it.endpoint.equals(primary.endpoint, ignoreCase = true) }

        val primaryHealthy = now >= primaryFailedUntilMs
        val candidates = if (primaryHealthy) {
            listOf(primary to false) + fallbacks.map { it to true }
        } else {
            fallbacks.map { it to true } + listOf(primary to false)
        }

        for ((candidate, isFallback) in candidates) {
            val reply = runCatching { upstreamClient.resolve(queryBytes, candidate) }.getOrNull()
            if (reply != null && reply.size >= 12) {
                if (!isFallback) {
                    primaryFailedUntilMs = 0L
                }
                return Triple(reply, candidate, isFallback)
            }
            if (!isFallback) {
                primaryFailedUntilMs = now + PRIMARY_COOLDOWN_MS
            }
        }

        return Triple(DnsMessageCodec.buildServFailResponse(queryBytes), primary, false)
    }

    private fun qtypeName(qtype: Int): String = when (qtype) {
        DnsMessageCodec.TYPE_A -> "A"
        DnsMessageCodec.TYPE_AAAA -> "AAAA"
        DnsMessageCodec.TYPE_CNAME -> "CNAME"
        DnsMessageCodec.TYPE_HTTPS -> "HTTPS"
        else -> "TYPE$qtype"
    }

    companion object {
        private const val PRIMARY_COOLDOWN_MS = 15_000L

        fun defaultFallbackServers(): List<DnsServerPreset> = listOf(
            DnsServerPreset(
                id = "fallback-alidns-udp",
                name = "AliDNS (UDP)",
                provider = "Alibaba",
                protocol = DnsProtocol.UDP,
                endpoint = "223.5.5.5:53",
                bootstrapIp = "223.5.5.5"
            ),
            DnsServerPreset(
                id = "fallback-dnspod-udp",
                name = "DNSPod (UDP)",
                provider = "Tencent",
                protocol = DnsProtocol.UDP,
                endpoint = "119.29.29.29:53",
                bootstrapIp = "119.29.29.29"
            ),
            DnsServerPreset(
                id = "fallback-google-udp",
                name = "Google DNS (UDP)",
                provider = "Google",
                protocol = DnsProtocol.UDP,
                endpoint = "8.8.8.8:53",
                bootstrapIp = "8.8.8.8"
            )
        )
    }
}
