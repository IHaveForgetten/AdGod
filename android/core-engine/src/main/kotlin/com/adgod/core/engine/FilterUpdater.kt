package com.adgod.core.engine

import com.adgod.core.model.DnsFilterList
import com.adgod.core.model.FilterSubscription
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.time.Instant
import java.util.concurrent.TimeUnit

data class FilterUpdateResult(
    val id: String,
    val success: Boolean,
    val ruleCount: Int = 0,
    val updatedAt: String? = null,
    val error: String? = null
)

class FilterUpdater(
    private val cacheDir: File,
    private val clientProvider: () -> OkHttpClient = {
        OkHttpClient.Builder()
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(25, TimeUnit.SECONDS)
            .followRedirects(true)
            .build()
    }
) {
    init {
        if (!cacheDir.exists()) cacheDir.mkdirs()
    }

    fun filterCacheFile(id: String): File = File(cacheDir, "filter_${sanitize(id)}.txt")
    fun dnsCacheFile(id: String): File = File(cacheDir, "dns_${sanitize(id)}.txt")
    fun threatCacheFile(): File = File(cacheDir, "threats_remote.txt")

    fun readCachedFilter(id: String): String? = filterCacheFile(id).takeIf { it.isFile }?.readText()
    fun readCachedDnsFilter(id: String): String? = dnsCacheFile(id).takeIf { it.isFile }?.readText()
    fun readCachedThreats(): String? = threatCacheFile().takeIf { it.isFile }?.readText()

    suspend fun updateSubscription(sub: FilterSubscription): FilterUpdateResult = withContext(Dispatchers.IO) {
        if (sub.builtin || sub.url.startsWith("builtin://")) {
            return@withContext FilterUpdateResult(id = sub.id, success = true, ruleCount = sub.ruleCount, updatedAt = "builtin")
        }
        downloadAndSave(sub.id, sub.url, filterCacheFile(sub.id))
    }

    suspend fun updateDnsFilter(list: DnsFilterList): FilterUpdateResult = withContext(Dispatchers.IO) {
        if (list.builtin || list.url.startsWith("builtin://")) {
            return@withContext FilterUpdateResult(id = list.id, success = true, ruleCount = list.ruleCount, updatedAt = "builtin")
        }
        downloadAndSave(list.id, list.url, dnsCacheFile(list.id))
    }

    suspend fun updateThreatList(url: String): FilterUpdateResult = withContext(Dispatchers.IO) {
        downloadAndSave("threat-list", url, threatCacheFile())
    }

    private fun downloadAndSave(id: String, url: String, target: File): FilterUpdateResult = runCatching {
        val req = Request.Builder()
            .url(url)
            .header("User-Agent", "AdGod-Android/1.0.1")
            .build()
        clientProvider().newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) error("HTTP ${resp.code}")
            val body = resp.body?.string().orEmpty()
            if (body.isBlank()) error("Empty filter response")
            val tmp = File(target.parentFile, "${target.name}.tmp")
            tmp.writeText(body)
            if (!tmp.renameTo(target)) {
                target.writeText(body)
                tmp.delete()
            }
            val rules = body.lineSequence().count { line ->
                val t = line.trim()
                t.isNotEmpty() && !t.startsWith('!') && !t.startsWith('#') && !t.startsWith('[')
            }
            FilterUpdateResult(
                id = id,
                success = true,
                ruleCount = rules,
                updatedAt = Instant.now().toString()
            )
        }
    }.getOrElse { err ->
        FilterUpdateResult(id = id, success = false, error = err.message ?: err.javaClass.simpleName)
    }

    private fun sanitize(id: String): String = id.replace(Regex("[^a-zA-Z0-9._-]"), "_")
}
