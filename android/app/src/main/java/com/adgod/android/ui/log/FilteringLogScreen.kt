package com.adgod.android.ui.log

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.adgod.android.ui.components.AdGodCard
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodSearchBar
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.FilterLogEvent
import com.adgod.core.model.LogStatus
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun FilteringLogScreen(
    events: List<FilterLogEvent>,
    onBlockDomain: (String) -> Unit,
    onAllowDomain: (String) -> Unit,
    onClearLogs: () -> Unit,
    onBack: () -> Unit
) {
    val s = appStrings()
    var query by remember { mutableStateOf("") }
    var filterMode by remember { mutableIntStateOf(0) } // 0=all,1=blocked,2=allowed,3=threat,4=dns
    var selected by remember { mutableStateOf<FilterLogEvent?>(null) }
    val timeFmt = remember { SimpleDateFormat("HH:mm:ss", Locale.getDefault()) }

    val filtered = remember(events, query, filterMode) {
        events.filter { ev ->
            val qMatch = query.isBlank() ||
                ev.domain.contains(query, ignoreCase = true) ||
                ev.appName.contains(query, ignoreCase = true) ||
                ev.rule.orEmpty().contains(query, ignoreCase = true)
            val mMatch = when (filterMode) {
                1 -> ev.status == LogStatus.BLOCKED
                2 -> ev.status == LogStatus.ALLOWED || ev.status == LogStatus.MODIFIED
                3 -> ev.status == LogStatus.THREAT
                4 -> ev.protocol.equals("DNS", true) || ev.protocol.equals("DOH", true) ||
                    ev.protocol.equals("DOT", true) || ev.protocol.equals("DOQ", true)
                else -> true
            }
            qMatch && mMatch
        }
    }

    Scaffold(
        topBar = {
            SubPageTopBar(
                title = s.filteringLog,
                onBack = onBack,
                actions = {
                    IconButton(onClick = onClearLogs) {
                        Icon(Icons.Filled.DeleteSweep, contentDescription = s.clear)
                    }
                }
            )
        }
    ) { padding ->
        Column(modifier = Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background)) {
            Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                AdGodSearchBar(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = s.search
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(selected = filterMode == 0, onClick = { filterMode = 0 }, label = { Text(if (s.isZh) "全部" else "All") })
                    FilterChip(selected = filterMode == 1, onClick = { filterMode = 1 }, label = { Text(if (s.isZh) "已拦截" else "Blocked") })
                    FilterChip(selected = filterMode == 2, onClick = { filterMode = 2 }, label = { Text(if (s.isZh) "已放行" else "Allowed") })
                    FilterChip(selected = filterMode == 3, onClick = { filterMode = 3 }, label = { Text(s.threatsBlocked) })
                    FilterChip(selected = filterMode == 4, onClick = { filterMode = 4 }, label = { Text("DNS") })
                }
            }

            LazyColumn(
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (filtered.isEmpty()) {
                    item {
                        Text(s.noData, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
                    }
                }
                itemsIndexed(
                    items = filtered,
                    key = { idx, ev -> "${ev.id}#$idx" }
                ) { idx, ev ->
                    val dotColor = when (ev.status) {
                        LogStatus.BLOCKED -> AdGodColors.AdsRed
                        LogStatus.THREAT -> AdGodColors.ThreatsPurple
                        LogStatus.MODIFIED -> AdGodColors.TrackersAmber
                        LogStatus.BYPASSED -> MaterialTheme.colorScheme.onSurfaceVariant
                        LogStatus.ALLOWED -> AdGodColors.PrimaryGreen
                    }
                    AdGodCard(onClick = { selected = ev }) {
                        Row(modifier = Modifier.fillMaxWidth().padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(9.dp).clip(CircleShape).background(dotColor))
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(ev.domain.ifBlank { ev.url }, style = MaterialTheme.typography.titleMedium)
                                Text(
                                    "${ev.appName} · ${ev.protocol} ${ev.method} · ${timeFmt.format(Date(ev.timestampMs))}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                ev.rule?.let {
                                    Text(it, style = MaterialTheme.typography.labelSmall, color = dotColor)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    selected?.let { ev ->
        ModalBottomSheet(onDismissRequest = { selected = null }) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(ev.domain.ifBlank { ev.url }, style = MaterialTheme.typography.titleLarge)
                Text("${ev.protocol} ${ev.method} · ${ev.status.name} · ${ev.durationMs} ms", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text("${s.apps}: ${ev.appName} (${ev.packageName})", style = MaterialTheme.typography.bodyMedium)
                Text("${s.companies}: ${ev.company} (${ev.category})", style = MaterialTheme.typography.bodyMedium)
                ev.rule?.let { Text("Rule: $it", style = MaterialTheme.typography.bodyMedium) }
                ev.filterList?.let { Text("List: $it", style = MaterialTheme.typography.bodyMedium) }
                if (ev.stealthActions.isNotEmpty()) {
                    Text("Stealth: ${ev.stealthActions.joinToString("; ")}", style = MaterialTheme.typography.labelSmall)
                }
                Spacer(Modifier.height(6.dp))
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = {
                            if (ev.domain.isNotBlank()) onBlockDomain(ev.domain)
                            selected = null
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = AdGodColors.AdsRed),
                        modifier = Modifier.weight(1f)
                    ) { Text(s.block) }
                    OutlinedButton(
                        onClick = {
                            if (ev.domain.isNotBlank()) onAllowDomain(ev.domain)
                            selected = null
                        },
                        modifier = Modifier.weight(1f)
                    ) { Text(s.allow) }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }
}

@androidx.compose.ui.tooling.preview.Preview(showBackground = true)
@Composable
private fun FilteringLogScreenPreview() {
    com.adgod.android.ui.theme.AdGodTheme {
        FilteringLogScreen(
            events = listOf(
                FilterLogEvent(
                    protocol = "DNS",
                    method = "A",
                    url = "dns://doubleclick.net",
                    domain = "doubleclick.net",
                    status = LogStatus.BLOCKED,
                    appName = "Browser",
                    rule = "||doubleclick.net^"
                )
            ),
            onBlockDomain = {},
            onAllowDomain = {},
            onClearLogs = {},
            onBack = {}
        )
    }
}
