package com.adgod.android.ui.stats

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ReceiptLong
import androidx.compose.material.icons.outlined.DeleteSweep
import androidx.compose.material.icons.outlined.PieChart
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.TabRowDefaults.tabIndicatorOffset
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodListRow
import com.adgod.android.ui.components.AdGodScreenHeader
import com.adgod.android.ui.components.TimelineChart
import com.adgod.android.ui.components.formatBytes
import com.adgod.android.ui.components.formatCompactCount
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.CompanyStatRow
import com.adgod.core.model.HourlyPoint
import com.adgod.core.model.OverviewStats
import com.adgod.core.model.StatRange
import com.adgod.core.model.StatisticsBundle
import java.util.Locale

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StatisticsScreen(
    bundle: StatisticsBundle,
    selectedRange: StatRange,
    onSelectRange: (StatRange) -> Unit,
    onClearStats: () -> Unit,
    onOpenFilteringLog: () -> Unit
) {
    val s = appStrings()
    var leaderTab by remember { mutableIntStateOf(0) }
    var confirmClear by remember { mutableStateOf(false) }
    val ov = bundle.overview

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        item {
            AdGodScreenHeader(
                title = s.navStats,
                iconContent = {
                    Icon(
                        imageVector = Icons.Outlined.PieChart,
                        contentDescription = null,
                        tint = AdGodColors.PrimaryGreen,
                        modifier = Modifier.size(34.dp)
                    )
                },
                actions = {
                    IconButton(onClick = onOpenFilteringLog) {
                        Icon(
                            Icons.AutoMirrored.Outlined.ReceiptLong,
                            contentDescription = s.filteringLog,
                            tint = AdGodColors.PrimaryGreen
                        )
                    }
                    IconButton(onClick = { confirmClear = true }) {
                        Icon(
                            Icons.Outlined.DeleteSweep,
                            contentDescription = s.clear,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            )
        }

        // Centered time range selector
        item {
            Box(
                modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                contentAlignment = Alignment.Center
            ) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    StatRange.entries.forEach { range ->
                        val label = when (range) {
                            StatRange.H24 -> "24h"
                            StatRange.D7 -> "7d"
                            StatRange.D30 -> "30d"
                            StatRange.ALL -> if (s.isZh) "全部" else "All"
                        }
                        FilterChip(
                            selected = selectedRange == range,
                            onClick = { onSelectRange(range) },
                            label = { Text(label) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = AdGodColors.PrimaryGreenSoft,
                                selectedLabelColor = AdGodColors.PrimaryGreen
                            ),
                            border = null
                        )
                    }
                }
            }
        }

        // Official-style "Requests" 3-column summary + horizontal segmented bar + Filtering log row
        item {
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = if (s.isZh) "请求统计" else "Requests",
                        style = MaterialTheme.typography.titleLarge,
                        color = MaterialTheme.colorScheme.onSurface
                    )
                    Text(
                        text = String.format(Locale.US, "%s %.1f%%", s.blockRate, ov.blockRatePercent),
                        style = MaterialTheme.typography.labelLarge,
                        color = AdGodColors.PrimaryGreen
                    )
                }
                Spacer(Modifier.height(14.dp))
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    HeroStatColumn(
                        value = formatCompactCount(ov.adsBlocked),
                        label = s.adsBlocked,
                        color = AdGodColors.AdsRed,
                        modifier = Modifier.weight(1f)
                    )
                    HeroStatColumn(
                        value = formatCompactCount(ov.trackersBlocked),
                        label = s.trackersBlocked,
                        color = AdGodColors.TrackersAmber,
                        modifier = Modifier.weight(1f)
                    )
                    HeroStatColumn(
                        value = formatCompactCount(ov.totalRequests),
                        label = s.totalRequests,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f)
                    )
                }
                Spacer(Modifier.height(14.dp))
                SegmentedProgressBar(
                    segments = listOf(
                        ov.adsBlocked to AdGodColors.AdsRed,
                        ov.trackersBlocked to AdGodColors.TrackersAmber
                    ),
                    total = ov.totalRequests.coerceAtLeast(ov.totalBlocked).coerceAtLeast(1L)
                )
            }
            AdGodListRow(
                icon = Icons.AutoMirrored.Outlined.ReceiptLong,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.filteringLog,
                showChevron = true,
                onClick = onOpenFilteringLog
            )
        }

        // Official-style "Data usage & DNS" 3-column summary + chart
        item {
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 18.dp)) {
                Text(
                    text = if (s.isZh) "流量与 DNS 统计" else "Data usage & DNS",
                    style = MaterialTheme.typography.titleLarge,
                    color = MaterialTheme.colorScheme.onSurface
                )
                Spacer(Modifier.height(14.dp))
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    HeroStatColumn(
                        value = formatBytes(ov.bytesSaved),
                        label = s.dataSaved,
                        color = AdGodColors.PrimaryGreen,
                        modifier = Modifier.weight(1f)
                    )
                    HeroStatColumn(
                        value = formatCompactCount(ov.dnsBlocked),
                        label = s.dnsBlocked,
                        color = AdGodColors.PrimaryGreenDark,
                        modifier = Modifier.weight(1f)
                    )
                    HeroStatColumn(
                        value = formatCompactCount(ov.threatsBlocked),
                        label = s.threatsBlocked,
                        color = AdGodColors.ThreatsPurple,
                        modifier = Modifier.weight(1f)
                    )
                }
                Spacer(Modifier.height(14.dp))
                SegmentedProgressBar(
                    segments = listOf(
                        ov.dnsBlocked to AdGodColors.DnsGreen,
                        ov.threatsBlocked to AdGodColors.ThreatsPurple
                    ),
                    total = ov.totalBlocked.coerceAtLeast(1L)
                )
                Spacer(Modifier.height(16.dp))
                TimelineChart(bundle.overview.timeline, emptyLabel = s.noData)
            }
            AdGodHairlineDivider()
        }

        // Ranked leaderboard tabs: Companies | Apps | Domains
        item {
            TabRow(
                selectedTabIndex = leaderTab,
                containerColor = MaterialTheme.colorScheme.background,
                contentColor = AdGodColors.PrimaryGreen,
                indicator = { positions ->
                    if (leaderTab < positions.size) {
                        TabRowDefaults.SecondaryIndicator(
                            modifier = Modifier.tabIndicatorOffset(positions[leaderTab]),
                            color = AdGodColors.PrimaryGreen,
                            height = 2.5.dp
                        )
                    }
                },
                divider = { AdGodHairlineDivider() }
            ) {
                listOf(s.companies, s.apps, s.domains).forEachIndexed { idx, label ->
                    Tab(
                        selected = leaderTab == idx,
                        onClick = { leaderTab = idx },
                        selectedContentColor = AdGodColors.PrimaryGreen,
                        unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                        text = { Text(label) }
                    )
                }
            }
        }

        when (leaderTab) {
            0 -> {
                if (bundle.companies.isEmpty()) item { EmptyHint(s.noData) }
                val maxReq = bundle.companies.maxOfOrNull { it.totalRequests }?.coerceAtLeast(1L) ?: 1L
                itemsIndexed(
                    items = bundle.companies,
                    key = { idx, row -> "co:${row.company}#$idx" }
                ) { idx, row ->
                    LeaderRow(
                        title = row.company,
                        subtitle = row.category,
                        countLabel = "${row.blockedRequests} / ${row.totalRequests}",
                        progress = row.totalRequests.toFloat() / maxReq.toFloat(),
                        showDivider = idx < bundle.companies.lastIndex
                    )
                }
            }
            1 -> {
                if (bundle.apps.isEmpty()) item { EmptyHint(s.noData) }
                val maxReq = bundle.apps.maxOfOrNull { it.totalRequests }?.coerceAtLeast(1L) ?: 1L
                itemsIndexed(
                    items = bundle.apps,
                    key = { idx, row -> "app:${row.appName}:${row.appPath}#$idx" }
                ) { idx, row ->
                    LeaderRow(
                        title = row.appName,
                        subtitle = row.appPath,
                        countLabel = "${row.blockedRequests} / ${row.totalRequests}",
                        progress = row.totalRequests.toFloat() / maxReq.toFloat(),
                        showDivider = idx < bundle.apps.lastIndex
                    )
                }
            }
            else -> {
                if (bundle.domains.isEmpty()) item { EmptyHint(s.noData) }
                val maxReq = bundle.domains.maxOfOrNull { it.totalRequests }?.coerceAtLeast(1L) ?: 1L
                itemsIndexed(
                    items = bundle.domains,
                    key = { idx, row -> "dom:${row.domain}#$idx" }
                ) { idx, row ->
                    LeaderRow(
                        title = row.domain,
                        subtitle = formatBytes(row.bytesSaved),
                        countLabel = "${row.blockedRequests} / ${row.totalRequests}",
                        progress = row.totalRequests.toFloat() / maxReq.toFloat(),
                        showDivider = idx < bundle.domains.lastIndex
                    )
                }
            }
        }
        item { Spacer(Modifier.height(16.dp)) }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = { Text(if (s.isZh) "清空统计数据" else "Clear statistics") },
            text = { Text(if (s.isZh) "确定删除全部本地 SQLite 统计记录吗？" else "Delete all local SQLite statistics?") },
            confirmButton = {
                TextButton(onClick = {
                    onClearStats()
                    confirmClear = false
                }) { Text(s.clear, color = AdGodColors.AdsRed) }
            },
            dismissButton = { TextButton(onClick = { confirmClear = false }) { Text(s.cancel) } }
        )
    }
}

