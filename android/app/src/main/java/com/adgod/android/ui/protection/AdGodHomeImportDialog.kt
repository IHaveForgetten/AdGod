package com.adgod.android.ui.protection

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.StatusPill
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AdGodHomeConfig
import com.adgod.core.model.AdGodHomeImportDnsAddresses
import com.adgod.core.model.AdGodHomeImportParser
import com.adgod.core.model.AdGodHomeImportProfile
import com.adgod.core.model.DnsProtocol
import com.adgod.core.net.dns.AdGodHomeProbe
import kotlinx.coroutines.launch

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AdGodHomeImportDialog(
    profile: AdGodHomeImportProfile,
    onDismiss: () -> Unit,
    onConfirmApply: (config: AdGodHomeConfig, syncRulesJson: String?) -> Unit
) {
    val s = appStrings()
    val scope = rememberCoroutineScope()

    var currentProfile by remember(profile) { mutableStateOf(profile) }
    var selectedProto by remember(profile) { mutableStateOf(profile.preferredProtocol) }
    var clientId by remember(profile) { mutableStateOf(profile.clientId) }
    var allowInsecureTls by remember(profile) { mutableStateOf(profile.allowInsecureTls) }
    var syncRules by remember(profile) {
        mutableStateOf(profile.syncConfig && profile.apiUrl.isNotBlank())
    }
    var probeStatus by remember(profile) { mutableStateOf<String?>(null) }
    var probeIsError by remember(profile) { mutableStateOf(false) }
    var isBusy by remember { mutableStateOf(false) }
    var applyError by remember { mutableStateOf<String?>(null) }

    val cidValid = AdGodHomeImportParser.isValidClientId(clientId)
    val draftConfig = remember(currentProfile, selectedProto, clientId, allowInsecureTls) {
        currentProfile.toAdGodHomeConfig(
            selectedProtocol = selectedProto,
            overrideClientId = clientId,
            overrideAllowInsecureTls = allowInsecureTls
        )
    }
    val endpointPreview = draftConfig.buildEndpoint()
    val canSync = draftConfig.effectiveApiUrls().isNotEmpty()
    val maskedToken = currentProfile.maskedToken()

    AlertDialog(
        onDismissRequest = { if (!isBusy) onDismiss() },
        icon = { Icon(Icons.Filled.Home, contentDescription = null, tint = AdGodColors.PrimaryGreen) },
        title = { Text(s.adGodHomeImportTitle) },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 460.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = s.adGodHomeImportWarning,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Text(
                    text = "${if (s.isZh) "服务器" else "Server"}: ${currentProfile.name}",
                    style = MaterialTheme.typography.titleMedium
                )
                if (currentProfile.host.isNotBlank()) {
                    Text(
                        text = "Host: ${currentProfile.host}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                if (currentProfile.apiUrl.isNotBlank()) {
                    Text(
                        text = "API: ${currentProfile.apiUrl}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                if (maskedToken != null) {
                    StatusPill(
                        text = "${s.adGodHomeTokenIncluded}: $maskedToken",
                        color = AdGodColors.TrackersAmber
                    )
                }

                Text(
                    text = if (s.isZh) "DNS 协议" else "DNS Protocol",
                    style = MaterialTheme.typography.labelLarge
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(DnsProtocol.DOH, DnsProtocol.DOT, DnsProtocol.DOQ, DnsProtocol.UDP).forEach { proto ->
                        FilterChip(
                            selected = selectedProto == proto,
                            onClick = { selectedProto = proto },
                            label = { Text(proto.name) }
                        )
                    }
                }

                Text(
                    text = "${if (s.isZh) "生效端点预览" else "Endpoint"}:\n${endpointPreview.ifBlank { "-" }}",
                    style = MaterialTheme.typography.labelSmall,
                    color = AdGodColors.PrimaryGreen
                )

                OutlinedTextField(
                    value = clientId,
                    onValueChange = { clientId = it },
                    label = { Text(s.adGodHomeClientIdLabel) },
                    isError = !cidValid,
                    supportingText = if (!cidValid) {
                        { Text(s.adGodHomeInvalidClientId) }
                    } else null,
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                        Text(s.adGodHomeAllowInsecureTls, style = MaterialTheme.typography.bodyLarge)
                        if (allowInsecureTls) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                Icon(
                                    Icons.Filled.Warning,
                                    contentDescription = null,
                                    tint = AdGodColors.TrackersAmber
                                )
                                Text(
                                    if (s.isZh) "仅建议可信局域网使用" else "Trusted LAN only",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = AdGodColors.TrackersAmber
                                )
                            }
                        }
                    }
                    Switch(
                        checked = allowInsecureTls,
                        onCheckedChange = { allowInsecureTls = it }
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Checkbox(
                        checked = syncRules && canSync,
                        onCheckedChange = { syncRules = it },
                        enabled = canSync && !isBusy
                    )
                    Text(
                        text = s.adGodHomeSyncRulesLabel,
                        style = MaterialTheme.typography.bodyMedium,
                        color = if (canSync) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedButton(
                        enabled = !isBusy && canSync,
                        onClick = {
                            scope.launch {
                                isBusy = true
                                probeIsError = false
                                probeStatus = if (s.isZh) "正在探测…" else "Probing…"
                                val res = AdGodHomeProbe.probeInfo(draftConfig)
                                res.fold(
                                    onSuccess = { info ->
                                        val discovered = AdGodHomeProbe.applyDiscoveredInfo(draftConfig, info)
                                        currentProfile = currentProfile.copy(
                                            name = info.name.ifBlank { currentProfile.name },
                                            version = info.version.ifBlank { currentProfile.version },
                                            dnsAddresses = currentProfile.dnsAddresses.copy(
                                                udp = info.dnsAddresses.udp ?: currentProfile.dnsAddresses.udp,
                                                tcp = info.dnsAddresses.tcp ?: currentProfile.dnsAddresses.tcp,
                                                doh = info.dnsAddresses.doh ?: currentProfile.dnsAddresses.doh,
                                                dot = info.dnsAddresses.dot ?: currentProfile.dnsAddresses.dot,
                                                doq = info.dnsAddresses.doq ?: currentProfile.dnsAddresses.doq
                                            )
                                        )
                                        val doqTag = if (info.doqSupported) "DoQ✓" else "DoQ×"
                                        probeStatus = "${discovered.lastKnownName} ${discovered.lastKnownVersion.orEmpty()} OK ($doqTag)"
                                    },
                                    onFailure = { err ->
                                        probeIsError = true
                                        probeStatus = if (s.isZh) "探测失败：${err.message}" else "Probe failed: ${err.message}"
                                    }
                                )
                                isBusy = false
                            }
                        }
                    ) { Text(s.adGodHomeProbeBtn) }
                    if (isBusy) CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
                }

                probeStatus?.let {
                    Text(
                        text = it,
                        style = MaterialTheme.typography.labelSmall,
                        color = if (probeIsError) AdGodColors.AdsRed else AdGodColors.PrimaryGreen
                    )
                }
                applyError?.let {
                    Text(
                        text = it,
                        style = MaterialTheme.typography.labelSmall,
                        color = AdGodColors.AdsRed
                    )
                }
            }
        },
        confirmButton = {
            Button(
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                enabled = !isBusy && cidValid && endpointPreview.isNotBlank(),
                onClick = {
                    val finalCfg = draftConfig.copy(enabled = true)
                    if (syncRules && canSync) {
                        scope.launch {
                            isBusy = true
                            applyError = null
                            val fetched = AdGodHomeProbe.fetchPortableConfigV1(finalCfg)
                            isBusy = false
                            fetched.fold(
                                onSuccess = { jsonText -> onConfirmApply(finalCfg, jsonText) },
                                onFailure = { err ->
                                    applyError = if (s.isZh) {
                                        "拉取规则失败：${err.message}（可取消勾选仅启用 DNS）"
                                    } else {
                                        "Rule sync failed: ${err.message}"
                                    }
                                }
                            )
                        }
                    } else {
                        onConfirmApply(finalCfg, null)
                    }
                }
            ) { Text(s.adGodHomeConfirmApply) }
        },
        dismissButton = {
            TextButton(enabled = !isBusy, onClick = onDismiss) { Text(s.cancel) }
        }
    )
}

@Preview(showBackground = true)
@Composable
private fun AdGodHomeImportDialogPreview() {
    AdGodTheme {
        AdGodHomeImportDialog(
            profile = AdGodHomeImportProfile(
                name = "Home NAS",
                host = "192.168.1.7",
                apiUrl = "https://192.168.1.7:8443",
                preferredProtocol = DnsProtocol.DOH,
                dnsAddresses = AdGodHomeImportDnsAddresses(
                    doh = "https://192.168.1.7:8443/dns-query",
                    dot = "tls://192.168.1.7:853",
                    doq = "quic://192.168.1.7:853",
                    udp = "192.168.1.7:53"
                ),
                clientId = "android-phone",
                allowInsecureTls = true,
                apiToken = "agh_readonly_12345678",
                syncConfig = true
            ),
            onDismiss = {},
            onConfirmApply = { _, _ -> }
        )
    }
}
