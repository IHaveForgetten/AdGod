package com.adgod.android.ui.settings

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AltRoute
import androidx.compose.material.icons.outlined.BatteryAlert
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.PlayCircle
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SyncAlt
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.adgod.android.data.InstalledAppInfo
import com.adgod.android.ui.components.AdGodBrandLogo
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodListRow
import com.adgod.android.ui.components.AdGodScreenHeader
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.ManagedAppPolicy
import com.adgod.core.model.OutboundProtocol
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.model.ThemeMode
import com.adgod.core.model.WebDavSettings
import com.adgod.core.model.WebDavSyncResult
import com.adgod.core.net.proxy.OutboundDialer
import com.adgod.core.net.webdav.WebDavClient
import com.adgod.core.net.webdav.WebDavUploadResult
import kotlinx.coroutines.launch

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    settings: AppSettings,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onChangeLanguage: (String) -> Unit,
    onOpenProxyConflict: () -> Unit,
    onExportConfig: () -> Unit,
    onImportConfig: () -> Unit,
    onRerunOnboarding: () -> Unit,
    webDavClient: WebDavClient = remember { WebDavClient() },
    onWebDavSave: (WebDavSettings) -> Unit = { wd -> onUpdateSettings { it.copy(webdav = wd) } },
    onWebDavBackup: suspend (WebDavSettings) -> Result<WebDavUploadResult> = {
        Result.failure(IllegalStateException("WebDAV not configured"))
    },
    onWebDavRestore: suspend (String, String?, WebDavSettings) -> Result<String> = { _, _, _ ->
        Result.failure(IllegalStateException("WebDAV not configured"))
    },
    onWebDavSync: suspend (WebDavSettings, String?) -> WebDavSyncResult = { _, _ ->
        WebDavSyncResult(ok = false, error = "WebDAV sync not configured")
    },
    onWebDavResetSyncBaseline: suspend () -> Unit = {}
) {
    val s = appStrings()
    val context = LocalContext.current

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        item {
            AdGodScreenHeader(
                title = s.navSettings,
                iconContent = {
                    Icon(
                        imageVector = Icons.Outlined.Settings,
                        contentDescription = null,
                        tint = AdGodColors.PrimaryGreen,
                        modifier = Modifier.size(34.dp)
                    )
                }
            )
        }

        // Theme selector
        item {
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)
                ) {
                    Icon(Icons.Outlined.DarkMode, contentDescription = null, tint = AdGodColors.PrimaryGreen, modifier = Modifier.size(24.dp))
                    Text(if (s.isZh) "外观主题" else "Theme", style = MaterialTheme.typography.titleMedium)
                }
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    modifier = Modifier.padding(start = 40.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    listOf(
                        ThemeMode.SYSTEM to if (s.isZh) "跟随系统" else "System",
                        ThemeMode.LIGHT to if (s.isZh) "浅色" else "Light",
                        ThemeMode.DARK to if (s.isZh) "深色" else "Dark"
                    ).forEach { (mode, label) ->
                        FilterChip(
                            selected = settings.general.theme == mode,
                            onClick = { onUpdateSettings { it.copy(general = it.general.copy(theme = mode)) } },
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
            AdGodHairlineDivider(modifier = Modifier.padding(horizontal = 20.dp))
        }

        // Language selector
        item {
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)
                ) {
                    Icon(Icons.Outlined.Language, contentDescription = null, tint = AdGodColors.PrimaryGreen, modifier = Modifier.size(24.dp))
                    Text(if (s.isZh) "语言" else "App language", style = MaterialTheme.typography.titleMedium)
                }
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    modifier = Modifier.padding(start = 40.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    FilterChip(
                        selected = settings.general.language.startsWith("zh"),
                        onClick = { onChangeLanguage("zh-CN") },
                        label = { Text("简体中文") },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = AdGodColors.PrimaryGreenSoft,
                            selectedLabelColor = AdGodColors.PrimaryGreen
                        ),
                        border = null
                    )
                    FilterChip(
                        selected = settings.general.language.startsWith("en"),
                        onClick = { onChangeLanguage("en-US") },
                        label = { Text("English") },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = AdGodColors.PrimaryGreenSoft,
                            selectedLabelColor = AdGodColors.PrimaryGreen
                        ),
                        border = null
                    )
                }
            }
            AdGodHairlineDivider(modifier = Modifier.padding(horizontal = 20.dp))
        }

        // Proxy anti-conflict
        item {
            AdGodListRow(
                icon = Icons.Outlined.AltRoute,
                title = s.proxyConflictTitle,
                subtitle = when (settings.outboundProxy.conflictMode) {
                    ProxyConflictMode.VPN_EXCLUDE_APPS -> if (s.isZh) "VPN + 分应用排除第三方代理" else "VPN + Exclude proxy apps"
                    ProxyConflictMode.VPN_CHAIN_OUTBOUND -> if (s.isZh) "VPN + 上游 SOCKS5/HTTP 出站串联" else "VPN + Outbound proxy chaining"
                    ProxyConflictMode.LOCAL_PROXY_ONLY -> if (s.isZh) "仅本地代理共存模式" else "Local proxy only"
                },
                showChevron = true,
                onClick = onOpenProxyConflict
            )
        }

        // Autostart
        item {
            AdGodListRow(
                icon = Icons.Outlined.PowerSettingsNew,
                title = if (s.isZh) "开机自动启动防护" else "Launch AdGod at system startup",
                trailingContent = {
                    AdGodSwitch(
                        checked = settings.general.autostart,
                        onCheckedChange = { v -> onUpdateSettings { it.copy(general = it.general.copy(autostart = v)) } }
                    )
                }
            )
        }

        // Battery optimization
        item {
            AdGodListRow(
                icon = Icons.Outlined.BatteryAlert,
                title = if (s.isZh) "忽略电池优化（防后台查杀）" else "Ignore battery optimizations",
                subtitle = if (s.isZh) "打开系统设置允许 AdGod 后台稳定运行" else "Allow AdGod to run reliably in the background",
                showChevron = true,
                onClick = {
                    runCatching {
                        val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                            data = Uri.parse("package:${context.packageName}")
                        }
                        context.startActivity(intent)
                    }
                }
            )
        }

        // Cross-platform config sync (Schema v1)
        item {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)
                ) {
                    Icon(Icons.Outlined.SyncAlt, contentDescription = null, tint = AdGodColors.PrimaryGreen, modifier = Modifier.size(24.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(s.backupSyncTitle, style = MaterialTheme.typography.titleMedium)
                        Text(
                            if (s.isZh) "与桌面端 AdGod / AdGod Home 共用 camelCase Schema v1 JSON"
                            else "Shared camelCase Schema v1 JSON with AdGod Desktop & Home",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
                Row(
                    modifier = Modifier.padding(start = 40.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Button(
                        onClick = onExportConfig,
                        colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen)
                    ) { Text(s.exportConfig) }
                    OutlinedButton(onClick = onImportConfig) { Text(s.importConfig) }
                }
            }
            AdGodHairlineDivider(modifier = Modifier.padding(horizontal = 20.dp))
        }

        // WebDAV cloud backup & restore ([T-20261227-06])
        item {
            WebDavBackupSection(
                webdav = settings.webdav,
                webDavClient = webDavClient,
                onSaveSettings = onWebDavSave,
                onPerformBackup = onWebDavBackup,
                onRestoreBackup = onWebDavRestore,
                onPerformSync = onWebDavSync,
                onResetSyncBaseline = onWebDavResetSyncBaseline
            )
            AdGodHairlineDivider(modifier = Modifier.padding(horizontal = 20.dp))
        }

        // Onboarding
        item {
            AdGodListRow(
                icon = Icons.Outlined.PlayCircle,
                title = if (s.isZh) "重新运行首次配置引导" else "Re-run setup wizard",
                showChevron = true,
                onClick = onRerunOnboarding
            )
        }

        // About
        item {
            AdGodListRow(
                title = "AdGod for Android",
                subtitle = "Version 1.0.2",
                leadingContent = { AdGodBrandLogo(size = 26.dp, enabled = true) },
                showDivider = false
            )
            Spacer(Modifier.height(16.dp))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ProxyConflictScreen(
    settings: AppSettings,
    detectedProxies: List<InstalledAppInfo>,
    outboundDialer: OutboundDialer,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit
) {
    val s = appStrings()
    val scope = rememberCoroutineScope()
    val out = settings.outboundProxy
    var host by remember(out.host) { mutableStateOf(out.host) }
    var port by remember(out.port) { mutableStateOf(out.port.toString()) }
    var user by remember(out.username) { mutableStateOf(out.username) }
    var pass by remember(out.password) { mutableStateOf(out.password) }
    var testResult by remember { mutableStateOf<String?>(null) }

    Scaffold(topBar = { SubPageTopBar(title = s.proxyConflictTitle, onBack = onBack) }) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(if (s.isZh) "共存模式" else "Coexistence mode", style = MaterialTheme.typography.titleMedium)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(
                            ProxyConflictMode.VPN_EXCLUDE_APPS to if (s.isZh) "VPN + 排除代理" else "VPN + Exclude",
                            ProxyConflictMode.VPN_CHAIN_OUTBOUND to if (s.isZh) "VPN + 上游串联" else "VPN + Chain",
                            ProxyConflictMode.LOCAL_PROXY_ONLY to if (s.isZh) "仅本地代理" else "Local proxy only"
                        ).forEach { (mode, label) ->
                            FilterChip(
                                selected = out.conflictMode == mode,
                                onClick = { onUpdateSettings { it.copy(outboundProxy = it.outboundProxy.copy(conflictMode = mode)) } },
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
                Spacer(Modifier.height(10.dp))
                AdGodHairlineDivider()
            }

            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(if (s.isZh) "上游 SOCKS5 / HTTP 代理" else "Upstream SOCKS5 / HTTP proxy", style = MaterialTheme.typography.titleMedium)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(OutboundProtocol.SOCKS5, OutboundProtocol.HTTP, OutboundProtocol.HTTPS).forEach { p ->
                            FilterChip(
                                selected = out.protocol == p,
                                onClick = { onUpdateSettings { it.copy(outboundProxy = it.outboundProxy.copy(protocol = p)) } },
                                label = { Text(p.name) },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = AdGodColors.PrimaryGreenSoft,
                                    selectedLabelColor = AdGodColors.PrimaryGreen
                                ),
                                border = null
                            )
                        }
                    }
                    OutlinedTextField(value = host, onValueChange = { host = it }, label = { Text("Host / IP") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(value = port, onValueChange = { port = it }, label = { Text("Port") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(value = user, onValueChange = { user = it }, label = { Text(if (s.isZh) "用户名（可选）" else "Username (optional)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(value = pass, onValueChange = { pass = it }, label = { Text(if (s.isZh) "密码（可选）" else "Password (optional)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                            onClick = {
                                onUpdateSettings {
                                    it.copy(
                                        outboundProxy = it.outboundProxy.copy(
                                            host = host.trim(),
                                            port = port.toIntOrNull() ?: 7890,
                                            username = user,
                                            password = pass
                                        )
                                    )
                                }
                            }
                        ) { Text(s.save) }
                        OutlinedButton(onClick = {
                            val target = out.copy(host = host.trim(), port = port.toIntOrNull() ?: 7890, username = user, password = pass)
                            scope.launch {
                                testResult = if (s.isZh) "正在测试连通性…" else "Testing…"
                                testResult = outboundDialer.testConnectivity(target).fold(
                                    onSuccess = { "OK (${it} ms)" },
                                    onFailure = { "Error: ${it.message}" }
                                )
                            }
                        }) { Text(if (s.isZh) "测试连接" else "Test") }
                    }
                    testResult?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                }
            }

            if (detectedProxies.isNotEmpty()) {
                item {
                    AdGodHairlineDivider()
                    Spacer(Modifier.height(10.dp))
                    Text(
                        if (s.isZh) "已检测到的第三方代理应用（一键排除）" else "Detected proxy apps (one-tap exclude)",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                itemsIndexed(
                    items = detectedProxies,
                    key = { idx, app -> "${app.packageName}#$idx" }
                ) { idx, app ->
                    val excluded = settings.appPolicies.any { it.packageName == app.packageName && it.excludeFromVpn }
                    Column {
                        Row(modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(app.appName, style = MaterialTheme.typography.titleMedium)
                                Text(app.packageName, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            AdGodSwitch(
                                checked = excluded,
                                onCheckedChange = { ex ->
                                    onUpdateSettings { cur ->
                                        val existing = cur.appPolicies.firstOrNull { it.packageName == app.packageName }
                                            ?: ManagedAppPolicy(app.packageName, app.appName, app.isSystemApp)
                                        cur.copy(appPolicies = cur.appPolicies.filterNot { it.packageName == app.packageName } + existing.copy(excludeFromVpn = ex))
                                    }
                                }
                            )
                        }
                        if (idx < detectedProxies.lastIndex) AdGodHairlineDivider()
                    }
                }
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun SettingsScreenPreview() {
    AdGodTheme {
        SettingsScreen(
            settings = AppSettings(),
            onUpdateSettings = {},
            onChangeLanguage = {},
            onOpenProxyConflict = {},
            onExportConfig = {},
            onImportConfig = {},
            onRerunOnboarding = {}
        )
    }
}
