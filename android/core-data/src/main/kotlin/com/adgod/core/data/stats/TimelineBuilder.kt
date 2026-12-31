package com.adgod.core.data.stats

import com.adgod.core.model.HourlyPoint
import com.adgod.core.model.StatRange

/**
 * Builds continuous zero-filled timelines strictly matching PROTOCOL.md Section 5
 * and src-tauri/src/telemetry/sqlite.rs.
 */
object TimelineBuilder {
    fun localDayStart(hourUtc: Long, localOffsetHours: Long): Long =
        Math.floorDiv(hourUtc + localOffsetHours, 24L) * 24L - localOffsetHours

    fun buildContinuousTimeline(
        range: StatRange,
        nowHourUtc: Long,
        localOffsetHours: Long,
        rawPoints: List<HourlyPoint>
    ): List<HourlyPoint> {
        val startKey: Long
        val endKey: Long
        val step: Long
        val useDaily: Boolean

        when (range) {
            StatRange.H24 -> {
                startKey = nowHourUtc - 23L
                endKey = nowHourUtc
                step = 1L
                useDaily = false
            }
            StatRange.D7 -> {
                val end = localDayStart(nowHourUtc, localOffsetHours)
                startKey = end - 6L * 24L
                endKey = end
                step = 24L
                useDaily = true
            }
            StatRange.D30 -> {
                val end = localDayStart(nowHourUtc, localOffsetHours)
                startKey = end - 29L * 24L
                endKey = end
                step = 24L
                useDaily = true
            }
            StatRange.ALL -> {
                val first = rawPoints.firstOrNull() ?: return emptyList()
                val last = rawPoints.last()
                val maxH = maxOf(nowHourUtc, last.bucketHour)
                if (maxH - first.bucketHour > 48L) {
                    startKey = localDayStart(first.bucketHour, localOffsetHours)
                    endKey = localDayStart(maxH, localOffsetHours)
                    step = 24L
                    useDaily = true
                } else {
                    startKey = first.bucketHour
                    endKey = maxH
                    step = 1L
                    useDaily = false
                }
            }
        }

        val buckets = HashMap<Long, HourlyPoint>()
        for (p in rawPoints) {
            val key = if (useDaily) localDayStart(p.bucketHour, localOffsetHours) else p.bucketHour
            val existing = buckets[key]
            buckets[key] = if (existing == null) {
                p.copy(bucketHour = key)
            } else {
                existing.copy(
                    totalRequests = existing.totalRequests + p.totalRequests,
                    adsBlocked = existing.adsBlocked + p.adsBlocked,
                    trackersBlocked = existing.trackersBlocked + p.trackersBlocked,
                    threatsBlocked = existing.threatsBlocked + p.threatsBlocked,
                    dnsBlocked = existing.dnsBlocked + p.dnsBlocked,
                    bytesSaved = existing.bytesSaved + p.bytesSaved
                )
            }
        }

        val finalEnd = rawPoints.lastOrNull()?.let { p ->
            val pk = if (useDaily) localDayStart(p.bucketHour, localOffsetHours) else p.bucketHour
            maxOf(endKey, pk)
        } ?: endKey

        val out = ArrayList<HourlyPoint>()
        var k = startKey
        while (k <= finalEnd) {
            out.add(buckets[k] ?: HourlyPoint(bucketHour = k))
            k += step
        }
        return out
    }
}
