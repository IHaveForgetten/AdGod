package com.adgod.android.ui.protection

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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.adgod.android.data.InstalledAppInfo
import com.adgod.android.data.InstalledAppsRepository
import com.adgod.android.ui.components.AdGodAppManagementIcon
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.components.AdGodListRow
import com.adgod.android.ui.components.AdGodScreenHeader
import com.adgod.android.ui.components.AdGodSearchBar
import com.adgod.android.ui.components.AdGodSwitch
import com.adgod.android.ui.components.StatusPill
import com.adgod.android.ui.components.SubPageTopBar
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AppSettings
import com.adgod.core.model.ManagedAppPolicy
import kotlin.math.abs

private val AVATAR_COLORS = listOf(
    Color(0xFF67B279),
    Color(0xFF4F8CC9),
    Color(0xFFE59A38),
    Color(0xFF9C7BEA),
    Color(0xFFE05A47),
    Color(0xFF3DA5A8)
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun AppManagementScreen(
    settings: AppSettings,
    appsRepo: InstalledAppsRepository,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onBack: () -> Unit,
    isTopLevel: Boolean = false
) {
    val s = appStrings()
    var apps by remember { mutableStateOf<List<InstalledAppInfo>>(emptyList()) }
    var search by remember { mutableStateOf("") }
    var filterTab by remember { mutableIntStateOf(0) } // 0=user, 1=system, 2=excluded
    var selectedApp by remember { mutableStateOf<InstalledAppInfo?>(null) }

    LaunchedEffect(Unit) {
        apps = runCatching { appsRepo.loadAllApps() }.getOrDefault(emptyList())
    }

    val policyMap = remember(settings.appPolicies) { settings.appPolicies.associateBy { it.packageName } }
    val filtered = remember(apps, search, filterTab, policyMap) {
        apps.filter { app ->
            val matchesQuery = search.isBlank() ||
                app.appName.contains(search, ignoreCase = true) ||
                app.packageName.contains(search, ignoreCase = true)
            val policy = policyMap[app.packageName]
            val matchesTab = when (filterTab) {
                0 -> !app.isSystemApp
                1 -> app.isSystemApp
                else -> policy?.excludeFromVpn == true || app.isKnownProxy
            }
            matchesQuery && matchesTab
        }
    }

    val content: @Composable (Modifier) -> Unit = { mod ->
        Column(
            modifier = mod
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background)
        ) {
            if (isTopLevel) {
                AdGodScreenHeader(
                    title = s.appManagement,
                    subtitle = if (s.isZh) "管理应用联网权限与流量过滤规则" else "App permissions and filtering",
                    iconContent = {
                        AdGodAppManagementIcon(
                            color = AdGodColors.PrimaryGreen,
                            size = 34.dp,
                            strokeWidth = 2.dp
                        )
                    }
                )
            }

            Column(
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                AdGodSearchBar(
                    value = search,
                    onValueChange = { search = it },
                    placeholder = s.search
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(
                        0 to if (s.isZh) "用户应用" else "User apps",
                        1 to if (s.isZh) "系统应用" else "System",
                        2 to if (s.isZh) "代理/已排除" else "Proxy / Excluded"
                    ).forEach { (idx, label) ->
                        FilterChip(
                            selected = filterTab == idx,
                            onClick = { filterTab = idx },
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

            AdGodHairlineDivider(modifier = Modifier.padding(top = 4.dp))

            LazyColumn(modifier = Modifier.fillMaxSize()) {
                if (filtered.isEmpty()) {
                    item {
                        Box(
                            modifier = Modifier.fillMaxWidth().padding(32.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(s.noData, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
                itemsIndexed(
                    items = filtered,
                    key = { idx, app -> "${app.packageName}#$idx" }
                ) { idx, app ->
                    val policy = policyMap[app.packageName] ?: ManagedAppPolicy(
                        packageName = app.packageName,
                        appName = app.appName,
                        isSystemApp = app.isSystemApp,
                        filterHttps = app.isUserCaBrowser
                    )
                    val initial = app.appName.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "?"
                    val avatarColor = AVATAR_COLORS[abs(app.packageName.hashCode()) % AVATAR_COLORS.size]
                    val subtitleText = buildString {
                        append(app.packageName)
                        if (policy.excludeFromVpn) append(if (s.isZh) " · 已排除 VPN" else " · VPN excluded")
                        else if (!policy.filterTraffic) append(if (s.isZh) " · 已停用过滤" else " · Bypassed")
                        if (policy.filterHttps) append(" · HTTPS")
                    }

                    AdGodListRow(
                        title = app.appName,
                        subtitle = subtitleText,
                        leadingContent = {
                            Box(
                                modifier = Modifier
                                    .size(36.dp)
                                    .clip(CircleShape)
                                    .background(avatarColor.copy(alpha = 0.16f)),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = initial,
                                    color = avatarColor,
                                    fontWeight = FontWeight.SemiBold,
                                    style = MaterialTheme.typography.titleMedium
                                )
                            }
                        },
                        trailingContent = if (app.isKnownProxy) {
                            { StatusPill(if (s.isZh) "代理" else "Proxy", AdGodColors.TrackersAmber) }
                        } else null,
                        showChevron = true,
                        showDivider = idx < filtered.lastIndex,
                        onClick = { selectedApp = app }
                    )
                }
            }
        }
    }

    if (isTopLevel) {
        content(Modifier)
    } else {
        Scaffold(topBar = { SubPageTopBar(title = s.appManagement, onBack = onBack) }) { padding ->
            content(Modifier.padding(padding))
        }
    }

    selectedApp?.let { app ->
        val current = policyMap[app.packageName] ?: ManagedAppPolicy(
            packageName = app.packageName,
            appName = app.appName,
            isSystemApp = app.isSystemApp,
            filterHttps = app.isUserCaBrowser
        )
        fun savePolicy(next: ManagedAppPolicy) {
            onUpdateSettings { cur ->
                val list = cur.appPolicies.filterNot { it.packageName == app.packageName } + next
                cur.copy(appPolicies = list)
            }
        }

        ModalBottomSheet(onDismissRequest = { selectedApp = null }) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Text(app.appName, style = MaterialTheme.typography.headlineMedium)
                Text(app.packageName, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                AdGodHairlineDivider()

                PolicySwitch(if (s.isZh) "排除出 VPN（防代理冲突）" else "Exclude from VPN", current.excludeFromVpn) {
                    savePolicy(current.copy(excludeFromVpn = it))
                }
                PolicySwitch(if (s.isZh) "启用流量过滤" else "Filter app traffic", current.filterTraffic) {
                    savePolicy(current.copy(filterTraffic = it))
                }
                PolicySwitch(if (s.isZh) "允许 Wi-Fi 联网" else "Allow Wi-Fi", current.allowWifi) {
                    savePolicy(current.copy(allowWifi = it))
                }
                PolicySwitch(if (s.isZh) "允许移动数据联网" else "Allow Cellular", current.allowCellular) {
                    savePolicy(current.copy(allowCellular = it))
                }
                PolicySwitch(if (s.isZh) "允许熄屏联网" else "Allow when screen off", current.allowScreenOff) {
                    savePolicy(current.copy(allowScreenOff = it))
                }
                PolicySwitch(if (s.isZh) "启用 HTTPS 过滤（需信任用户 CA）" else "HTTPS filtering (requires user CA)", current.filterHttps) {
                    savePolicy(current.copy(filterHttps = it))
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }
}

@Composable
private fun PolicySwitch(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(label, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        AdGodSwitch(checked = checked, onCheckedChange = onChange)
    }
}
