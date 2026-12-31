package com.adgod.core.net.tun

import java.net.InetAddress

object IpProtocols {
    const val TCP = 6
    const val UDP = 17
}

object TcpFlags {
    const val FIN = 0x01
    const val SYN = 0x02
    const val RST = 0x04
    const val PSH = 0x08
    const val ACK = 0x10
}

data class ParsedIpPacket(
    val version: Int,
    val protocol: Int,
    val srcIp: ByteArray,
    val dstIp: ByteArray,
    val headerLength: Int,
    val totalLength: Int,
    val payload: ByteArray
) {
    val srcAddress: String get() = InetAddress.getByAddress(srcIp).hostAddress.orEmpty()
    val dstAddress: String get() = InetAddress.getByAddress(dstIp).hostAddress.orEmpty()
}

data class ParsedUdpSegment(
    val srcPort: Int,
    val dstPort: Int,
    val payload: ByteArray
)

data class ParsedTcpSegment(
    val srcPort: Int,
    val dstPort: Int,
    val seqNum: Long,
    val ackNum: Long,
    val flags: Int,
    val windowSize: Int,
    val headerLength: Int,
    val payload: ByteArray,
    val windowScale: Int? = null
)

object IpPacketCodec {
    private const val IPV6_EXT_HOP_BY_HOP = 0
    private const val IPV6_EXT_ROUTING = 43
    private const val IPV6_EXT_FRAGMENT = 44
    private const val IPV6_EXT_DEST_OPTIONS = 60

    fun parseIp(buf: ByteArray, length: Int = buf.size): ParsedIpPacket? {
        if (length < 20 || length > buf.size) return null
        val version = (buf[0].toInt() and 0xF0) ushr 4
        return when (version) {
            4 -> {
                val ihl = (buf[0].toInt() and 0x0F) * 4
                val declaredTotalLen = u16(buf, 2)
                if (ihl < 20 || declaredTotalLen < ihl || declaredTotalLen > length) return null
                // Skip non-initial IPv4 fragments (offset > 0)
                val fragField = u16(buf, 6)
                val fragOffset = fragField and 0x1FFF
                if (fragOffset != 0) return null
                ParsedIpPacket(
                    version = 4,
                    protocol = buf[9].toInt() and 0xFF,
                    srcIp = buf.copyOfRange(12, 16),
                    dstIp = buf.copyOfRange(16, 20),
                    headerLength = ihl,
                    totalLength = declaredTotalLen,
                    payload = buf.copyOfRange(ihl, declaredTotalLen)
                )
            }
            6 -> {
                if (length < 40) return null
                val payloadLen = u16(buf, 4)
                val totalLen = 40 + payloadLen
                if (totalLen > length) return null

                var nextHeader = buf[6].toInt() and 0xFF
                var offset = 40
                var guard = 0
                while (guard < 8 && nextHeader in setOf(
                        IPV6_EXT_HOP_BY_HOP,
                        IPV6_EXT_ROUTING,
                        IPV6_EXT_FRAGMENT,
                        IPV6_EXT_DEST_OPTIONS
                    )
                ) {
                    guard++
                    if (nextHeader == IPV6_EXT_FRAGMENT) {
                        if (offset + 8 > totalLen) return null
                        val fragOffset = (u16(buf, offset + 2) ushr 3) and 0x1FFF
                        if (fragOffset != 0) return null
                        nextHeader = buf[offset].toInt() and 0xFF
                        offset += 8
                    } else {
                        if (offset + 2 > totalLen) return null
                        val extLen = ((buf[offset + 1].toInt() and 0xFF) + 1) * 8
                        if (offset + extLen > totalLen) return null
                        nextHeader = buf[offset].toInt() and 0xFF
                        offset += extLen
                    }
                }

                ParsedIpPacket(
                    version = 6,
                    protocol = nextHeader,
                    srcIp = buf.copyOfRange(8, 24),
                    dstIp = buf.copyOfRange(24, 40),
                    headerLength = offset,
                    totalLength = totalLen,
                    payload = buf.copyOfRange(offset, totalLen)
                )
            }
            else -> null
        }
    }

