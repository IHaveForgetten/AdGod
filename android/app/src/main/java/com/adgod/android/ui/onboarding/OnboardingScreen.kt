package com.adgod.android.ui.onboarding

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.adgod.android.data.InstalledAppInfo
import com.adgod.android.ui.components.AdGodBrandLogo
import com.adgod.android.ui.components.AdGodCard
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.model.ThemeMode

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun OnboardingScreen(
    settings: AppSettings,
    detectedProxies: List<InstalledAppInfo>,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onChangeLanguage: (String) -> Unit,
    onRequestPermissions: () -> Unit,
    onFinish: () -> Unit
) {
    val s = appStrings()
    var step by remember { mutableIntStateOf(0) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .padding(24.dp),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text("${step + 1} / 5", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
            TextButton(onClick = onFinish) { Text(if (s.isZh) "跳过" else "Skip") }
        }

        Column(
            modifier = Modifier.fillMaxWidth().weight(1f),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            AdGodBrandLogo(size = 76.dp, enabled = true)
            Spacer(Modifier.height(20.dp))

            when (step) {
                0 -> {
                    Text("AdGod for Android", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(8.dp))
                    Text(
                        if (s.isZh) "免 Root 本地 VPN 广告拦截、DNS 加密与隐私保护" else "Rootless local VPN ad blocking, encrypted DNS & privacy shield",
                        textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(20.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(selected = settings.general.language.startsWith("zh"), onClick = { onChangeLanguage("zh-CN") }, label = { Text("简体中文") })
                        FilterChip(selected = settings.general.language.startsWith("en"), onClick = { onChangeLanguage("en-US") }, label = { Text("English") })
                    }
                    Spacer(Modifier.height(10.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(selected = settings.general.theme == ThemeMode.SYSTEM, onClick = { onUpdateSettings { it.copy(general = it.general.copy(theme = ThemeMode.SYSTEM)) } }, label = { Text(if (s.isZh) "跟随系统" else "System") })
                        FilterChip(selected = settings.general.theme == ThemeMode.LIGHT, onClick = { onUpdateSettings { it.copy(general = it.general.copy(theme = ThemeMode.LIGHT)) } }, label = { Text(if (s.isZh) "浅色" else "Light") })
                        FilterChip(selected = settings.general.theme == ThemeMode.DARK, onClick = { onUpdateSettings { it.copy(general = it.general.copy(theme = ThemeMode.DARK)) } }, label = { Text(if (s.isZh) "深色" else "Dark") })
                    }
                }
                1 -> {
                    Text(if (s.isZh) "选择 DNS 与防护预设" else "Protection Preset & DNS", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(12.dp))
                    AdGodCard {
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(if (s.isZh) "默认启用阿里 DoH + 内置规则 + 跟踪保护 + 浏览安全" else "Defaults: AliDNS DoH + Built-in filters + Stealth + Browsing Security")
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf("alidns-doh" to "AliDNS DoH", "dnspod-doh" to "DNSPod DoH", "adguard-doh" to "AdGuard DoH").forEach { (id, label) ->
                                    FilterChip(
                                        selected = settings.dns.selectedServerId == id,
                                        onClick = { onUpdateSettings { it.copy(dns = it.dns.copy(selectedServerId = id)) } },
                                        label = { Text(label) }
                                    )
                                }
                            }
                        }
                    }
                }
                2 -> {
                    Text(if (s.isZh) "代理防冲突检测" else "Proxy Anti-Conflict", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(12.dp))
                    Text(
                        if (s.isZh) "检测到 ${detectedProxies.size} 个常见代理应用，可选择分应用排除或上游出站串联"
                        else "Found ${detectedProxies.size} known proxy apps. Choose exclusion or outbound chaining.",
                        textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(14.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = settings.outboundProxy.conflictMode == ProxyConflictMode.VPN_EXCLUDE_APPS,
                            onClick = { onUpdateSettings { it.copy(outboundProxy = it.outboundProxy.copy(conflictMode = ProxyConflictMode.VPN_EXCLUDE_APPS)) } },
                            label = { Text(if (s.isZh) "VPN + 分应用排除" else "VPN + Exclude") }
                        )
                        FilterChip(
                            selected = settings.outboundProxy.conflictMode == ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                            onClick = { onUpdateSettings { it.copy(outboundProxy = it.outboundProxy.copy(conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND)) } },
                            label = { Text(if (s.isZh) "上游 SOCKS5/HTTP" else "Chain SOCKS5/HTTP") }
                        )
                    }
                }
                3 -> {
                    Text(if (s.isZh) "授予通知与 VPN 权限" else "Grant Permissions", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(12.dp))
                    Text(
                        if (s.isZh) "本地 VPN 仅在本机过滤流量，不会上传数据到任何第三方服务器。"
                        else "Local VPN filters traffic on-device only. No traffic is routed to external AdGod servers.",
                        textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(16.dp))
                    OutlinedButton(onClick = onRequestPermissions) {
                        Text(if (s.isZh) "申请通知与 VPN 授权" else "Request notification permission")
                    }
                }
                else -> {
                    Text(if (s.isZh) "一切就绪" else "All Set!", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(10.dp))
                    Text(
                        if (s.isZh) "如需对 Firefox 等兼容浏览器开启 HTTPS 内容过滤，可稍后在「防护 → HTTPS 过滤」中安装本地根证书。"
                        else "You can optionally install the local Root CA later in Protection → HTTPS Filtering for compatible browsers.",
                        textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (step > 0) {
                OutlinedButton(onClick = { step-- }, modifier = Modifier.weight(1f)) { Text(s.back) }
            }
            Button(
                onClick = { if (step < 4) step++ else onFinish() },
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                modifier = Modifier.weight(1f)
            ) {
                Text(if (step < 4) (if (s.isZh) "下一步" else "Next") else (if (s.isZh) "开始使用" else "Get started"))
            }
        }
    }
}

@androidx.compose.ui.tooling.preview.Preview(showBackground = true)
@Composable
private fun OnboardingScreenPreview() {
    com.adgod.android.ui.theme.AdGodTheme {
        OnboardingScreen(
            settings = AppSettings(),
            detectedProxies = emptyList(),
            onUpdateSettings = {},
            onChangeLanguage = {},
            onRequestPermissions = {},
            onFinish = {}
        )
    }
}
