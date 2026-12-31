package com.adgod.android.ui.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ReceiptLong
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Dns
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.PieChart
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Security
import androidx.compose.material.icons.outlined.SwapHoriz
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.adgod.android.EngineStatus
import com.adgod.android.ProtectionRuntimeState
import com.adgod.android.ui.components.AdGodBrandLogo
import com.adgod.android.ui.components.AdGodHeroSwitch
import com.adgod.android.ui.components.StatusPill
import com.adgod.android.ui.components.formatBytes
import com.adgod.android.ui.components.formatCompactCount
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.OverviewStats
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.model.StatisticsBundle

@Composable
fun HomeScreen(
    settings: AppSettings,
    runtime: ProtectionRuntimeState,
    onToggleProtection: () -> Unit,
    onToggleModule: (String, Boolean) -> Unit,
    onUpdateAll: () -> Unit = {},
    onOpenFilteringLog: () -> Unit,
    onOpenStats: () -> Unit = {},
    onOpenModule: (String) -> Unit = {}
) {
    val s = appStrings()
    val active = runtime.status == EngineStatus.RUNNING || runtime.status == EngineStatus.LOCAL_PROXY_RUNNING
    val statusTitle = when (runtime.status) {
        EngineStatus.RUNNING, EngineStatus.LOCAL_PROXY_RUNNING -> s.protectedTitle
        EngineStatus.STARTING -> s.startingTitle
        EngineStatus.STOPPED -> s.pausedTitle
    }
    val statusHint = when (runtime.status) {
        EngineStatus.RUNNING -> s.statusHintOn
        EngineStatus.LOCAL_PROXY_RUNNING -> s.statusProxyMode
        EngineStatus.STARTING -> s.startingTitle
        EngineStatus.STOPPED -> s.statusHintOff
    }

    val excludedCount = settings.appPolicies.count { it.excludeFromVpn }
    val conflictChipText = when (settings.outboundProxy.conflictMode) {
        ProxyConflictMode.VPN_EXCLUDE_APPS ->
            if (s.isZh) "VPN 排除 $excludedCount 个应用" else "$excludedCount apps excluded"
        ProxyConflictMode.VPN_CHAIN_OUTBOUND ->
            if (s.isZh) "出站串联 · ${settings.outboundProxy.protocol.name}"
            else "Chained · ${settings.outboundProxy.protocol.name}"
        ProxyConflictMode.LOCAL_PROXY_ONLY ->
            if (s.isZh) "本地代理 · :${settings.outboundProxy.localHttpProxyPort}"
            else "Local proxy · :${settings.outboundProxy.localHttpProxyPort}"
    }

    val ov = runtime.stats24h.overview

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        // Soft emerald radial ambient glow matching official Home screenshots
        if (active) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(420.dp)
                    .align(Alignment.Center)
                    .background(
                        Brush.radialGradient(
                            colors = listOf(
                                AdGodColors.PrimaryGreen.copy(alpha = 0.14f),
                                Color.Transparent
                            )
                        )
                    )
            )
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Top bar: Green shield + bold AdGod wordmark on left; green outlined log & refresh on right
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    AdGodBrandLogo(size = 28.dp, enabled = active)
                    Text(
                        text = "AdGod",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onSurface
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onOpenFilteringLog) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Outlined.ReceiptLong,
                            contentDescription = s.filteringLog,
                            tint = AdGodColors.PrimaryGreen,
                            modifier = Modifier.size(23.dp)
                        )
                    }
                    IconButton(onClick = onUpdateAll, enabled = !runtime.isUpdatingFilters) {
                        if (runtime.isUpdatingFilters) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.dp,
                                color = AdGodColors.PrimaryGreen
                            )
                        } else {
                            Icon(
                                imageVector = Icons.Outlined.Refresh,
                                contentDescription = s.updateAll,
                                tint = AdGodColors.PrimaryGreen,
                                modifier = Modifier.size(24.dp)
                            )
                        }
                    }
                }
            }

            // Center hero area: 5 outlined module icons + title + subtitle + signature HeroSwitch
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 28.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    QuickModuleIcon(
                        icon = Icons.Outlined.Block,
                        enabled = settings.adBlocker.enabled,
                        contentDescription = s.adBlocker,
                        onClick = { onToggleModule("adblocker", !settings.adBlocker.enabled) }
                    )
                    QuickModuleIcon(
                        icon = Icons.Outlined.VisibilityOff,
                        enabled = settings.stealth.enabled,
                        contentDescription = s.stealthMode,
                        onClick = { onToggleModule("stealth", !settings.stealth.enabled) }
                    )
                    QuickModuleIcon(
                        icon = Icons.Outlined.Dns,
                        enabled = settings.dns.enabled,
                        contentDescription = s.dnsProtection,
                        onClick = { onToggleModule("dns", !settings.dns.enabled) }
                    )
                    QuickModuleIcon(
                        icon = Icons.Outlined.Security,
                        enabled = settings.browsingSecurity.enabled,
                        contentDescription = s.browsingSecurity,
                        onClick = { onToggleModule("security", !settings.browsingSecurity.enabled) }
                    )
                    QuickModuleIcon(
                        icon = Icons.Outlined.Lock,
                        enabled = settings.https.enabled,
                        contentDescription = s.httpsFiltering,
                        onClick = { onOpenModule("https") }
                    )
                }

                Spacer(Modifier.height(26.dp))

                Text(
                    text = statusTitle,
                    style = MaterialTheme.typography.headlineLarge,
                    color = MaterialTheme.colorScheme.onSurface,
                    textAlign = TextAlign.Center
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = statusHint,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center
                )

                Spacer(Modifier.height(42.dp))

                AdGodHeroSwitch(
                    status = runtime.status,
                    onClick = onToggleProtection
                )

                Spacer(Modifier.height(24.dp))

                StatusPill(
                    text = conflictChipText,
                    color = if (active) AdGodColors.PrimaryGreen else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.clickable { onOpenModule("proxy_conflict") }
                )

                if (!runtime.lastError.isNullOrBlank()) {
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = runtime.lastError,
                        color = AdGodColors.AdsRed,
                        style = MaterialTheme.typography.labelMedium,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.padding(horizontal = 12.dp)
                    )
                }
            }

            // Bottom 24h summary cards matching official AdGuard for Android v4.x Home screenshot
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = if (s.isZh) "最近 24 小时" else "Last 24 hours",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(start = 2.dp)
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    HomeSummaryCard(
                        icon = Icons.Outlined.PieChart,
                        iconTint = AdGodColors.PrimaryGreen,
                        value = formatBytes(ov.bytesSaved),
                        valueColor = AdGodColors.PrimaryGreen,
                        label = s.dataSaved,
                        onClick = onOpenStats,
                        modifier = Modifier.weight(1f)
                    )
                    HomeSummaryCard(
                        icon = Icons.Outlined.SwapHoriz,
                        iconTint = AdGodColors.AdsRed,
                        value = formatCompactCount(ov.totalBlocked),
                        valueColor = AdGodColors.AdsRed,
                        label = if (s.isZh) "已拦截总计" else "total blocked",
                        onClick = onOpenStats,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }
    }
}

