package com.adgod.core.net.proxy

/**
 * Direct port of peek_tls_sni from src-tauri/src/proxy/mitm.rs.
 * Extracts TLS ClientHello SNI hostname from raw record bytes (TLS 1.0–1.3).
 */
object TlsSniParser {
    fun peekSni(buf: ByteArray, length: Int = buf.size): String? {
        if (length < 9 || (buf[0].toInt() and 0xFF) != 0x16 || (buf[1].toInt() and 0xFF) != 0x03) {
            return null
        }
        val recordLen = ((buf[3].toInt() and 0xFF) shl 8) or (buf[4].toInt() and 0xFF)
        val end = minOf(5 + recordLen, length)
        if (end <= 5) return null
        var pos = 5
        // Handshake type 0x01 = ClientHello
        if (end - pos < 38 || (buf[pos].toInt() and 0xFF) != 0x01) return null
        pos += 4 + 2 + 32 // header(4) + version(2) + random(32)
        if (pos >= end) return null

        val sessionIdLen = buf[pos].toInt() and 0xFF
        pos += 1 + sessionIdLen
        if (pos + 2 > end) return null

        val cipherSuitesLen = u16(buf, pos)
        pos += 2 + cipherSuitesLen
        if (pos + 1 > end) return null

        val compLen = buf[pos].toInt() and 0xFF
        pos += 1 + compLen
        if (pos + 2 > end) return null

        val extTotalLen = u16(buf, pos)
        pos += 2
        val extEnd = minOf(pos + extTotalLen, end)
        while (pos + 4 <= extEnd) {
            val extType = u16(buf, pos)
            val extLen = u16(buf, pos + 2)
            pos += 4
            if (pos + extLen > extEnd) break
            if (extType == 0x0000 && extLen >= 5) {
                val listLen = u16(buf, pos)
                var sPos = pos + 2
                val sEnd = minOf(sPos + listLen, pos + extLen)
                while (sPos + 3 <= sEnd) {
                    val nameType = buf[sPos].toInt() and 0xFF
                    val nameLen = u16(buf, sPos + 1)
                    sPos += 3
                    if (sPos + nameLen > sEnd) break
                    if (nameType == 0) {
                        return String(buf, sPos, nameLen, Charsets.US_ASCII)
                    }
                    sPos += nameLen
                }
            }
            pos += extLen
        }
        return null
    }

    private fun u16(buf: ByteArray, offset: Int): Int =
        ((buf[offset].toInt() and 0xFF) shl 8) or (buf[offset + 1].toInt() and 0xFF)
}
