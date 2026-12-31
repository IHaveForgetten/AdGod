package com.adgod.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CloudUpload
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material.icons.outlined.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.StatusPill
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.WebDavPaths
import com.adgod.core.model.WebDavRemoteBackup
import com.adgod.core.model.WebDavSettings
import com.adgod.core.net.webdav.WebDavClient
import com.adgod.core.net.webdav.WebDavUploadResult
import kotlinx.coroutines.launch
import java.util.Locale

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun WebDavBackupSection(
    webdav: WebDavSettings,
    webDavClient: WebDavClient,
    onSaveSettings: (WebDavSettings) -> Unit,
    onPerformBackup: suspend (WebDavSettings) -> Result<WebDavUploadResult>,
    onRestoreBackup: suspend (fileName: String, decryptionPassword: String?, draft: WebDavSettings) -> Result<String>
) {
    val s = appStrings()
    val scope = rememberCoroutineScope()

    // Keep user form edits isolated from background status metadata updates.
    var enabled by remember { mutableStateOf(webdav.enabled) }
    var serverUrl by remember { mutableStateOf(webdav.serverUrl) }
    var username by remember { mutableStateOf(webdav.username) }
    var password by remember { mutableStateOf(webdav.password) }
    var showPassword by remember { mutableStateOf(false) }
    var remoteDir by remember { mutableStateOf(webdav.remoteDir) }
    var allowInsecureTls by remember { mutableStateOf(webdav.allowInsecureTls) }
    var encryptionPassword by remember { mutableStateOf(webdav.encryptionPassword) }
    var showEncPassword by remember { mutableStateOf(false) }
    var autoBackupEnabled by remember { mutableStateOf(webdav.autoBackupEnabled) }
    var intervalHoursText by remember { mutableStateOf(webdav.autoBackupIntervalHours.toString()) }
    var maxBackupsText by remember { mutableStateOf(webdav.maxRemoteBackups.toString()) }

    var isBusy by remember { mutableStateOf(false) }
    var feedback by remember { mutableStateOf<String?>(null) }
    var feedbackIsError by remember { mutableStateOf(false) }
    var remoteBackups by remember { mutableStateOf<List<WebDavRemoteBackup>>(emptyList()) }
    var hasLoadedList by remember { mutableStateOf(false) }

    var restoreTarget by remember { mutableStateOf<WebDavRemoteBackup?>(null) }
    var deleteTarget by remember { mutableStateOf<WebDavRemoteBackup?>(null) }

    fun buildValidatedDraft(): Result<WebDavSettings> = runCatching {
        val cleanUrl = if (serverUrl.isBlank() && !enabled) {
            ""
        } else {
            WebDavPaths.normalizeServerUrl(serverUrl).getOrThrow()
        }
        val cleanDir = WebDavPaths.normalizeRemoteDir(remoteDir).getOrThrow()
        val interval = intervalHoursText.trim().toIntOrNull()?.takeIf { it >= 1 }
            ?: error(if (s.isZh) "备份间隔必须为 >= 1 的整数小时" else "Interval must be an integer >= 1 hour")
        val maxKeep = maxBackupsText.trim().toIntOrNull()?.takeIf { it in 0..WebDavPaths.MAX_REMOTE_BACKUPS_LIMIT }
            ?: error(if (s.isZh) "保留份数范围须为 0..100" else "Retention count must be 0..100")

        webdav.copy(
            enabled = enabled,
            serverUrl = cleanUrl,
            username = username.trim(),
            password = password,
            remoteDir = cleanDir,
            allowInsecureTls = allowInsecureTls,
            encryptionPassword = encryptionPassword,
            autoBackupEnabled = autoBackupEnabled,
            autoBackupIntervalHours = interval,
            maxRemoteBackups = maxKeep
        )
    }

    fun buildActionDraft(): Result<WebDavSettings> = runCatching {
        val cleanUrl = WebDavPaths.normalizeServerUrl(serverUrl).getOrThrow()
        val cleanDir = WebDavPaths.normalizeRemoteDir(remoteDir).getOrThrow()
        val interval = intervalHoursText.trim().toIntOrNull()?.takeIf { it >= 1 } ?: 24
        val maxKeep = maxBackupsText.trim().toIntOrNull()?.takeIf { it in 0..WebDavPaths.MAX_REMOTE_BACKUPS_LIMIT }
            ?: error(if (s.isZh) "保留份数范围须为 0..100" else "Retention count must be 0..100")

        webdav.copy(
            enabled = enabled,
            serverUrl = cleanUrl,
            username = username.trim(),
            password = password,
            remoteDir = cleanDir,
            allowInsecureTls = allowInsecureTls,
            encryptionPassword = encryptionPassword,
            autoBackupEnabled = autoBackupEnabled,
            autoBackupIntervalHours = interval,
            maxRemoteBackups = maxKeep
        )
    }

    fun setStatus(message: String, isError: Boolean = false) {
        feedback = message
        feedbackIsError = isError
    }

    restoreTarget?.let { target ->
        WebDavRestoreConfirmDialog(
            backup = target,
            localEncryptionPassword = encryptionPassword,
            onDismiss = { restoreTarget = null },
            onConfirm = { decryptPassword ->
                restoreTarget = null
                scope.launch {
                    val draft = buildActionDraft().getOrElse {
                        setStatus(it.message ?: "Invalid WebDAV settings", isError = true)
                        return@launch
                    }
                    isBusy = true
                    onRestoreBackup(target.fileName, decryptPassword, draft).fold(
                        onSuccess = { sourceApp ->
                            setStatus(
                                if (s.isZh) "已从 ${target.fileName} ($sourceApp) 恢复配置"
                                else "Restored from ${target.fileName} ($sourceApp)"
                            )
                        },
                        onFailure = { err ->
                            setStatus(
                                if (s.isZh) "恢复失败：${err.message}" else "Restore failed: ${err.message}",
                                isError = true
                            )
                        }
                    )
                    isBusy = false
                }
            }
        )
    }

    deleteTarget?.let { target ->
        WebDavDeleteConfirmDialog(
            backup = target,
            onDismiss = { deleteTarget = null },
            onConfirm = {
                deleteTarget = null
                scope.launch {
                    val draft = buildActionDraft().getOrElse {
                        setStatus(it.message ?: "Invalid WebDAV settings", isError = true)
                        return@launch
                    }
                    isBusy = true
                    webDavClient.deleteBackup(draft, target.fileName).fold(
                        onSuccess = {
                            remoteBackups = remoteBackups.filterNot { it.fileName == target.fileName }
                            setStatus(
                                if (s.isZh) "已删除 ${target.fileName}" else "Deleted ${target.fileName}"
                            )
                        },
                        onFailure = { err ->
                            setStatus(
                                if (s.isZh) "删除失败：${err.message}" else "Delete failed: ${err.message}",
                                isError = true
                            )
                        }
                    )
                    isBusy = false
                }
            }
        )
    }

    // Flat hairline-integrated section matching AdGuard for Android v4.x Settings aesthetic
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Icon(
                Icons.Outlined.CloudUpload,
                contentDescription = null,
                tint = AdGodColors.PrimaryGreen,
                modifier = Modifier.size(24.dp)
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(s.webDavTitle, style = MaterialTheme.typography.titleMedium)
                Text(
                    s.webDavSubtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            if (isBusy) {
                CircularProgressIndicator(
                    modifier = Modifier.size(18.dp),
                    strokeWidth = 2.dp,
                    color = AdGodColors.PrimaryGreen
                )
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(s.webDavEnable, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            AdGodSwitch(checked = enabled, onCheckedChange = { enabled = it })
        }

        OutlinedTextField(
            value = serverUrl,
            onValueChange = { serverUrl = it },
            label = { Text(s.webDavServerUrl) },
            placeholder = { Text("https://dav.jianguoyun.com/dav") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = username,
            onValueChange = { username = it },
            label = { Text(s.webDavUsername) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = password,
            onValueChange = { password = it },
            label = { Text(s.webDavPassword) },
            singleLine = true,
            visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
            trailingIcon = {
                IconButton(onClick = { showPassword = !showPassword }) {
                    Icon(
                        if (showPassword) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility,
                        contentDescription = null
                    )
                }
            },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = remoteDir,
            onValueChange = { remoteDir = it },
            label = { Text(s.webDavRemoteDir) },
            placeholder = { Text("/AdGod") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = encryptionPassword,
            onValueChange = { encryptionPassword = it },
            label = { Text(s.webDavEncryptionPassword) },
            supportingText = { Text(s.webDavEncryptionHint) },
            singleLine = true,
            visualTransformation = if (showEncPassword) VisualTransformation.None else PasswordVisualTransformation(),
            trailingIcon = {
                IconButton(onClick = { showEncPassword = !showEncPassword }) {
                    Icon(
                        if (showEncPassword) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility,
                        contentDescription = null
                    )
                }
            },
            modifier = Modifier.fillMaxWidth()
        )

        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                Text(s.webDavAllowInsecureTls, style = MaterialTheme.typography.bodyLarge)
                if (allowInsecureTls) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            Icons.Outlined.Warning,
                            contentDescription = null,
                            tint = AdGodColors.TrackersAmber,
                            modifier = Modifier.size(14.dp)
                        )
                        Text(
                            if (s.isZh) "仅建议可信局域网使用" else "Trusted LAN only",
                            style = MaterialTheme.typography.labelSmall,
                            color = AdGodColors.TrackersAmber
                        )
                    }
                }
            }
            AdGodSwitch(checked = allowInsecureTls, onCheckedChange = { allowInsecureTls = it })
        }

        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(s.webDavAutoBackup, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            AdGodSwitch(checked = autoBackupEnabled, onCheckedChange = { autoBackupEnabled = it })
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = intervalHoursText,
                onValueChange = { intervalHoursText = it },
                label = { Text(s.webDavIntervalHours) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            OutlinedTextField(
                value = maxBackupsText,
                onValueChange = { maxBackupsText = it },
                label = { Text(s.webDavMaxBackups) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
        }

        if (webdav.lastBackupAt != null || webdav.lastBackupStatus != null) {
            val ok = webdav.lastBackupStatus == "ok"
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                StatusPill(
                    text = if (ok) "OK" else if (webdav.lastBackupStatus == "error") "ERR" else "-",
                    color = if (ok) AdGodColors.PrimaryGreen else AdGodColors.AdsRed
                )
                Text(
                    text = "${s.webDavLastBackup}: ${webdav.lastBackupAt ?: "-"}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            webdav.lastBackupError?.takeIf { it.isNotBlank() }?.let { err ->
                Text(
                    text = err,
                    style = MaterialTheme.typography.labelSmall,
                    color = AdGodColors.AdsRed
                )
            }
        }

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Button(
                enabled = !isBusy,
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                onClick = {
                    buildValidatedDraft().fold(
                        onSuccess = { valid ->
                            serverUrl = valid.serverUrl
                            remoteDir = valid.remoteDir
                            onSaveSettings(valid)
                            setStatus(if (s.isZh) "已保存 WebDAV 设置" else "WebDAV settings saved")
                        },
                        onFailure = { err -> setStatus(err.message ?: "Invalid settings", isError = true) }
                    )
                }
            ) { Text(s.save) }

            OutlinedButton(
                enabled = !isBusy,
                onClick = {
                    scope.launch {
                        val draft = buildActionDraft().getOrElse {
                            setStatus(it.message ?: "Invalid settings", isError = true)
                            return@launch
                        }
                        isBusy = true
                        setStatus(if (s.isZh) "正在测试连接…" else "Testing connection…")
                        webDavClient.testConnection(draft).fold(
                            onSuccess = {
                                setStatus(if (s.isZh) "连接成功" else "Connection OK")
                            },
                            onFailure = { err ->
                                setStatus(
                                    if (s.isZh) "连接失败：${err.message}" else "Connection failed: ${err.message}",
                                    isError = true
                                )
                            }
                        )
                        isBusy = false
                    }
                }
            ) { Text(s.webDavTestConnection) }

            Button(
                enabled = !isBusy,
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                onClick = {
                    scope.launch {
                        val draft = buildActionDraft().getOrElse {
                            setStatus(it.message ?: "Invalid settings", isError = true)
                            return@launch
                        }
                        serverUrl = draft.serverUrl
                        remoteDir = draft.remoteDir
                        onSaveSettings(draft)
                        isBusy = true
                        setStatus(if (s.isZh) "正在上传备份…" else "Uploading backup…")
                        onPerformBackup(draft).fold(
                            onSuccess = { res ->
                                val prunedNote = if (res.prunedFiles.isNotEmpty()) {
                                    if (s.isZh) "（已清理 ${res.prunedFiles.size} 份旧备份）"
                                    else " (pruned ${res.prunedFiles.size})"
                                } else ""
                                setStatus(
                                    if (s.isZh) "备份成功：${res.fileName}$prunedNote"
                                    else "Backed up: ${res.fileName}$prunedNote"
                                )
                                webDavClient.listBackups(draft).onSuccess { list ->
                                    remoteBackups = list
                                    hasLoadedList = true
                                }
                            },
                            onFailure = { err ->
                                setStatus(
                                    if (s.isZh) "备份失败：${err.message}" else "Backup failed: ${err.message}",
                                    isError = true
                                )
                            }
                        )
                        isBusy = false
                    }
                }
            ) { Text(s.webDavBackupNow) }

            OutlinedButton(
                enabled = !isBusy,
                onClick = {
                    scope.launch {
                        val draft = buildActionDraft().getOrElse {
                            setStatus(it.message ?: "Invalid settings", isError = true)
                            return@launch
                        }
                        isBusy = true
                        webDavClient.listBackups(draft).fold(
                            onSuccess = { list ->
                                remoteBackups = list
                                hasLoadedList = true
                                setStatus(
                                    if (s.isZh) "已加载 ${list.size} 份云端备份" else "Loaded ${list.size} backups"
                                )
                            },
                            onFailure = { err ->
                                setStatus(
                                    if (s.isZh) "列表加载失败：${err.message}" else "List failed: ${err.message}",
                                    isError = true
                                )
                            }
                        )
                        isBusy = false
                    }
                }
            ) { Text(s.webDavRefreshList) }
        }

        feedback?.let {
            Text(
                text = it,
                style = MaterialTheme.typography.labelSmall,
                color = if (feedbackIsError) AdGodColors.AdsRed else AdGodColors.PrimaryGreen
            )
        }

        AdGodHairlineDivider(modifier = Modifier.padding(vertical = 2.dp))

        if (remoteBackups.isEmpty()) {
            Text(
                text = if (hasLoadedList && !s.isZh) "No remote backups found in this folder."
                else if (hasLoadedList) "当前远程目录暂无备份文件"
                else s.webDavEmptyList,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                remoteBackups.forEachIndexed { idx, backup ->
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            text = backup.fileName,
                            style = MaterialTheme.typography.bodySmall,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            StatusPill(
                                text = when (backup.sourceApp) {
                                    "desktop" -> "Desktop"
                                    "home" -> "Home"
                                    else -> "Android"
                                },
                                color = AdGodColors.PrimaryGreen
                            )
                            if (backup.encrypted) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Icon(
                                        Icons.Outlined.Lock,
                                        contentDescription = null,
                                        tint = AdGodColors.TrackersAmber,
                                        modifier = Modifier.size(12.dp)
                                    )
                                    Spacer(Modifier.width(2.dp))
                                    StatusPill(text = s.webDavEncryptedBadge, color = AdGodColors.TrackersAmber)
                                }
                            } else {
                                StatusPill(text = s.webDavPlainBadge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            Text(
                                text = formatWebDavBytes(backup.sizeBytes) + (backup.lastModified?.let { " · $it" } ?: ""),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.align(Alignment.CenterVertically)
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
                                enabled = !isBusy,
                                onClick = { restoreTarget = backup }
                            ) { Text(s.webDavRestore) }
                            TextButton(
                                enabled = !isBusy,
                                onClick = { deleteTarget = backup }
                            ) {
                                Icon(
                                    Icons.Outlined.Delete,
                                    contentDescription = null,
                                    tint = AdGodColors.AdsRed,
                                    modifier = Modifier.size(16.dp)
                                )
                                Spacer(Modifier.width(4.dp))
                                Text(s.webDavDelete, color = AdGodColors.AdsRed)
                            }
                        }
                        if (idx < remoteBackups.lastIndex) AdGodHairlineDivider()
                    }
                }
            }
        }
    }
}

