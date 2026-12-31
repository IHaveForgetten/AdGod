package com.adgod.android.ui.protection

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Speed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.AdGodCard
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AdGodHomeImportParser
import com.adgod.core.model.AdGodHomeImportProfile
import com.adgod.core.model.AppSettings
import com.adgod.core.model.DnsBlockingMode
import com.adgod.core.model.DnsProtocol
import com.adgod.core.model.DnsServerPreset
import com.adgod.core.net.dns.AdGodHomeProbe
import com.adgod.core.net.dns.DnsUpstreamClient
import kotlinx.coroutines.launch
import java.util.UUID

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DnsProtectionScreen(
    settings: AppSettings,
    cacheSize: Int,
    dnsRuleCount: Int,
    upstreamClient: DnsUpstreamClient,
    onClearCache: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onOpenHomeImportProfile: (AdGodHomeImportProfile) -> Unit = {},
    onImportConfigFile: () -> Unit = {},
    onBack: () -> Unit
) {
    val s = appStrings()
    val scope = rememberCoroutineScope()
    val home = settings.dns.adGodHome

    var showAddServer by remember { mutableStateOf(false) }
    var showPasteDialog by remember { mutableStateOf(false) }
    var probeMessage by remember { mutableStateOf<String?>(null) }
    var probeError by remember { mutableStateOf(false) }

    var homeHost by remember(home.host) { mutableStateOf(home.host) }
    var homeApiUrl by remember(home.apiUrl) { mutableStateOf(home.apiUrl) }
    var homeDohUrl by remember(home.dohUrl) { mutableStateOf(home.dohUrl.orEmpty()) }
    var homeClientId by remember(home.clientId) { mutableStateOf(home.clientId) }
    var homeToken by remember(home.authToken) { mutableStateOf(home.authToken) }
    var homeInsecureTls by remember(home.allowInsecureTls) { mutableStateOf(home.allowInsecureTls) }
    var homeProtocol by remember(home.dnsProtocol) { mutableStateOf(home.dnsProtocol) }

    val draftHome = home.copy(
        host = homeHost.trim(),
        apiUrl = homeApiUrl.trim(),
        dohUrl = homeDohUrl.trim().ifEmpty { null },
        clientId = homeClientId.trim(),
        authToken = homeToken.trim(),
        allowInsecureTls = homeInsecureTls,
        dnsProtocol = homeProtocol
    )
    val cidValid = AdGodHomeImportParser.isValidClientId(homeClientId)
    val endpointPreview = draftHome.buildEndpoint()

    Scaffold(
        topBar = {
            SubPageTopBar(
                title = s.dnsProtection,
                onBack = onBack,
                actions = {
                    IconButton(onClick = { showAddServer = true }) {
                        Icon(Icons.Filled.Add, contentDescription = s.add)
                    }
                }
            )
        }
    ) { padding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .background(MaterialTheme.colorScheme.background),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            // AdGod Home LAN One-Tap Card
            item {
                AdGodCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(Icons.Filled.Home, contentDescription = null, tint = AdGodColors.PrimaryGreen)
                            Column(modifier = Modifier.weight(1f)) {
                                Text(s.adGodHomeTitle, style = MaterialTheme.typography.titleMedium)
                                Text(s.adGodHomeDesc, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            AdGodSwitch(
                                checked = home.enabled,
                                onCheckedChange = { on ->
                                    onUpdateSettings { cur ->
                                        cur.copy(dns = cur.dns.copy(adGodHome = draftHome.copy(enabled = on)))
                                    }
                                }
                            )
                        }

                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            OutlinedButton(onClick = { showPasteDialog = true }) { Text(s.adGodHomePasteLink) }
                            OutlinedButton(onClick = onImportConfigFile) { Text(s.adGodHomeImportFile) }
                        }

                        OutlinedTextField(
                            value = homeHost,
                            onValueChange = { homeHost = it },
                            label = { Text(if (s.isZh) "局域网主机 IP 或域名（如 192.168.1.7）" else "LAN host / IP (e.g. 192.168.1.7)") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = homeApiUrl,
                            onValueChange = { homeApiUrl = it },
                            label = { Text(if (s.isZh) "API 基地址（如 https://192.168.1.7:8443）" else "API base URL (e.g. https://192.168.1.7:8443)") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = homeDohUrl,
                            onValueChange = { homeDohUrl = it },
                            label = { Text(if (s.isZh) "DoH 地址（可选，如 https://host:8443/dns-query）" else "DoH URL (optional)") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = homeClientId,
                            onValueChange = { homeClientId = it },
                            label = { Text(s.adGodHomeClientIdLabel) },
                            isError = !cidValid,
                            supportingText = if (!cidValid) { { Text(s.adGodHomeInvalidClientId) } } else null,
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = homeToken,
                            onValueChange = { homeToken = it },
                            label = { Text(if (s.isZh) "API Token（可选，用于拉取规则/受保护接口）" else "API Token (optional)") },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(s.adGodHomeAllowInsecureTls, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                            AdGodSwitch(checked = homeInsecureTls, onCheckedChange = { homeInsecureTls = it })
                        }

                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(DnsProtocol.DOH, DnsProtocol.DOT, DnsProtocol.DOQ, DnsProtocol.UDP).forEach { proto ->
                                FilterChip(
                                    selected = homeProtocol == proto,
                                    onClick = { homeProtocol = proto },
                                    label = { Text(proto.name) }
                                )
                            }
                        }
                        if (endpointPreview.isNotBlank()) {
                            Text(
                                text = "${if (s.isZh) "当前端点" else "Endpoint"}: $endpointPreview",
                                style = MaterialTheme.typography.labelSmall,
                                color = AdGodColors.PrimaryGreen
                            )
                        }

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(onClick = {
                                scope.launch {
                                    probeError = false
                                    probeMessage = if (s.isZh) "正在探测 AdGod Home…" else "Probing AdGod Home…"
                                    val res = AdGodHomeProbe.probeInfo(draftHome)
                                    res.fold(
                                        onSuccess = { info ->
                                            val updated = AdGodHomeProbe.applyDiscoveredInfo(draftHome, info)
                                            homeDohUrl = updated.dohUrl.orEmpty()
                                            onUpdateSettings { cur ->
                                                cur.copy(dns = cur.dns.copy(adGodHome = updated))
                                            }
                                            val doqTag = if (info.doqSupported) "DoQ✓" else "DoQ×"
                                            probeMessage = "${updated.lastKnownName} ${updated.lastKnownVersion.orEmpty()} OK ($doqTag)"
                                        },
                                        onFailure = { err ->
                                            probeError = true
                                            probeMessage = if (s.isZh) "暂未连通：${err.message}" else "Unreachable: ${err.message}"
                                        }
                                    )
                                }
                            }) { Text(s.adGodHomeProbeBtn) }
                            Button(
                                enabled = cidValid && endpointPreview.isNotBlank(),
                                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                                onClick = {
                                    onUpdateSettings { cur ->
                                        cur.copy(
                                            dns = cur.dns.copy(
                                                enabled = true,
                                                adGodHome = draftHome.copy(enabled = true)
                                            )
                                        )
                                    }
                                }
                            ) { Text(if (s.isZh) "一键启用" else "Apply") }
                        }
                        probeMessage?.let {
                            Text(
                                it,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (probeError) AdGodColors.AdsRed else AdGodColors.PrimaryGreen
                            )
                        }
                    }
                }
            }

            // Blocking Mode & Cache
            item {
                AdGodCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(if (s.isZh) "拦截响应模式" else "Blocking mode", style = MaterialTheme.typography.titleMedium)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = settings.dns.blockingMode == DnsBlockingMode.ZERO_IP,
                                onClick = { onUpdateSettings { it.copy(dns = it.dns.copy(blockingMode = DnsBlockingMode.ZERO_IP)) } },
                                label = { Text("0.0.0.0 / ::") }
                            )
                            FilterChip(
                                selected = settings.dns.blockingMode == DnsBlockingMode.NXDOMAIN,
                                onClick = { onUpdateSettings { it.copy(dns = it.dns.copy(blockingMode = DnsBlockingMode.NXDOMAIN)) } },
                                label = { Text("NXDOMAIN") }
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                if (s.isZh) "DNS 缓存：$cacheSize 条 · 规则 $dnsRuleCount 条" else "Cache: $cacheSize entries · $dnsRuleCount rules",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            TextButton(onClick = onClearCache) { Text(s.clear) }
                        }
                    }
                }
            }

            item {
                Text(
                    if (s.isZh) "上游 DNS 服务器" else "Upstream DNS Servers",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            itemsIndexed(
                items = settings.dns.servers,
                key = { idx, server -> "${server.id}#$idx" }
            ) { _, server ->
                val selected = !settings.dns.adGodHome.enabled && settings.dns.selectedServerId == server.id
                AdGodCard(onClick = {
                    onUpdateSettings { cur ->
                        cur.copy(dns = cur.dns.copy(selectedServerId = server.id, adGodHome = cur.dns.adGodHome.copy(enabled = false)))
                    }
                }) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        RadioButton(selected = selected, onClick = {
                            onUpdateSettings { cur ->
                                cur.copy(dns = cur.dns.copy(selectedServerId = server.id, adGodHome = cur.dns.adGodHome.copy(enabled = false)))
                            }
                        })
                        Column(modifier = Modifier.weight(1f)) {
                            Text(server.name, style = MaterialTheme.typography.titleMedium)
                            Text(server.endpoint, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            server.lastLatencyMs?.let {
                                Text("${it} ms", style = MaterialTheme.typography.labelSmall, color = AdGodColors.PrimaryGreen)
                            }
                        }
                        IconButton(onClick = {
                            scope.launch {
                                val latency = upstreamClient.testLatency(server).getOrNull()
                                if (latency != null) {
                                    onUpdateSettings { cur ->
                                        cur.copy(
                                            dns = cur.dns.copy(
                                                servers = cur.dns.servers.map {
                                                    if (it.id == server.id) it.copy(lastLatencyMs = latency) else it
                                                }
                                            )
                                        )
                                    }
                                }
                            }
                        }) {
                            Icon(Icons.Filled.Speed, contentDescription = "Test latency")
                        }
                    }
                }
            }
        }
    }

    if (showPasteDialog) {
        var rawText by remember { mutableStateOf("") }
        var pasteError by remember { mutableStateOf<String?>(null) }
        AlertDialog(
            onDismissRequest = { showPasteDialog = false },
            title = { Text(s.adGodHomePasteLink) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = rawText,
                        onValueChange = {
                            rawText = it
                            pasteError = null
                        },
                        label = { Text("adgod://home?v=1&... / JSON") },
                        minLines = 3,
                        maxLines = 6,
                        modifier = Modifier.fillMaxWidth()
                    )
                    pasteError?.let {
                        Text(it, style = MaterialTheme.typography.labelSmall, color = AdGodColors.AdsRed)
                    }
                }
            },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        AdGodHomeImportParser.parseAnyHomeInput(rawText).fold(
                            onSuccess = { profile ->
                                showPasteDialog = false
                                onOpenHomeImportProfile(profile)
                            },
                            onFailure = { err ->
                                pasteError = err.message ?: "Invalid link"
                            }
                        )
                    }
                ) { Text(if (s.isZh) "解析并预览" else "Preview") }
            },
            dismissButton = { TextButton(onClick = { showPasteDialog = false }) { Text(s.cancel) } }
        )
    }

    if (showAddServer) {
        var name by remember { mutableStateOf("") }
        var endpoint by remember { mutableStateOf("https://") }
        var proto by remember { mutableStateOf(DnsProtocol.DOH) }
        AlertDialog(
            onDismissRequest = { showAddServer = false },
            title = { Text(if (s.isZh) "添加自定义 DNS" else "Add custom DNS") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = name, onValueChange = { name = it }, label = { Text(if (s.isZh) "名称" else "Name") })
                    OutlinedTextField(value = endpoint, onValueChange = { endpoint = it }, label = { Text("Endpoint") })
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf(DnsProtocol.DOH, DnsProtocol.DOT, DnsProtocol.DOQ, DnsProtocol.UDP).forEach { p ->
                            FilterChip(selected = proto == p, onClick = { proto = p }, label = { Text(p.name) })
                        }
                    }
                }
            },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        if (name.isNotBlank() && endpoint.isNotBlank()) {
                            onUpdateSettings { cur ->
                                val id = "custom-${UUID.randomUUID().toString().take(8)}"
                                cur.copy(
                                    dns = cur.dns.copy(
                                        selectedServerId = id,
                                        adGodHome = cur.dns.adGodHome.copy(enabled = false),
                                        servers = cur.dns.servers + DnsServerPreset(
                                            id = id,
                                            name = name.trim(),
                                            protocol = proto,
                                            endpoint = endpoint.trim(),
                                            custom = true
                                        )
                                    )
                                )
                            }
                            showAddServer = false
                        }
                    }
                ) { Text(s.add) }
            },
            dismissButton = { TextButton(onClick = { showAddServer = false }) { Text(s.cancel) } }
        )
    }
}
