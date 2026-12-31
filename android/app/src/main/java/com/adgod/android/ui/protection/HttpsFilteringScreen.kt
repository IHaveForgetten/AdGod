package com.adgod.android.ui.protection

import android.content.Intent
import android.security.KeyChain
import android.widget.Toast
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.adgod.android.data.RootMagiskManager
import com.adgod.android.data.RootMagiskStatus
import com.adgod.android.data.RootManagerKind
import com.adgod.android.data.SystemCertTrustState
import com.adgod.android.ui.components.AdGodCard
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.StatusPill
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.net.cert.CaStatus
import com.adgod.core.net.cert.PinnedBypassEntry
import com.adgod.core.net.cert.PinnedBypassStore
import com.adgod.core.net.cert.RootCaManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HttpsFilteringScreen(
    settings: AppSettings,
    caManager: RootCaManager,
    pinnedBypassStore: PinnedBypassStore,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit,
    onExportMagiskZip: () -> Unit = {}
) {
    val s = appStrings()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var caStatus by remember { mutableStateOf<CaStatus?>(null) }
    var caError by remember { mutableStateOf<String?>(null) }
    var isCaBusy by remember { mutableStateOf(true) }
    var bypassList by remember { mutableStateOf<List<PinnedBypassEntry>>(emptyList()) }

    var rootStatus by remember { mutableStateOf<RootMagiskStatus?>(null) }
    var isRootBusy by remember { mutableStateOf(false) }
    var rootActionMessage by remember { mutableStateOf<String?>(null) }
    var rootActionIsError by remember { mutableStateOf(false) }
    var showRebootDialog by remember { mutableStateOf(false) }

    suspend fun refreshRootStatus() {
        isRootBusy = true
        rootStatus = runCatching { RootMagiskManager.inspectStatus(caManager) }
            .getOrElse { RootMagiskStatus(rootChecked = true, errorMessage = it.message) }
        isRootBusy = false
    }

    LaunchedEffect(Unit) {
        isCaBusy = true
        caError = null
        val loadedCa = withContext(Dispatchers.IO) { runCatching { caManager.status() } }
        loadedCa.onSuccess { caStatus = it }
            .onFailure { err -> caError = err.message ?: "CA unavailable" }
        bypassList = withContext(Dispatchers.IO) {
            runCatching { pinnedBypassStore.listAll() }.getOrDefault(emptyList())
        }
        // Passive load checks only system: entries in AndroidCAStore without prompting su.
        rootStatus = runCatching { RootMagiskManager.inspectSystemTrustOnly(caManager) }
            .getOrElse { RootMagiskStatus(errorMessage = it.message) }
        isCaBusy = false
    }

    Scaffold(topBar = { SubPageTopBar(title = s.httpsFiltering, onBack = onBack) }) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            item {
                AdGodCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                caStatus?.commonName ?: "AdGod Personal Root CA",
                                style = MaterialTheme.typography.titleMedium
                            )
                            if (isCaBusy) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(18.dp),
                                    strokeWidth = 2.dp,
                                    color = AdGodColors.PrimaryGreen
                                )
                            }
                        }
                        when {
                            caError != null -> Text(
                                text = if (s.isZh) "证书初始化失败：$caError" else "CA init error: $caError",
                                style = MaterialTheme.typography.bodyMedium,
                                color = AdGodColors.AdsRed
                            )
                            caStatus != null -> Text(
                                text = if (s.isZh) "SHA-256 指纹：${caStatus!!.fingerprintSha256.take(47)}…"
                                else "SHA-256: ${caStatus!!.fingerprintSha256.take(47)}…",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            else -> Text(
                                text = if (s.isZh) "正在后台加载或生成本地根证书…" else "Loading local Root CA in background…",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Text(
                            if (s.isZh) "提示：Android 7+ 非 Root 环境下仅 Firefox 等支持用户 CA 的浏览器默认信任本地证书；已 Root 设备可通过下方 Magisk 模块安装至系统证书区。"
                            else "Note: On non-rooted Android 7+, only user-CA-friendly browsers (e.g. Firefox) trust this cert. Rooted devices can install it as a system CA via Magisk below.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Button(
                                enabled = !isCaBusy,
                                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                                onClick = {
                                    scope.launch {
                                        isCaBusy = true
                                        caError = null
                                        val derRes = withContext(Dispatchers.IO) { runCatching { caManager.exportCertDer() } }
                                        isCaBusy = false
                                        derRes.onSuccess { der ->
                                            runCatching {
                                                val intent = KeyChain.createInstallIntent().apply {
                                                    putExtra(KeyChain.EXTRA_CERTIFICATE, der)
                                                    putExtra(KeyChain.EXTRA_NAME, "AdGod Personal Root CA")
                                                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                                                }
                                                context.startActivity(intent)
                                            }.onFailure { err ->
                                                Toast.makeText(
                                                    context,
                                                    if (s.isZh) "无法打开证书安装器：${err.message}" else "Cannot open cert installer: ${err.message}",
                                                    Toast.LENGTH_SHORT
                                                ).show()
                                            }
                                        }.onFailure { err ->
                                            caError = err.message ?: "Export failed"
                                        }
                                    }
                                }
                            ) { Text(if (s.isZh) "安装用户证书" else "Install User CA") }
                            OutlinedButton(
                                enabled = !isCaBusy && !isRootBusy,
                                onClick = {
                                    scope.launch {
                                        isCaBusy = true
                                        caError = null
                                        val res = withContext(Dispatchers.IO) {
                                            runCatching {
                                                caManager.regenerate()
                                                caManager.status()
                                            }
                                        }
                                        res.onSuccess {
                                            caStatus = it
                                            if (rootStatus?.rootChecked == true) {
                                                refreshRootStatus()
                                            } else {
                                                rootStatus = runCatching { RootMagiskManager.inspectSystemTrustOnly(caManager) }
                                                    .getOrElse { err -> RootMagiskStatus(errorMessage = err.message) }
                                            }
                                        }.onFailure { err -> caError = err.message ?: "Regenerate failed" }
                                        isCaBusy = false
                                    }
                                }
                            ) { Text(if (s.isZh) "重新生成" else "Regenerate") }
                        }
                    }
                }
            }

            // Root / Magisk System Certificate section
            item {
                val rs = rootStatus
                val stateBadge = when {
                    rs?.trustState == SystemCertTrustState.TRUSTED_ACTIVE -> s.sysCaStateActive to AdGodColors.PrimaryGreen
                    rs?.modulePendingRemove == true -> s.sysCaStatePendingRemove to AdGodColors.AdsRed
                    rs?.moduleDisabled == true -> s.sysCaStateDisabled to AdGodColors.TrackersAmber
                    rs?.trustState == SystemCertTrustState.INSTALLED_PENDING_REBOOT && rs.modulePendingUpdate ->
                        s.sysCaStatePendingUpdate to AdGodColors.TrackersAmber
                    rs?.trustState == SystemCertTrustState.INSTALLED_PENDING_REBOOT -> s.sysCaStatePendingReboot to AdGodColors.TrackersAmber
                    rs?.trustState == SystemCertTrustState.CERT_CHANGED_UPDATE_REQUIRED -> s.sysCaStateCertChanged to AdGodColors.AdsRed
                    else -> s.sysCaStateNotInstalled to MaterialTheme.colorScheme.onSurfaceVariant
                }
                val managerLabel = when {
                    rs?.rootChecked != true -> if (s.isZh) "未检测 Root" else "Root unchecked"
                    rs.rootManager == RootManagerKind.MAGISK -> "Magisk ${rs.managerVersion.orEmpty()}".trim()
                    rs.rootManager == RootManagerKind.SUKISU -> "KernelSU (SukiSU) ${rs.managerVersion.orEmpty()}".trim()
                    rs.rootManager == RootManagerKind.KERNELSU -> "KernelSU ${rs.managerVersion.orEmpty()}".trim()
                    rs.rootManager == RootManagerKind.APATCH -> "APatch ${rs.managerVersion.orEmpty()}".trim()
                    rs.rootManager == RootManagerKind.GENERIC_ROOT -> if (s.isZh) "通用 Root" else "Generic Root"
                    else -> if (s.isZh) "未检测到 Root" else "Not rooted"
                }

                AdGodCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(s.sysCaTitle, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                            if (isRootBusy) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(18.dp),
                                    strokeWidth = 2.dp,
                                    color = AdGodColors.PrimaryGreen
                                )
                            }
                        }
                        Text(
                            s.sysCaDesc,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )

                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            StatusPill(text = stateBadge.first, color = stateBadge.second)
                            StatusPill(
                                text = "$managerLabel · API ${rs?.androidApiLevel ?: android.os.Build.VERSION.SDK_INT}",
                                color = if (rs?.rootAvailable == true) AdGodColors.PrimaryGreen else MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        if (!rs?.expectedHashFileName.isNullOrBlank()) {
                            Text(
                                text = "${if (s.isZh) "系统证书文件名" else "System cert file"}: ${rs!!.expectedHashFileName}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        if (rs?.trustState == SystemCertTrustState.TRUSTED_ACTIVE) {
                            Text(
                                text = s.sysCaActiveHint,
                                style = MaterialTheme.typography.labelSmall,
                                color = AdGodColors.PrimaryGreen
                            )
                        } else if (rs?.userCertInstalled == true) {
                            Text(
                                text = s.sysCaUserOnlyHint,
                                style = MaterialTheme.typography.labelSmall,
                                color = AdGodColors.TrackersAmber
                            )
                        }
                        if (rs?.trustState != SystemCertTrustState.TRUSTED_ACTIVE && rs?.rootChecked != true) {
                            Text(
                                text = s.sysCaTapCheckHint,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        } else if (rs.rootChecked && !rs.rootAvailable) {
                            Text(
                                text = s.sysCaNotRootedHint,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Button(
                                enabled = !isRootBusy && !isCaBusy && rs?.rootAvailable == true,
                                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                                onClick = {
                                    scope.launch {
                                        isRootBusy = true
                                        rootActionMessage = null
                                        rootActionIsError = false
                                        val res = RootMagiskManager.installOrUpdateModule(context, caManager)
                                        res.onSuccess { msg ->
                                            rootActionMessage = msg
                                            refreshRootStatus()
                                            showRebootDialog = true
                                        }.onFailure { err ->
                                            rootActionIsError = true
                                            rootActionMessage = err.message ?: "Install failed"
                                        }
                                        isRootBusy = false
                                    }
                                }
                            ) { Text(s.sysCaInstallBtn) }

                            if (rs?.rootAvailable == true && rs.moduleInstalled) {
                                OutlinedButton(
                                    enabled = !isRootBusy && !isCaBusy,
                                    onClick = {
                                        scope.launch {
                                            isRootBusy = true
                                            rootActionMessage = null
                                            rootActionIsError = false
                                            val res = RootMagiskManager.uninstallModule()
                                            res.onSuccess { msg ->
                                                rootActionMessage = msg
                                                refreshRootStatus()
                                                showRebootDialog = true
                                            }.onFailure { err ->
                                                rootActionIsError = true
                                                rootActionMessage = err.message ?: "Uninstall failed"
                                            }
                                            isRootBusy = false
                                        }
                                    }
                                ) { Text(s.sysCaUninstallBtn, color = AdGodColors.AdsRed) }
                            }

                            OutlinedButton(
                                enabled = !isCaBusy,
                                onClick = onExportMagiskZip
                            ) { Text(s.sysCaExportZipBtn) }

                            TextButton(
                                enabled = !isRootBusy && !isCaBusy,
                                onClick = { scope.launch { refreshRootStatus() } }
                            ) { Text(if (rs?.rootChecked == true) s.sysCaRefreshBtn else s.sysCaCheckBtn) }
                        }

                        rootActionMessage?.takeIf { it.isNotBlank() }?.let { msg ->
                            Text(
                                text = msg,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (rootActionIsError) AdGodColors.AdsRed else MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        rs?.errorMessage?.takeIf { it.isNotBlank() }?.let { err ->
                            Text(
                                text = err,
                                style = MaterialTheme.typography.labelSmall,
                                color = AdGodColors.AdsRed
                            )
                        }
                    }
                }
            }

            item {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    SwitchRow(
                        if (s.isZh) "启用 HTTPS 解密过滤" else "Enable HTTPS filtering",
                        settings.https.enabled
                    ) { v -> onUpdateSettings { it.copy(https = it.https.copy(enabled = v)) } }
                    AdGodHairlineDivider()
                    SwitchRow(
                        if (s.isZh) "仅对兼容用户 CA 的浏览器解密" else "Browsers-only mode",
                        settings.https.browsersOnly
                    ) { v -> onUpdateSettings { it.copy(https = it.https.copy(browsersOnly = v)) } }
                    AdGodHairlineDivider()
                    SwitchRow(
                        if (s.isZh) "启用内置银行/支付/GMS 排除名单" else "Built-in banking & GMS exclusions",
                        settings.https.useBuiltinExclusions
                    ) { v -> onUpdateSettings { it.copy(https = it.https.copy(useBuiltinExclusions = v)) } }
                    AdGodHairlineDivider()
                    SwitchRow(
                        if (s.isZh) "握手失败 2 次自动跳过（证书锁定学习）" else "Auto-bypass pinned certs (2 failures)",
                        settings.https.bypassPinnedCerts
                    ) { v -> onUpdateSettings { it.copy(https = it.https.copy(bypassPinnedCerts = v)) } }
                    AdGodHairlineDivider()
                    SwitchRow(
                        if (s.isZh) "阻断 UDP 443 (QUIC) 回落 HTTPS" else "Block UDP 443 (QUIC)",
                        settings.https.blockQuicForFilteredApps
                    ) { v -> onUpdateSettings { it.copy(https = it.https.copy(blockQuicForFilteredApps = v)) } }
                }
            }

            item {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        if (s.isZh) "自动学习的证书锁定透传 (${bypassList.size})" else "Auto-learned pinned bypasses (${bypassList.size})",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    if (bypassList.isNotEmpty()) {
                        TextButton(onClick = {
                            scope.launch(Dispatchers.IO) {
                                runCatching { pinnedBypassStore.clear() }
                                bypassList = emptyList()
                            }
                        }) { Text(s.clear) }
                    }
                }
            }
            itemsIndexed(
                items = bypassList,
                key = { idx, item -> "${item.host}|${item.packageName}#$idx" }
            ) { idx, item ->
                Column(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                        Text(item.host, style = MaterialTheme.typography.bodyLarge)
                        if (item.packageName.isNotEmpty()) {
                            Text(item.packageName, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                    if (idx < bypassList.lastIndex) AdGodHairlineDivider()
                }
            }
        }
    }

    if (showRebootDialog) {
        AlertDialog(
            onDismissRequest = { showRebootDialog = false },
            title = { Text(s.sysCaRebootTitle) },
            text = { Text(s.sysCaRebootBody) },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        showRebootDialog = false
                        scope.launch {
                            RootMagiskManager.rebootDevice().onFailure { err ->
                                Toast.makeText(
                                    context,
                                    err.message ?: "Reboot failed",
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        }
                    }
                ) { Text(s.sysCaRebootNow) }
            },
            dismissButton = {
                TextButton(onClick = { showRebootDialog = false }) { Text(s.sysCaRebootLater) }
            }
        )
    }
}

@Composable
private fun SwitchRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, modifier = Modifier.weight(1f).padding(end = 12.dp), style = MaterialTheme.typography.bodyLarge)
        AdGodSwitch(checked = checked, onCheckedChange = onChange)
    }
}
