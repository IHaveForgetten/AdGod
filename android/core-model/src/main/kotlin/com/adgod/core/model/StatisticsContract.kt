package com.adgod.core.model

import kotlinx.serialization.Serializable

enum class StatKind {
    ALLOWED,
    AD_BLOCKED,
    TRACKER_BLOCKED,
    THREAT_BLOCKED,
    DNS_BLOCKED
}

enum class StatRange(val wireValue: String) {
    H24("24h"),
    D7("7d"),
    D30("30d"),
    ALL("all");

    companion object {
        fun fromWire(value: String): StatRange =
            entries.firstOrNull { it.wireValue == value } ?: H24
    }
}

@Serializable
data class HourlyPoint(
    val bucketHour: Long,
    val totalRequests: Long = 0,
    val adsBlocked: Long = 0,
    val trackersBlocked: Long = 0,
    val threatsBlocked: Long = 0,
    val dnsBlocked: Long = 0,
    val bytesSaved: Long = 0
) {
    val totalBlocked: Long
        get() = adsBlocked + trackersBlocked + threatsBlocked + dnsBlocked
}

@Serializable
data class CompanyStatRow(
    val company: String,
    val category: String,
    val totalRequests: Long,
    val blockedRequests: Long,
    val bytesSaved: Long
)

@Serializable
data class AppStatRow(
    val appName: String,
    val appPath: String,
    val totalRequests: Long,
    val blockedRequests: Long,
    val bytesSaved: Long
)

@Serializable
data class DomainStatRow(
    val domain: String,
    val totalRequests: Long,
    val blockedRequests: Long,
    val bytesSaved: Long
)

@Serializable
data class OverviewStats(
    val totalRequests: Long = 0,
    val adsBlocked: Long = 0,
    val trackersBlocked: Long = 0,
    val threatsBlocked: Long = 0,
    val dnsBlocked: Long = 0,
    val bytesSaved: Long = 0,
    val timeline: List<HourlyPoint> = emptyList()
) {
    val totalBlocked: Long
        get() = adsBlocked + trackersBlocked + threatsBlocked + dnsBlocked

    val blockRatePercent: Double
        get() = if (totalRequests <= 0L) {
            0.0
        } else {
            ((totalBlocked.toDouble() / totalRequests.toDouble()) * 100.0).coerceIn(0.0, 100.0)
        }
}

@Serializable
data class StatisticsBundle(
    val range: String = StatRange.H24.wireValue,
    val overview: OverviewStats = OverviewStats(),
    val companies: List<CompanyStatRow> = emptyList(),
    val apps: List<AppStatRow> = emptyList(),
    val domains: List<DomainStatRow> = emptyList()
)
