package com.adgod.core.net.dns

import com.adgod.core.model.DnsBlockingMode
import java.io.ByteArrayOutputStream
import java.net.InetAddress

data class DnsQuestion(
    val transactionId: Int,
    val qname: String,
    val qtype: Int,
    val qclass: Int,
    val questionEndOffset: Int
)

data class DnsParsedResponse(
    val transactionId: Int,
    val rcode: Int,
    val answerCount: Int,
    val minTtlSeconds: Long,
    val answers: List<String>
)

object DnsMessageCodec {
    const val TYPE_A = 1
    const val TYPE_AAAA = 28
    const val TYPE_CNAME = 5
    const val TYPE_HTTPS = 65
    const val CLASS_IN = 1
    const val RCODE_NOERROR = 0
    const val RCODE_NXDOMAIN = 3

    fun parseQuestion(packet: ByteArray): DnsQuestion? {
        if (packet.size < 17) return null
        val txId = readU16(packet, 0)
        val qdCount = readU16(packet, 4)
        if (qdCount < 1) return null
        val (name, nextOffset) = readDomainName(packet, 12) ?: return null
        if (nextOffset + 4 > packet.size) return null
        val qtype = readU16(packet, nextOffset)
        val qclass = readU16(packet, nextOffset + 2)
        return DnsQuestion(
            transactionId = txId,
            qname = name.lowercase().trimEnd('.'),
            qtype = qtype,
            qclass = qclass,
            questionEndOffset = nextOffset + 4
        )
    }

    fun parseResponse(packet: ByteArray): DnsParsedResponse? {
        if (packet.size < 12) return null
        val txId = readU16(packet, 0)
        val flags = readU16(packet, 2)
        val rcode = flags and 0x0F
        val qdCount = readU16(packet, 4)
        val anCount = readU16(packet, 6)

        var offset = 12
        repeat(qdCount) {
            val (_, next) = readDomainName(packet, offset) ?: return null
            offset = next + 4
            if (offset > packet.size) return null
        }

        var minTtl = Long.MAX_VALUE
        val answers = ArrayList<String>()
        repeat(anCount) {
            val (_, next) = readDomainName(packet, offset) ?: return@repeat
            if (next + 10 > packet.size) return@repeat
            val rtype = readU16(packet, next)
            val ttl = readU32(packet, next + 4)
            val rdLen = readU16(packet, next + 8)
            val rdStart = next + 10
            if (rdStart + rdLen > packet.size) return@repeat
            if (ttl in 1 until minTtl) minTtl = ttl
            when (rtype) {
                TYPE_A -> if (rdLen == 4) {
                    runCatching { InetAddress.getByAddress(packet.copyOfRange(rdStart, rdStart + 4)).hostAddress }
                        .getOrNull()?.let(answers::add)
                }
                TYPE_AAAA -> if (rdLen == 16) {
                    runCatching { InetAddress.getByAddress(packet.copyOfRange(rdStart, rdStart + 16)).hostAddress }
                        .getOrNull()?.let(answers::add)
                }
                TYPE_CNAME -> readDomainName(packet, rdStart)?.first?.let(answers::add)
            }
            offset = rdStart + rdLen
        }

        return DnsParsedResponse(
            transactionId = txId,
            rcode = rcode,
            answerCount = anCount,
            minTtlSeconds = if (minTtl == Long.MAX_VALUE) 60L else minTtl,
            answers = answers
        )
    }

    fun buildQuery(domain: String, qtype: Int = TYPE_A, txId: Int = (System.nanoTime() and 0xFFFF).toInt()): ByteArray {
        val out = ByteArrayOutputStream(64)
        writeU16(out, txId)
        writeU16(out, 0x0100) // RD = 1
        writeU16(out, 1) // QDCOUNT
        writeU16(out, 0) // ANCOUNT
        writeU16(out, 0) // NSCOUNT
        writeU16(out, 0) // ARCOUNT
        for (label in domain.trim().trimEnd('.').split('.')) {
            if (label.isEmpty()) continue
            val bytes = label.toByteArray(Charsets.US_ASCII)
            out.write(bytes.size and 0x3F)
            out.write(bytes)
        }
        out.write(0)
        writeU16(out, qtype)
        writeU16(out, CLASS_IN)
        return out.toByteArray()
    }

