package com.adgod.android.ui.protection

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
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
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.AdGodCard
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.FilterCategory
import com.adgod.core.model.FilterSubscription
import com.adgod.core.model.UserRuleEntry
import java.util.UUID

@Composable
fun AdBlockerScreen(
    settings: AppSettings,
    isUpdating: Boolean,
    onUpdateAll: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit
) {
    val s = appStrings()
    var tab by remember { mutableIntStateOf(0) }
    var showAddSub by remember { mutableStateOf(false) }
    var showAddRule by remember { mutableStateOf(false) }
    var showAddAllow by remember { mutableStateOf(false) }

    Scaffold(
        topBar = {
            SubPageTopBar(
                title = s.adBlocker,
                onBack = onBack,
                actions = {
                    if (tab == 0) {
                        IconButton(onClick = onUpdateAll, enabled = !isUpdating) {
                            if (isUpdating) CircularProgressIndicator(modifier = Modifier.padding(8.dp), strokeWidth = 2.dp)
                            else Icon(Icons.Filled.Refresh, contentDescription = s.updateAll)
                        }
                        IconButton(onClick = { showAddSub = true }) {
                            Icon(Icons.Filled.Add, contentDescription = s.add)
                        }
                    } else if (tab == 1) {
                        IconButton(onClick = { showAddRule = true }) {
                            Icon(Icons.Filled.Add, contentDescription = s.add)
                        }
                    } else {
                        IconButton(onClick = { showAddAllow = true }) {
                            Icon(Icons.Filled.Add, contentDescription = s.add)
                        }
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .background(MaterialTheme.colorScheme.background)
        ) {
            TabRow(selectedTabIndex = tab) {
                Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text(if (s.isZh) "过滤器订阅" else "Subscriptions") })
                Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text(if (s.isZh) "用户规则" else "User rules") })
                Tab(selected = tab == 2, onClick = { tab = 2 }, text = { Text(if (s.isZh) "白名单" else "Allowlist") })
            }

            when (tab) {
                0 -> LazyColumn(
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    itemsIndexed(
                        items = settings.adBlocker.subscriptions,
                        key = { idx, sub -> "${sub.id}#$idx" }
                    ) { _, sub ->
                        AdGodCard {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(14.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(sub.name, style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        sub.description.ifBlank { sub.url },
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                    val meta = buildString {
                                        append(sub.category.name)
                                        if (sub.ruleCount > 0) append(" · ${sub.ruleCount} rules")
                                        sub.lastUpdated?.let { append(" · $it") }
                                        sub.lastError?.let { append(" · Error: $it") }
                                    }
                                    Text(meta, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                                if (!sub.builtin) {
                                    IconButton(onClick = {
                                        onUpdateSettings { cur ->
                                            cur.copy(adBlocker = cur.adBlocker.copy(subscriptions = cur.adBlocker.subscriptions.filterNot { it.id == sub.id }))
                                        }
                                    }) {
                                        Icon(Icons.Filled.Delete, contentDescription = null)
                                    }
                                }
                                AdGodSwitch(
                                    checked = sub.enabled,
                                    onCheckedChange = { enabled ->
                                        onUpdateSettings { cur ->
                                            cur.copy(
                                                adBlocker = cur.adBlocker.copy(
                                                    subscriptions = cur.adBlocker.subscriptions.map {
                                                        if (it.id == sub.id) it.copy(enabled = enabled) else it
                                                    }
                                                )
                                            )
                                        }
                                    }
                                )
                            }
                        }
                    }
                }

                1 -> LazyColumn(
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (settings.adBlocker.userRules.isEmpty()) {
                        item {
                            Text(
                                if (s.isZh) "暂无自定义规则，点击右上角 + 添加（如 ||ads.example.com^）" else "No user rules yet. Tap + to add one.",
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(16.dp)
                            )
                        }
                    }
                    itemsIndexed(
                        items = settings.adBlocker.userRules,
                        key = { idx, entry -> "${entry.id}#$idx" }
                    ) { _, entry ->
                        AdGodCard {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(entry.rule, style = MaterialTheme.typography.bodyLarge)
                                    entry.comment?.takeIf { it.isNotBlank() }?.let {
                                        Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                }
                                AdGodSwitch(
                                    checked = entry.enabled,
                                    onCheckedChange = { on ->
                                        onUpdateSettings { cur ->
                                            cur.copy(
                                                adBlocker = cur.adBlocker.copy(
                                                    userRules = cur.adBlocker.userRules.map {
                                                        if (it.id == entry.id) it.copy(enabled = on) else it
                                                    }
                                                )
                                            )
                                        }
                                    }
                                )
                                IconButton(onClick = {
                                    onUpdateSettings { cur ->
                                        cur.copy(adBlocker = cur.adBlocker.copy(userRules = cur.adBlocker.userRules.filterNot { it.id == entry.id }))
                                    }
                                }) {
                                    Icon(Icons.Filled.Delete, contentDescription = null)
                                }
                            }
                        }
                    }
                }

                else -> LazyColumn(
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    item {
                        AdGodCard {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(14.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(if (s.isZh) "反向白名单模式" else "Invert allowlist", style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        if (s.isZh) "开启后仅对列表内域名执行广告拦截" else "Filter ads only on listed domains",
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                                AdGodSwitch(
                                    checked = settings.adBlocker.allowlistInverted,
                                    onCheckedChange = { inv ->
                                        onUpdateSettings { cur ->
                                            cur.copy(adBlocker = cur.adBlocker.copy(allowlistInverted = inv))
                                        }
                                    }
                                )
                            }
                        }
                    }
                    itemsIndexed(
                        items = settings.adBlocker.allowlist,
                        key = { idx, domain -> "$domain#$idx" }
                    ) { _, domain ->
                        AdGodCard {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(domain, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                                IconButton(onClick = {
                                    onUpdateSettings { cur ->
                                        cur.copy(adBlocker = cur.adBlocker.copy(allowlist = cur.adBlocker.allowlist.filterNot { it == domain }))
                                    }
                                }) {
                                    Icon(Icons.Filled.Delete, contentDescription = null)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showAddSub) {
        var name by remember { mutableStateOf("") }
        var url by remember { mutableStateOf("https://") }
        AlertDialog(
            onDismissRequest = { showAddSub = false },
            title = { Text(if (s.isZh) "添加订阅列表" else "Add subscription") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = name, onValueChange = { name = it }, label = { Text(if (s.isZh) "名称" else "Name") })
                    OutlinedTextField(value = url, onValueChange = { url = it }, label = { Text("URL") })
                }
            },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        if (name.isNotBlank() && url.startsWith("http")) {
                            onUpdateSettings { cur ->
                                cur.copy(
                                    adBlocker = cur.adBlocker.copy(
                                        subscriptions = cur.adBlocker.subscriptions + FilterSubscription(
                                            id = "custom-${UUID.randomUUID().toString().take(8)}",
                                            name = name.trim(),
                                            category = FilterCategory.CUSTOM,
                                            url = url.trim(),
                                            enabled = true
                                        )
                                    )
                                )
                            }
                            showAddSub = false
                        }
                    }
                ) { Text(s.add) }
            },
            dismissButton = { TextButton(onClick = { showAddSub = false }) { Text(s.cancel) } }
        )
    }

    if (showAddRule) {
        var rule by remember { mutableStateOf("") }
        var comment by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showAddRule = false },
            title = { Text(if (s.isZh) "添加用户规则" else "Add user rule") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = rule, onValueChange = { rule = it }, label = { Text("||ads.example.com^") })
                    OutlinedTextField(value = comment, onValueChange = { comment = it }, label = { Text(if (s.isZh) "备注（可选）" else "Comment (optional)") })
                }
            },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        if (rule.isNotBlank()) {
                            onUpdateSettings { cur ->
                                cur.copy(
                                    adBlocker = cur.adBlocker.copy(
                                        userRules = listOf(
                                            UserRuleEntry(
                                                id = UUID.randomUUID().toString(),
                                                rule = rule.trim(),
                                                enabled = true,
                                                comment = comment.trim().ifEmpty { null }
                                            )
                                        ) + cur.adBlocker.userRules
                                    )
                                )
                            }
                            showAddRule = false
                        }
                    }
                ) { Text(s.add) }
            },
            dismissButton = { TextButton(onClick = { showAddRule = false }) { Text(s.cancel) } }
        )
    }

    if (showAddAllow) {
        var domain by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showAddAllow = false },
            title = { Text(if (s.isZh) "添加白名单域名" else "Add allowlist domain") },
            text = {
                OutlinedTextField(value = domain, onValueChange = { domain = it }, label = { Text("example.com") })
            },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen),
                    onClick = {
                        val clean = domain.trim().lowercase()
                        if (clean.contains('.')) {
                            onUpdateSettings { cur ->
                                cur.copy(adBlocker = cur.adBlocker.copy(allowlist = (cur.adBlocker.allowlist + clean).distinct()))
                            }
                            showAddAllow = false
                        }
                    }
                ) { Text(s.add) }
            },
            dismissButton = { TextButton(onClick = { showAddAllow = false }) { Text(s.cancel) } }
        )
    }
}