@Composable
fun WebDavRestoreConfirmDialog(
    backup: WebDavRemoteBackup,
    localEncryptionPassword: String,
    onDismiss: () -> Unit,
    onConfirm: (decryptionPassword: String?) -> Unit
) {
    val s = appStrings()
    var overridePassword by remember(backup) { mutableStateOf("") }
    var showPwd by remember { mutableStateOf(false) }
    val needsManualPassword = backup.encrypted && localEncryptionPassword.isEmpty()
    val effectivePassword = overridePassword.ifEmpty { localEncryptionPassword }
    val canConfirm = !backup.encrypted || effectivePassword.isNotEmpty()

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(s.webDavRestoreTitle) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(backup.fileName, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                Text(
                    s.webDavRestoreWarning,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                if (backup.encrypted) {
                    Text(
                        text = if (needsManualPassword) s.webDavDecryptPasswordRequired
                        else if (s.isZh) "将默认使用已填加密密码，也可在此输入其他解密密码"
                        else "Uses saved encryption password by default, or enter another below",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (needsManualPassword) AdGodColors.TrackersAmber else MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = overridePassword,
                        onValueChange = { overridePassword = it },
                        label = { Text(s.webDavDecryptPasswordLabel) },
                        singleLine = true,
                        visualTransformation = if (showPwd) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            IconButton(onClick = { showPwd = !showPwd }) {
                                Icon(
                                    if (showPwd) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility,
                                    contentDescription = null
                                )
                            }
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        },
        confirmButton = {
            Button(
                enabled = canConfirm,
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                onClick = { onConfirm(effectivePassword.takeIf { it.isNotEmpty() }) }
            ) { Text(s.webDavRestore) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(s.cancel) }
        }
    )
}

@Composable
fun WebDavDeleteConfirmDialog(
    backup: WebDavRemoteBackup,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit
) {
    val s = appStrings()
    AlertDialog(
        onDismissRequest = onDismiss,
        icon = { Icon(Icons.Outlined.Warning, contentDescription = null, tint = AdGodColors.AdsRed) },
        title = { Text(s.webDavDeleteTitle) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(s.webDavDeleteWarning, style = MaterialTheme.typography.bodyMedium)
                Text(backup.fileName, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.Medium)
            }
        },
        confirmButton = {
            Button(
                colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.AdsRed),
                onClick = onConfirm
            ) { Text(s.webDavDelete) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(s.cancel) }
        }
    )
}

private fun formatWebDavBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> String.format(Locale.US, "%.2f MB", bytes / (1024.0 * 1024.0))
    bytes >= 1024L -> String.format(Locale.US, "%.1f KB", bytes / 1024.0)
    else -> "$bytes B"
}

@Preview(showBackground = true)
@Composable
private fun WebDavBackupSectionPreview() {
    AdGodTheme {
        Column(modifier = Modifier.padding(12.dp)) {
            WebDavBackupSection(
                webdav = WebDavSettings(
                    enabled = true,
                    serverUrl = "https://nas.local:5006/dav",
                    remoteDir = "/AdGod",
                    lastBackupAt = "2026-12-27T14:00:00Z",
                    lastBackupStatus = "ok"
                ),
                webDavClient = WebDavClient(),
                onSaveSettings = {},
                onPerformBackup = { Result.failure(IllegalStateException("preview")) },
                onRestoreBackup = { _, _, _ -> Result.success("android") }
            )
            Spacer(Modifier.height(4.dp))
        }
    }
}
