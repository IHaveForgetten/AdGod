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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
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
import com.adgod.core.engine.BrowsingSecurityEngine
import com.adgod.core.model.AppSettings

@Composable
fun BrowsingSecurityScreen(
    settings: AppSettings,
    threatCount: Int,
    engine: BrowsingSecurityEngine,
    onUpdateThreats: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit
) {
    val s = appStrings()
    var bypasses by remember { mutableStateOf(engine.listTempBypasses()) }

    Scaffold(topBar = { SubPageTopBar(title = s.browsingSecurity, onBack = onBack) }) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            item {
                AdGodCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(
                            if (s.isZh) "当前威胁库共 $threatCount 条域名/规则" else "$threatCount active threat indicators",
                            style = MaterialTheme.typography.titleMedium
                        )
                        settings.browsingSecurity.lastUpdated?.let {
                            Text(if (s.isZh) "上次更新：$it" else "Last updated: $it", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Button(
                            onClick = onUpdateThreats,
                            colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.PrimaryGreen)
                        ) { Text(if (s.isZh) "立即更新威胁库" else "Update threat list") }
                    }
                }
            }
            item {
                AdGodCard {
                    Row(modifier = Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(if (s.isZh) "拦截时显示安全通知" else "Notify on threat block", style = MaterialTheme.typography.titleMedium)
                        }
                        AdGodSwitch(
                            checked = settings.browsingSecurity.notifyOnBlock,
                            onCheckedChange = { v -> onUpdateSettings { it.copy(browsingSecurity = it.browsingSecurity.copy(notifyOnBlock = v)) } }
                        )
                    }
                }
            }
            item {
                Text(
                    if (s.isZh) "15 分钟临时放行列表" else "15-minute temporary bypasses",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            if (bypasses.isEmpty()) {
                item {
                    Text(s.noData, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(8.dp))
                }
            } else {
                itemsIndexed(
                    items = bypasses,
                    key = { idx, entry -> "${entry.domain}#$idx" }
                ) { _, entry ->
                    AdGodCard {
                        Row(modifier = Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(entry.domain, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                            IconButton(onClick = {
                                engine.removeTempBypass(entry.domain)
                                bypasses = engine.listTempBypasses()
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