    fun parseUdp(payload: ByteArray): ParsedUdpSegment? {
        if (payload.size < 8) return null
        val udpLen = u16(payload, 4)
        if (udpLen < 8 || udpLen > payload.size) return null
        return ParsedUdpSegment(
            srcPort = u16(payload, 0),
            dstPort = u16(payload, 2),
            payload = payload.copyOfRange(8, udpLen)
        )
    }

    fun parseTcp(payload: ByteArray): ParsedTcpSegment? {
        if (payload.size < 20) return null
        val dataOffset = ((payload[12].toInt() and 0xF0) ushr 4) * 4
        if (dataOffset < 20 || payload.size < dataOffset) return null
        val flags = payload[13].toInt() and 0xFF
        val windowScale = if ((flags and TcpFlags.SYN) != 0 && dataOffset > 20) {
            parseTcpWindowScale(payload, dataOffset)
        } else {
            null
        }
        return ParsedTcpSegment(
            srcPort = u16(payload, 0),
            dstPort = u16(payload, 2),
            seqNum = u32(payload, 4),
            ackNum = u32(payload, 8),
            flags = flags,
            windowSize = u16(payload, 14),
            headerLength = dataOffset,
            payload = payload.copyOfRange(dataOffset, payload.size),
            windowScale = windowScale
        )
    }

    private fun parseTcpWindowScale(tcp: ByteArray, dataOffset: Int): Int? {
        var i = 20
        while (i < dataOffset) {
            val kind = tcp[i].toInt() and 0xFF
            if (kind == 0) break // EOL
            if (kind == 1) { // NOP
                i++
                continue
            }
            if (i + 1 >= dataOffset) break
            val len = tcp[i + 1].toInt() and 0xFF
            if (len < 2 || i + len > dataOffset) break
            if (kind == 3 && len == 3) {
                return (tcp[i + 2].toInt() and 0xFF).coerceAtMost(14)
            }
            i += len
        }
        return null
    }

    fun buildUdpPacket(
        version: Int,
        srcIp: ByteArray,
        dstIp: ByteArray,
        srcPort: Int,
        dstPort: Int,
        data: ByteArray
    ): ByteArray {
        val udpLen = 8 + data.size
        val udp = ByteArray(udpLen)
        writeU16(udp, 0, srcPort)
        writeU16(udp, 2, dstPort)
        writeU16(udp, 4, udpLen)
        System.arraycopy(data, 0, udp, 8, data.size)

        val sum = computeL4Checksum(version, srcIp, dstIp, IpProtocols.UDP, udp)
        writeU16(udp, 6, if (sum == 0) 0xFFFF else sum)
        return wrapIp(version, srcIp, dstIp, IpProtocols.UDP, udp)
    }

    fun buildTcpPacket(
        version: Int,
        srcIp: ByteArray,
        dstIp: ByteArray,
        srcPort: Int,
        dstPort: Int,
        seqNum: Long,
        ackNum: Long,
        flags: Int,
        windowSize: Int = 65535,
        data: ByteArray = ByteArray(0),
        options: ByteArray = ByteArray(0)
    ): ByteArray {
        val paddedOptLen = if (options.isEmpty()) 0 else ((options.size + 3) / 4) * 4
        val headerLen = 20 + paddedOptLen
        require(headerLen in 20..60) { "Invalid TCP header length: $headerLen" }
        val tcpLen = headerLen + data.size
        val tcp = ByteArray(tcpLen)
        writeU16(tcp, 0, srcPort)
        writeU16(tcp, 2, dstPort)
        writeU32(tcp, 4, seqNum)
        writeU32(tcp, 8, ackNum)
        tcp[12] = (((headerLen / 4) shl 4) and 0xF0).toByte()
        tcp[13] = (flags and 0xFF).toByte()
        writeU16(tcp, 14, windowSize.coerceIn(0, 65535))
        if (options.isNotEmpty()) System.arraycopy(options, 0, tcp, 20, options.size)
        if (data.isNotEmpty()) System.arraycopy(data, 0, tcp, headerLen, data.size)

        val sum = computeL4Checksum(version, srcIp, dstIp, IpProtocols.TCP, tcp)
        writeU16(tcp, 16, sum)
        return wrapIp(version, srcIp, dstIp, IpProtocols.TCP, tcp)
    }