@Composable
private fun QuickModuleIcon(
    icon: ImageVector,
    enabled: Boolean,
    contentDescription: String,
    onClick: () -> Unit
) {
    val tint = if (enabled) AdGodColors.PrimaryGreen else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f)
    Box(
        modifier = Modifier
            .size(44.dp)
            .clip(CircleShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick
            ),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(25.dp)
        )
    }
}

@Composable
private fun HomeSummaryCard(
    icon: ImageVector,
    iconTint: Color,
    value: String,
    valueColor: Color,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(14.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shadowElevation = 2.dp
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(24.dp)
            )
            Text(
                text = value,
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
                color = valueColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = label,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun HomeScreenPreview() {
    AdGodTheme {
        HomeScreen(
            settings = AppSettings(protectionEnabled = true),
            runtime = ProtectionRuntimeState(
                status = EngineStatus.RUNNING,
                adRuleCount = 1280,
                dnsRuleCount = 340,
                threatCount = 22,
                stats24h = StatisticsBundle(
                    overview = OverviewStats(
                        totalRequests = 1420,
                        adsBlocked = 198,
                        trackersBlocked = 84,
                        dnsBlocked = 63,
                        bytesSaved = 18 * 1024 * 1024L
                    )
                )
            ),
            onToggleProtection = {},
            onToggleModule = { _, _ -> },
            onOpenFilteringLog = {}
        )
    }
}
