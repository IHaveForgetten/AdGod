package com.adgod.core.net.cert

import com.adgod.core.engine.DomainUtils
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.util.concurrent.ConcurrentHashMap

@Serializable
data class PinnedBypassEntry(
    val host: String,
    val packageName: String = "",
    val failures: Int = 2,
    val addedAtMs: Long = System.currentTimeMillis()
)

class PinnedBypassStore(
    private val file: File
) {
    private val json = Json { prettyPrint = true; ignoreUnknownKeys = true }
    private val entries = ConcurrentHashMap<String, PinnedBypassEntry>()
    private val failureCounts = ConcurrentHashMap<String, Int>()

    init {
        load()
    }

    private fun key(host: String, packageName: String): String =
        "${DomainUtils.normalizeHost(host)}|${packageName.trim()}"

    fun isBypassed(host: String, packageName: String = ""): Boolean {
        val cleanHost = DomainUtils.normalizeHost(host)
        if (cleanHost.isEmpty()) return false
        return entries.containsKey(key(cleanHost, packageName)) || entries.containsKey(key(cleanHost, ""))
    }

    /**
     * Records a TLS handshake failure. Automatically adds to pinned bypass after 2 consecutive failures.
     */
    fun recordHandshakeFailure(host: String, packageName: String = ""): Boolean {
        val cleanHost = DomainUtils.normalizeHost(host)
        if (cleanHost.isEmpty()) return false
        val k = key(cleanHost, packageName)
        val count = (failureCounts[k] ?: 0) + 1
        failureCounts[k] = count
        if (count >= 2) {
            entries[k] = PinnedBypassEntry(host = cleanHost, packageName = packageName.trim(), failures = count)
            save()
            return true
        }
        return false
    }

    fun recordHandshakeSuccess(host: String, packageName: String = "") {
        failureCounts.remove(key(host, packageName))
    }

    fun listAll(): List<PinnedBypassEntry> = entries.values.sortedByDescending { it.addedAtMs }

    fun remove(host: String, packageName: String = "") {
        entries.remove(key(host, packageName))
        failureCounts.remove(key(host, packageName))
        save()
    }

    fun clear() {
        entries.clear()
        failureCounts.clear()
        save()
    }

    private fun load() {
        if (!file.isFile) return
        runCatching {
            val list = json.decodeFromString<List<PinnedBypassEntry>>(file.readText())
            list.forEach { entries[key(it.host, it.packageName)] = it }
        }
    }

    private fun save() {
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(json.encodeToString(entries.values.toList()))
        }
    }
}