@Composable
private fun HeroStatColumn(
    value: String,
    label: String,
    color: Color,
    modifier: Modifier = Modifier
) {
    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            text = value,
            fontSize = 21.sp,
            fontWeight = FontWeight.Bold,
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun SegmentedProgressBar(
    segments: List<Pair<Long, Color>>,
    total: Long
) {
    val safeTotal = total.coerceAtLeast(1L).toFloat()
    val sumUsed = segments.sumOf { it.first.coerceAtLeast(0L) }
    val remainder = (total - sumUsed).coerceAtLeast(0L)

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(6.dp)
            .clip(RoundedCornerShape(99.dp))
            .background(MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.2f))
    ) {
        segments.forEach { (count, color) ->
            if (count > 0L) {
                Box(
                    modifier = Modifier
                        .weight(count.toFloat() / safeTotal)
                        .fillMaxHeight()
                        .background(color)
                )
            }
        }
        if (remainder > 0L) {
            Box(modifier = Modifier.weight(remainder.toFloat() / safeTotal).fillMaxHeight())
        }
    }
}

@Composable
private fun LeaderRow(
    title: String,
    subtitle: String,
    countLabel: String,
    progress: Float,
    showDivider: Boolean
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.bodyLarge,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    if (subtitle.isNotBlank()) {
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                Text(
                    text = countLabel,
                    style = MaterialTheme.typography.labelLarge,
                    color = AdGodColors.PrimaryGreen
                )
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(3.dp)
                    .clip(RoundedCornerShape(99.dp))
                    .background(MaterialTheme.colorScheme.surfaceVariant)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress.coerceIn(0f, 1f))
                        .fillMaxHeight()
                        .background(AdGodColors.PrimaryGreen)
                )
            }
        }
        if (showDivider) {
            AdGodHairlineDivider(modifier = Modifier.padding(horizontal = 20.dp))
        }
    }
}

@Composable
private fun EmptyHint(label: String) {
    Box(modifier = Modifier.fillMaxWidth().padding(28.dp), contentAlignment = Alignment.Center) {
        Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Preview(showBackground = true)
@Composable
private fun StatisticsScreenPreview() {
    AdGodTheme {
        StatisticsScreen(
            bundle = StatisticsBundle(
                overview = OverviewStats(
                    totalRequests = 820,
                    adsBlocked = 120,
                    trackersBlocked = 85,
                    dnsBlocked = 60,
                    threatsBlocked = 5,
                    bytesSaved = 12 * 1024 * 1024L,
                    timeline = List(24) { i -> HourlyPoint(i.toLong(), (i * 5 + 10).toLong(), adsBlocked = (i % 6).toLong()) }
                ),
                companies = listOf(CompanyStatRow("Google", "Advertising", 140, 95, 512000))
            ),
            selectedRange = StatRange.H24,
            onSelectRange = {},
            onClearStats = {},
            onOpenFilteringLog = {}
        )
    }
}
