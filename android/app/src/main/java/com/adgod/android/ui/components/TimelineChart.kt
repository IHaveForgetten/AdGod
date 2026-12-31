package com.adgod.android.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.core.model.HourlyPoint
import com.adgod.core.model.OverviewStats

@Composable
fun TimelineChart(
    timeline: List<HourlyPoint>,
    emptyLabel: String,
    modifier: Modifier = Modifier
) {
    if (timeline.isEmpty()) {
        Box(
            modifier = modifier
                .fillMaxWidth()
                .height(160.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(emptyLabel, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        return
    }

    val gridColor = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f)
    val totalColor = AdGodColors.PrimaryGreen
    val blockedColor = AdGodColors.AdsRed
    val maxValue = timeline.maxOf { maxOf(it.totalRequests, it.totalBlocked) }.coerceAtLeast(1L).toFloat()

    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(160.dp)
            .padding(vertical = 8.dp)
    ) {
        val w = size.width
        val h = size.height
        val padBottom = 8.dp.toPx()
        val plotH = h - padBottom
        if (w <= 1f || plotH <= 1f) return@Canvas

        // Horizontal guide lines
        repeat(4) { i ->
            val y = plotH * (i / 3f)
            drawLine(gridColor, Offset(0f, y), Offset(w, y), strokeWidth = 1.dp.toPx())
        }

        val stepX = if (timeline.size <= 1) w else w / (timeline.size - 1).toFloat()

        fun buildLine(values: List<Float>): Path {
            val p = Path()
            values.forEachIndexed { idx, v ->
                val x = idx * stepX
                val y = plotH - (v / maxValue) * plotH
                if (idx == 0) p.moveTo(x, y) else p.lineTo(x, y)
            }
            return p
        }

        val totalVals = timeline.map { it.totalRequests.toFloat() }
        val blockedVals = timeline.map { it.totalBlocked.toFloat() }

        val totalPath = buildLine(totalVals)
        val totalFill = Path().apply {
            addPath(totalPath)
            lineTo((timeline.size - 1) * stepX, plotH)
            lineTo(0f, plotH)
            close()
        }
        drawPath(
            path = totalFill,
            brush = Brush.verticalGradient(listOf(totalColor.copy(alpha = 0.25f), Color.Transparent), 0f, plotH)
        )
        drawPath(
            path = totalPath,
            color = totalColor,
            style = Stroke(width = 2.5.dp.toPx(), cap = StrokeCap.Round)
        )

        val blockedPath = buildLine(blockedVals)
        drawPath(
            path = blockedPath,
            color = blockedColor,
            style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round)
        )
    }
}

@Composable
fun BreakdownBar(
    overview: OverviewStats,
    adsLabel: String,
    trackersLabel: String,
    dnsLabel: String,
    threatsLabel: String,
    modifier: Modifier = Modifier
) {
    val total = overview.totalBlocked.coerceAtLeast(1L).toFloat()
    val segments = listOf(
        Triple(adsLabel, overview.adsBlocked, AdGodColors.AdsRed),
        Triple(trackersLabel, overview.trackersBlocked, AdGodColors.TrackersAmber),
        Triple(dnsLabel, overview.dnsBlocked, AdGodColors.DnsGreen),
        Triple(threatsLabel, overview.threatsBlocked, AdGodColors.ThreatsPurple)
    )
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(12.dp)
                .clip(RoundedCornerShape(99.dp))
                .background(MaterialTheme.colorScheme.surfaceVariant)
        ) {
            if (overview.totalBlocked > 0L) {
                segments.forEach { (_, count, color) ->
                    val frac = count.toFloat() / total
                    if (frac > 0f) {
                        Box(
                            modifier = Modifier
                                .weight(frac)
                                .fillMaxHeight()
                                .background(color)
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            segments.forEach { (label, count, color) ->
                Column(horizontalAlignment = Alignment.Start) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Box(Modifier.size(8.dp).clip(CircleShape).background(color))
                        Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Text(formatCompactCount(count), style = MaterialTheme.typography.labelLarge)
                }
            }
        }
    }
}