    private fun wrapIp(version: Int, srcIp: ByteArray, dstIp: ByteArray, protocol: Int, l4: ByteArray): ByteArray =
        if (version == 4) {
            val totalLen = 20 + l4.size
            val out = ByteArray(totalLen)
            out[0] = 0x45.toByte()
            writeU16(out, 2, totalLen)
            out[8] = 64.toByte() // TTL
            out[9] = protocol.toByte()
            System.arraycopy(srcIp, 0, out, 12, 4)
            System.arraycopy(dstIp, 0, out, 16, 4)
            writeU16(out, 10, internetChecksum(out, 0, 20))
            System.arraycopy(l4, 0, out, 20, l4.size)
            out
        } else {
            val out = ByteArray(40 + l4.size)
            out[0] = 0x60.toByte()
            writeU16(out, 4, l4.size)
            out[6] = protocol.toByte()
            out[7] = 64.toByte() // Hop Limit
            System.arraycopy(srcIp, 0, out, 8, 16)
            System.arraycopy(dstIp, 0, out, 24, 16)
            System.arraycopy(l4, 0, out, 40, l4.size)
            out
        }

    fun computeL4Checksum(version: Int, srcIp: ByteArray, dstIp: ByteArray, protocol: Int, segment: ByteArray): Int {
        var sum = 0L
        var i = 0
        while (i + 1 < srcIp.size) {
            sum += u16(srcIp, i).toLong()
            i += 2
        }
        i = 0
        while (i + 1 < dstIp.size) {
            sum += u16(dstIp, i).toLong()
            i += 2
        }
        val segLen = segment.size.toLong()
        if (version == 6) {
            // RFC 8200 pseudo-header: 32-bit upper-layer packet length + 24-bit zero + 8-bit next header
            sum += (segLen ushr 16) and 0xFFFFL
            sum += segLen and 0xFFFFL
            sum += (protocol and 0xFF).toLong()
        } else {
            sum += (protocol and 0xFF).toLong()
            sum += segLen and 0xFFFFL
        }
        sum += sumWords(segment, 0, segment.size)
        return foldChecksum(sum)
    }

    fun internetChecksum(buf: ByteArray, offset: Int, length: Int): Int =
        foldChecksum(sumWords(buf, offset, length))

    private fun sumWords(buf: ByteArray, offset: Int, length: Int): Long {
        var sum = 0L
        var i = offset
        val end = offset + length
        while (i + 1 < end) {
            sum += u16(buf, i).toLong()
            i += 2
        }
        if (i < end) {
            sum += ((buf[i].toInt() and 0xFF) shl 8).toLong()
        }
        return sum
    }

    private fun foldChecksum(initial: Long): Int {
        var sum = initial
        while ((sum ushr 16) != 0L) {
            sum = (sum and 0xFFFFL) + (sum ushr 16)
        }
        return (sum.inv() and 0xFFFFL).toInt()
    }

    private fun u16(buf: ByteArray, offset: Int): Int =
        ((buf[offset].toInt() and 0xFF) shl 8) or (buf[offset + 1].toInt() and 0xFF)

    private fun u32(buf: ByteArray, offset: Int): Long =
        ((buf[offset].toLong() and 0xFF) shl 24) or
            ((buf[offset + 1].toLong() and 0xFF) shl 16) or
            ((buf[offset + 2].toLong() and 0xFF) shl 8) or
            (buf[offset + 3].toLong() and 0xFF)

    private fun writeU16(buf: ByteArray, offset: Int, value: Int) {
        buf[offset] = ((value ushr 8) and 0xFF).toByte()
        buf[offset + 1] = (value and 0xFF).toByte()
    }

    private fun writeU32(buf: ByteArray, offset: Int, value: Long) {
        buf[offset] = ((value ushr 24) and 0xFF).toByte()
        buf[offset + 1] = ((value ushr 16) and 0xFF).toByte()
        buf[offset + 2] = ((value ushr 8) and 0xFF).toByte()
        buf[offset + 3] = (value and 0xFF).toByte()
    }
}
