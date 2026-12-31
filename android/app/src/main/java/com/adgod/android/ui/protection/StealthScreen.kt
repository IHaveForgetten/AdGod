package com.adgod.android.ui.protection

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings

@Composable
fun StealthScreen(
    settings: AppSettings,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit
) {
    val s = appStrings()
    val st = settings.stealth
    var cookieTtl by remember(st.thirdPartyCookieTtlMinutes) {
        mutableFloatStateOf(st.thirdPartyCookieTtlMinutes.toFloat().coerceIn(0f, 180f))
    }
    var uaDraft by remember(st.customUserAgent) { mutableStateOf(st.customUserAgent) }
    var uaSavedHint by remember { mutableStateOf(false) }

    @Composable
    fun ToggleRow(title: String, subtitle: String, checked: Boolean, onChange: (Boolean) -> Unit) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                    Text(title, style = MaterialTheme.typography.titleMedium)
                    Text(subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                AdGodSwitch(checked = checked, onCheckedChange = onChange)
            }
            AdGodHairlineDivider()
        }
    }

    Scaffold(topBar = { SubPageTopBar(title = s.stealthMode, onBack = onBack) }) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp)
        ) {
            item {
                ToggleRow(
                    title = if (s.isZh) "拦截统计与追踪器" else "Block trackers",
                    subtitle = if (s.isZh) "拦截行为分析与广告画像脚本" else "Block analytics and profiling scripts",
                    checked = st.blockTrackers,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(blockTrackers = v)) } }
                )
            }
            item {
                ToggleRow(
                    title = if (s.isZh) "剥离 URL 追踪参数" else "Strip tracking URL params",
                    subtitle = st.trackingParams.take(6).joinToString(", ") + "…",
                    checked = st.stripTrackingParams,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(stripTrackingParams = v)) } }
                )
            }
            item {
                ToggleRow(
                    title = if (s.isZh) "发送 DNT / Sec-GPC 信号" else "Send DNT / Sec-GPC headers",
                    subtitle = if (s.isZh) "请求网站不要追踪你的浏览行为" else "Ask sites not to track or sell data",
                    checked = st.sendDnt,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(sendDnt = v)) } }
                )
            }
            item {
                ToggleRow(
                    title = if (s.isZh) "隐藏搜索查询来源" else "Hide search query Referer",
                    subtitle = if (s.isZh) "从搜索引擎跳转时移除完整 Referer" else "Remove Referer from search engines",
                    checked = st.hideSearchQueries,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(hideSearchQueries = v)) } }
                )
            }
            item {
                ToggleRow(
                    title = if (s.isZh) "精简第三方 Referer" else "Trim 3rd-party Referer",
                    subtitle = if (s.isZh) "仅保留来源域名，不发送完整路径" else "Keep origin only on cross-site requests",
                    checked = st.hideReferer,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(hideReferer = v)) } }
                )
            }
            item {
                ToggleRow(
                    title = if (s.isZh) "禁用 WebRTC IP 泄漏" else "Block WebRTC IP leaks",
                    subtitle = if (s.isZh) "在 HTML 页面注入防护脚本" else "Inject WebRTC guard script into HTML",
                    checked = st.blockWebrtc,
                    onChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(blockWebrtc = v)) } }
                )
            }
            item {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            if (s.isZh) "第三方 Cookie 有效期：${cookieTtl.toInt()} 分钟"
                            else "3rd-party Cookie TTL: ${cookieTtl.toInt()} min",
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.titleMedium
                        )
                        AdGodSwitch(
                            checked = st.selfDestructThirdPartyCookies,
                            onCheckedChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(selfDestructThirdPartyCookies = v)) } }
                        )
                    }
                    Slider(
                        value = cookieTtl.coerceIn(0f, 180f),
                        onValueChange = { mins -> cookieTtl = mins.coerceIn(0f, 180f) },
                        onValueChangeFinished = {
                            val clamped = cookieTtl.toInt().coerceIn(0, 180)
                            onUpdateSettings { it.copy(stealth = it.stealth.copy(thirdPartyCookieTtlMinutes = clamped)) }
                        },
                        valueRange = 0f..180f,
                        colors = SliderDefaults.colors(
                            thumbColor = AdGodColors.PrimaryGreen,
                            activeTrackColor = AdGodColors.PrimaryGreen
                        )
                    )
                }
                AdGodHairlineDivider()
            }
            item {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            if (s.isZh) "伪装 User-Agent" else "Spoof User-Agent",
                            modifier = Modifier.weight(1f),
                            style = MaterialTheme.typography.titleMedium
                        )
                        AdGodSwitch(
                            checked = st.spoofUserAgent,
                            onCheckedChange = { v -> onUpdateSettings { it.copy(stealth = it.stealth.copy(spoofUserAgent = v)) } }
                        )
                    }
                    OutlinedTextField(
                        value = uaDraft,
                        onValueChange = {
                            uaDraft = it
                            uaSavedHint = false
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Button(
                            colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                            onClick = {
                                onUpdateSettings { it.copy(stealth = it.stealth.copy(customUserAgent = uaDraft.trim())) }
                                uaSavedHint = true
                            }
                        ) { Text(s.save) }
                        if (uaSavedHint) {
                            Text(
                                if (s.isZh) "已保存" else "Saved",
                                style = MaterialTheme.typography.labelSmall,
                                color = AdGodColors.PrimaryGreen
                            )
                        }
                    }
                }
            }
        }
    }
}