    fun buildBlockedResponse(query: ByteArray, mode: DnsBlockingMode, ttlSeconds: Long = 60L): ByteArray {
        val q = parseQuestion(query) ?: return buildMinimalError(query, RCODE_NXDOMAIN)
        val out = ByteArrayOutputStream(query.size + 32)
        val flags = when (mode) {
            DnsBlockingMode.NXDOMAIN -> 0x8183 // QR=1, RD=1, RA=1, RCODE=3
            DnsBlockingMode.ZERO_IP -> 0x8180 // QR=1, RD=1, RA=1, RCODE=0
        }
        val includeZeroRecord = mode == DnsBlockingMode.ZERO_IP && (q.qtype == TYPE_A || q.qtype == TYPE_AAAA)

        writeU16(out, q.transactionId)
        writeU16(out, flags)
        writeU16(out, 1) // QDCOUNT
        writeU16(out, if (includeZeroRecord) 1 else 0) // ANCOUNT
        writeU16(out, 0) // NSCOUNT
        writeU16(out, 0) // ARCOUNT
        out.write(query, 12, q.questionEndOffset - 12)

        if (includeZeroRecord) {
            out.write(0xC0)
            out.write(0x0C) // pointer to question QNAME at offset 12
            writeU16(out, q.qtype)
            writeU16(out, CLASS_IN)
            writeU32(out, ttlSeconds)
            if (q.qtype == TYPE_A) {
                writeU16(out, 4)
                out.write(byteArrayOf(0, 0, 0, 0))
            } else {
                writeU16(out, 16)
                out.write(ByteArray(16))
            }
        }
        return out.toByteArray()
    }

    fun buildServFailResponse(query: ByteArray): ByteArray = buildMinimalError(query, 2)

    fun rewriteTransactionId(response: ByteArray, txId: Int): ByteArray {
        if (response.size < 2) return response
        val copy = response.copyOf()
        copy[0] = ((txId ushr 8) and 0xFF).toByte()
        copy[1] = (txId and 0xFF).toByte()
        return copy
    }

    private fun buildMinimalError(query: ByteArray, rcode: Int): ByteArray {
        if (query.size < 12) return ByteArray(0)
        val q = parseQuestion(query)
        val len = q?.questionEndOffset ?: 12
        val copy = query.copyOf(len)
        val flags = 0x8180 or (rcode and 0x0F)
        copy[2] = ((flags ushr 8) and 0xFF).toByte()
        copy[3] = (flags and 0xFF).toByte()
        copy[6] = 0; copy[7] = 0
        copy[8] = 0; copy[9] = 0
        copy[10] = 0; copy[11] = 0
        return copy
    }

    private fun readDomainName(packet: ByteArray, startOffset: Int): Pair<String, Int>? {
        val labels = ArrayList<String>()
        var offset = startOffset
        var jumped = false
        var returnOffset = -1
        var guard = 0

        while (offset < packet.size && guard < 64) {
            guard++
            val len = packet[offset].toInt() and 0xFF
            if (len == 0) {
                if (!jumped) returnOffset = offset + 1
                break
            }
            if ((len and 0xC0) == 0xC0) {
                if (offset + 1 >= packet.size) return null
                val ptr = ((len and 0x3F) shl 8) or (packet[offset + 1].toInt() and 0xFF)
                if (!jumped) returnOffset = offset + 2
                offset = ptr
                jumped = true
            } else {
                val end = offset + 1 + len
                if (end > packet.size) return null
                labels.add(String(packet, offset + 1, len, Charsets.US_ASCII))
                offset = end
            }
        }
        if (returnOffset < 0) return null
        return labels.joinToString(".") to returnOffset
    }

    private fun readU16(buf: ByteArray, offset: Int): Int =
        ((buf[offset].toInt() and 0xFF) shl 8) or (buf[offset + 1].toInt() and 0xFF)

    private fun readU32(buf: ByteArray, offset: Int): Long =
        ((buf[offset].toLong() and 0xFF) shl 24) or
            ((buf[offset + 1].toLong() and 0xFF) shl 16) or
            ((buf[offset + 2].toLong() and 0xFF) shl 8) or
            (buf[offset + 3].toLong() and 0xFF)

    private fun writeU16(out: ByteArrayOutputStream, value: Int) {
        out.write((value ushr 8) and 0xFF)
        out.write(value and 0xFF)
    }

    private fun writeU32(out: ByteArrayOutputStream, value: Long) {
        out.write(((value ushr 24) and 0xFF).toInt())
        out.write(((value ushr 16) and 0xFF).toInt())
        out.write(((value ushr 8) and 0xFF).toInt())
        out.write((value and 0xFF).toInt())
    }
}
