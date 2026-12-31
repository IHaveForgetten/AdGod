package com.adgod.core.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.util.UUID

@Serializable
enum class LogStatus {
    @SerialName("allowed")
    ALLOWED,

    @SerialName("blocked")
    BLOCKED,

    @SerialName("modified")
    MODIFIED,

    @SerialName("bypassed")
    BYPASSED,

    @SerialName("threat")
    THREAT
}

@Serializable
data class FilterLogEvent(
    val id: String = UUID.randomUUID().toString(),
    val timestampMs: Long = System.currentTimeMillis(),
    val protocol: String,
    val method: String,
    val url: String,
    val domain: String,
    val requestType: String = "other",
    val status: LogStatus,
    val statusCode: Int? = null,
    val appName: String = "Unknown App",
    val packageName: String = "",
    val company: String = "Other / Direct",
    val category: String = "General",
    val rule: String? = null,
    val filterList: String? = null,
    val stealthActions: List<String> = emptyList(),
    val bytesSaved: Long = 0L,
    val durationMs: Long = 0L,
    val requestHeaders: List<Pair<String, String>> = emptyList(),
    val responseHeaders: List<Pair<String, String>> = emptyList()
)
