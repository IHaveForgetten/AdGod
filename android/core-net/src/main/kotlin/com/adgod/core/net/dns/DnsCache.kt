package com.adgod.core.net.dns

class DnsCache(
    private val maxSize: Int = 4096,
    private val clockMs: () -> Long = { System.currentTimeMillis() }
) {
    private data class CacheKey(val qname: String, val qtype: Int)
    private data class CacheEntry(val response: ByteArray, val expiresAtMs: Long)

    private val lock = Any()
    private val lru = object : LinkedHashMap<CacheKey, CacheEntry>(256, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<CacheKey, CacheEntry>?): Boolean =
            size > maxSize.coerceAtLeast(64)
    }

    @Volatile
    var hits: Long = 0
        private set

    @Volatile
    var misses: Long = 0
        private set

    fun get(qname: String, qtype: Int, txId: Int): ByteArray? = synchronized(lock) {
        val key = CacheKey(qname.lowercase().trimEnd('.'), qtype)
        val entry = lru[key]
        if (entry == null) {
            misses++
            return null
        }
        if (entry.expiresAtMs <= clockMs()) {
            lru.remove(key)
            misses++
            return null
        }
        hits++
        DnsMessageCodec.rewriteTransactionId(entry.response, txId)
    }

    fun put(qname: String, qtype: Int, response: ByteArray, ttlSeconds: Long) = synchronized(lock) {
        val clampedTtl = ttlSeconds.coerceIn(5L, 86_400L)
        val key = CacheKey(qname.lowercase().trimEnd('.'), qtype)
        lru[key] = CacheEntry(response.copyOf(), clockMs() + clampedTtl * 1000L)
    }

    fun size(): Int = synchronized(lock) { lru.size }

    fun clear() = synchronized(lock) {
        lru.clear()
        hits = 0
        misses = 0
    }
}
