package com.adgod.android.ui.protection

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ReceiptLong
import androidx.compose.material.icons.outlined.AltRoute
import androidx.compose.material.icons.outlined.Block
import androidx.compose.material.icons.outlined.Dns
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Security
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import com.adgod.android.ProtectionRuntimeState
import com.adgod.android.ui.components.AdGodListRow
import com.adgod.android.ui.components.AdGodScreenHeader
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings

@Composable
fun ProtectionScreen(
    settings: AppSettings,
    runtime: ProtectionRuntimeState,
    onToggleModule: (String, Boolean) -> Unit,
    onNavigate: (String) -> Unit
) {
    val s = appStrings()
    val enabledSubs = settings.adBlocker.subscriptions.count { it.enabled }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        item {
            AdGodScreenHeader(title = s.navProtection)
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.Block,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.adBlocker,
                subtitle = if (s.isZh) "已启用 $enabledSubs 个订阅 · ${runtime.adRuleCount} 条规则"
                else "$enabledSubs filter lists · ${runtime.adRuleCount} rules",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.adBlocker.enabled,
                        onCheckedChange = { onToggleModule("adblocker", it) }
                    )
                },
                onClick = { onNavigate("adblocker") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.VisibilityOff,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.stealthMode,
                subtitle = if (s.isZh) "拦截追踪器、剥离追踪参数与防指纹"
                else "Block trackers, strip params & anti-profiling",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.stealth.enabled,
                        onCheckedChange = { onToggleModule("stealth", it) }
                    )
                },
                onClick = { onNavigate("stealth") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.Dns,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.dnsProtection,
                subtitle = "${settings.dns.activeServer().name} · ${settings.dns.activeServer().protocol.name}",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.dns.enabled,
                        onCheckedChange = { onToggleModule("dns", it) }
                    )
                },
                onClick = { onNavigate("dns") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.Security,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.browsingSecurity,
                subtitle = if (s.isZh) "防钓鱼与恶意域名拦截（${runtime.threatCount} 条）"
                else "Phishing & malware shield (${runtime.threatCount} indicators)",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.browsingSecurity.enabled,
                        onCheckedChange = { onToggleModule("security", it) }
                    )
                },
                onClick = { onNavigate("security") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.Lock,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.httpsFiltering,
                subtitle = if (s.isZh) "本地根 CA、银行与证书锁定自动跳过"
                else "Local Root CA, banking & pinned-cert auto bypass",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.https.enabled,
                        onCheckedChange = { onToggleModule("https", it) }
                    )
                },
                onClick = { onNavigate("https") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.Outlined.AltRoute,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.proxyConflictTitle,
                subtitle = if (s.isZh) "分应用排除、SOCKS5/HTTP 串联或本地代理共存"
                else "Per-app exclusion, outbound chaining or local proxy",
                showChevron = true,
                onClick = { onNavigate("proxy_conflict") }
            )
        }
        item {
            AdGodListRow(
                icon = Icons.AutoMirrored.Outlined.ReceiptLong,
                iconTint = AdGodColors.PrimaryGreen,
                title = s.filteringLog,
                subtitle = if (s.isZh) "实时查看每条网络与 DNS 请求处理记录"
                else "Inspect real-time network and DNS decisions",
                showChevron = true,
                showDivider = false,
                onClick = { onNavigate("filtering_log") }
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun ProtectionScreenPreview() {
    AdGodTheme {
        ProtectionScreen(
            settings = AppSettings(),
            runtime = ProtectionRuntimeState(adRuleCount = 412, threatCount = 22),
            onToggleModule = { _, _ -> },
            onNavigate = {}
        )
    }
}
