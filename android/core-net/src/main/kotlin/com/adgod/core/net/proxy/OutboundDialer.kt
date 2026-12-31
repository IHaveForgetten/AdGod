package com.adgod.core.net.proxy

import com.adgod.core.engine.BuiltinExclusions
import com.adgod.core.model.OutboundProtocol
import com.adgod.core.model.OutboundProxySettings
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.dns.openProtectedTcpSocket
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.IOException
import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.util.Base64
import javax.net.ssl.SSLSocketFactory

class OutboundDialer(
    private val protector: SocketProtector = SocketProtector.NOOP,
    private val connectTimeoutMs: Int = 6000,
    private val readTimeoutMs: Int = 20_000
) {
    fun dial(
        targetHost: String,
        targetPort: Int,
        proxySettings: OutboundProxySettings,
        directHostOverride: String? = null
    ): Socket {
        val directTarget = directHostOverride?.takeIf { it.isNotBlank() } ?: targetHost
        val shouldUseProxy = proxySettings.conflictMode == ProxyConflictMode.VPN_CHAIN_OUTBOUND &&
            proxySettings.host.isNotBlank() &&
            proxySettings.port in 1..65535 &&
            !(proxySettings.bypassLan && BuiltinExclusions.isPrivateOrLoopback(directTarget))

        if (!shouldUseProxy) {
            return dialDirect(directTarget, targetPort)
        }

        return runCatching {
            when (proxySettings.protocol) {
                OutboundProtocol.SOCKS5 -> dialSocks5(targetHost, targetPort, proxySettings)
                OutboundProtocol.HTTP -> dialHttpConnect(targetHost, targetPort, proxySettings, useTls = false)
                OutboundProtocol.HTTPS -> dialHttpConnect(targetHost, targetPort, proxySettings, useTls = true)
            }
        }.getOrElse { err ->
            if (proxySettings.fallbackToDirect) {
                dialDirect(directTarget, targetPort)
            } else {
                throw err
            }
        }
    }

    suspend fun testConnectivity(proxySettings: OutboundProxySettings): Result<Long> = withContext(Dispatchers.IO) {
        runCatching {
            require(proxySettings.host.isNotBlank()) { "Proxy host is empty" }
            val start = System.nanoTime()
            val forcedSettings = proxySettings.copy(
                conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                fallbackToDirect = false,
                bypassLan = false
            )
            dial("example.com", 80, forcedSettings).use { sock ->
                sock.soTimeout = 4000
            }
            (System.nanoTime() - start) / 1_000_000L
        }
    }

    private fun isIpv6Host(host: String): Boolean {
        val clean = host.trim().removePrefix("[").removeSuffix("]")
        return clean.contains(':')
    }

    private fun dialDirect(host: String, port: Int): Socket {
        val socket = openProtectedTcpSocket(protector, targetIsIpv6 = isIpv6Host(host))
        socket.connect(InetSocketAddress(host, port), connectTimeoutMs)
        socket.soTimeout = readTimeoutMs
        return socket
    }

    private fun dialSocks5(targetHost: String, targetPort: Int, cfg: OutboundProxySettings): Socket {
        val socket = openProtectedTcpSocket(protector, targetIsIpv6 = isIpv6Host(cfg.host))
        socket.connect(InetSocketAddress(cfg.host.trim(), cfg.port), connectTimeoutMs)
        socket.soTimeout = connectTimeoutMs

        val out = socket.outputStream
        val inp = DataInputStream(BufferedInputStream(socket.inputStream))
        val hasAuth = cfg.username.isNotEmpty()

        // 1. Greeting
        if (hasAuth) {
            out.write(byteArrayOf(0x05, 0x02, 0x00, 0x02))
        } else {
            out.write(byteArrayOf(0x05, 0x01, 0x00))
        }
        out.flush()

        val ver = inp.readUnsignedByte()
        val chosenMethod = inp.readUnsignedByte()
        if (ver != 0x05) {
            socket.close()
            throw IOException("Invalid SOCKS5 version: $ver")
        }

        // 2. Username/Password auth (RFC 1929)
        if (chosenMethod == 0x02) {
            val userBytes = cfg.username.toByteArray(Charsets.UTF_8)
            val passBytes = cfg.password.toByteArray(Charsets.UTF_8)
            val authBuf = ByteArrayOutputStream()
            authBuf.write(0x01)
            authBuf.write(userBytes.size)
            authBuf.write(userBytes)
            authBuf.write(passBytes.size)
            authBuf.write(passBytes)
            out.write(authBuf.toByteArray())
            out.flush()

            val authVer = inp.readUnsignedByte()
            val authStatus = inp.readUnsignedByte()
            if (authVer != 0x01 || authStatus != 0x00) {
                socket.close()
                throw IOException("SOCKS5 authentication failed (status=$authStatus)")
            }
        } else if (chosenMethod != 0x00) {
            socket.close()
            throw IOException("SOCKS5 unsupported auth method: $chosenMethod")
        }

        // 3. CONNECT request
        val req = ByteArrayOutputStream()
        req.write(0x05) // VER
        req.write(0x01) // CMD = CONNECT
        req.write(0x00) // RSV

        val literalIp = parseLiteralIp(targetHost)
        when (literalIp) {
            is Inet4Address -> {
                req.write(0x01)
                req.write(literalIp.address)
            }
            is Inet6Address -> {
                req.write(0x04)
                req.write(literalIp.address)
            }
            else -> {
                val hostBytes = targetHost.toByteArray(Charsets.US_ASCII)
                req.write(0x03)
                req.write(hostBytes.size)
                req.write(hostBytes)
            }
        }
        req.write((targetPort ushr 8) and 0xFF)
        req.write(targetPort and 0xFF)
        out.write(req.toByteArray())
        out.flush()

        val repVer = inp.readUnsignedByte()
        val rep = inp.readUnsignedByte()
        inp.readUnsignedByte() // RSV
        val atyp = inp.readUnsignedByte()
        if (repVer != 0x05 || rep != 0x00) {
            socket.close()
            throw IOException("SOCKS5 CONNECT failed: reply=$rep")
        }
        when (atyp) {
            0x01 -> inp.skipBytes(4 + 2)
            0x04 -> inp.skipBytes(16 + 2)
            0x03 -> {
                val dLen = inp.readUnsignedByte()
                inp.skipBytes(dLen + 2)
            }
        }
        socket.soTimeout = readTimeoutMs
        return socket
    }

    private fun dialHttpConnect(
        targetHost: String,
        targetPort: Int,
        cfg: OutboundProxySettings,
        useTls: Boolean
    ): Socket {
        val raw = openProtectedTcpSocket(protector, targetIsIpv6 = isIpv6Host(cfg.host))
        raw.connect(InetSocketAddress(cfg.host.trim(), cfg.port), connectTimeoutMs)
        raw.soTimeout = connectTimeoutMs

        val socket = if (useTls) {
            val sf = SSLSocketFactory.getDefault() as SSLSocketFactory
            sf.createSocket(raw, cfg.host.trim(), cfg.port, true)
        } else {
            raw
        }

        val authority = if (targetHost.contains(':') && !targetHost.startsWith("[")) {
            "[$targetHost]:$targetPort"
        } else {
            "$targetHost:$targetPort"
        }
        val sb = StringBuilder()
        sb.append("CONNECT $authority HTTP/1.1\r\n")
        sb.append("Host: $authority\r\n")
        if (cfg.username.isNotEmpty()) {
            val cred = Base64.getEncoder().encodeToString("${cfg.username}:${cfg.password}".toByteArray(Charsets.UTF_8))
            sb.append("Proxy-Authorization: Basic $cred\r\n")
        }
        sb.append("Proxy-Connection: keep-alive\r\n\r\n")
        socket.outputStream.write(sb.toString().toByteArray(Charsets.US_ASCII))
        socket.outputStream.flush()

        val statusLine = readAsciiLine(socket)
        if (!statusLine.contains(" 200")) {
            socket.close()
            throw IOException("HTTP CONNECT failed: $statusLine")
        }
        while (true) {
            val line = readAsciiLine(socket)
            if (line.isEmpty()) break
        }
        socket.soTimeout = readTimeoutMs
        return socket
    }

    private fun readAsciiLine(socket: Socket): String {
        val inp = socket.inputStream
        val buf = ByteArrayOutputStream()
        while (true) {
            val b = inp.read()
            if (b < 0 || b == '\n'.code) break
            if (b != '\r'.code) buf.write(b)
        }
        return buf.toString(Charsets.US_ASCII.name())
    }

    private fun parseLiteralIp(host: String): InetAddress? {
        val clean = host.trim().removePrefix("[").removeSuffix("]")
        val looksIpv4 = clean.matches(Regex("^\\d{1,3}(\\.\\d{1,3}){3}$"))
        val looksIpv6 = clean.contains(':')
        if (!looksIpv4 && !looksIpv6) return null
        return runCatching { InetAddress.getByName(clean) }.getOrNull()
    }
}
