package com.adgod.android.ui.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.PieChart
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.adgod.android.AppContainer
import com.adgod.android.EngineStatus
import com.adgod.android.ui.components.AdGodAppManagementIcon
import com.adgod.android.ui.components.AdGodHairlineDivider
import com.adgod.android.ui.home.HomeScreen
import com.adgod.android.ui.log.FilteringLogScreen
import com.adgod.android.ui.onboarding.OnboardingScreen
import com.adgod.android.ui.protection.AdBlockerScreen
import com.adgod.android.ui.protection.AdGodHomeImportDialog
import com.adgod.android.ui.protection.AppManagementScreen
import com.adgod.android.ui.protection.BrowsingSecurityScreen
import com.adgod.android.ui.protection.DnsProtectionScreen
import com.adgod.android.ui.protection.HttpsFilteringScreen
import com.adgod.android.ui.protection.ProtectionScreen
import com.adgod.android.ui.protection.StealthScreen
import com.adgod.android.ui.settings.ProxyConflictScreen
import com.adgod.android.ui.settings.SettingsScreen
import com.adgod.android.ui.stats.StatisticsScreen
import com.adgod.android.ui.theme.AdGodColors
import com.adgod.android.ui.theme.appStrings
import com.adgod.core.model.AdGodHomeConfig
import com.adgod.core.model.AdGodHomeImportProfile
import com.adgod.core.model.CrossPlatformConfigCodec
import com.adgod.core.model.StatRange
import com.adgod.core.model.StatisticsBundle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val TOP_LEVEL_ROUTES = setOf("home", "protection", "apps", "stats", "settings")

@Composable
fun AdGodRootApp(
    container: AppContainer,
    initialRoute: String? = null,
    pendingHomeImport: AdGodHomeImportProfile? = null,
    onOpenHomeImportProfile: (AdGodHomeImportProfile) -> Unit = {},
    onDismissHomeImport: () -> Unit = {},
    onRequestStartProtection: () -> Unit,
    onRequestNotificationPermission: () -> Unit,
    onChangeLanguage: (String) -> Unit,
    onExportConfig: () -> Unit,
    onImportConfig: () -> Unit,
    onExportMagiskZip: () -> Unit = {}
) {
    val settings by container.settingsRepository.settings.collectAsState()
    val runtime by container.runtime.collectAsState()
    val logs by container.logBus.events.collectAsState()
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val s = appStrings()

    fun applyHomeImport(newHomeConfig: AdGodHomeConfig, syncRulesJson: String?) {
        container.updateSettingsAndReload { cur ->
            val withHome = cur.copy(
                dns = cur.dns.copy(
                    enabled = true,
                    adGodHome = newHomeConfig.copy(enabled = true)
                )
            )
            if (syncRulesJson.isNullOrBlank()) {
                withHome
            } else {
                val merged = CrossPlatformConfigCodec.importFromSchemaV1(syncRulesJson, withHome)
                merged.copy(
                    dns = merged.dns.copy(
                        enabled = true,
                        adGodHome = newHomeConfig.copy(enabled = true)
                    ),
                    appPolicies = cur.appPolicies,
                    outboundProxy = cur.outboundProxy,
                    https = cur.https
                )
            }
        }
        onDismissHomeImport()
        scope.launch {
            val msg = if (syncRulesJson != null) {
                if (s.isZh) "已启用 AdGod Home 并同步过滤规则" else "AdGod Home enabled & rules synced"
            } else {
                if (s.isZh) "已启用 AdGod Home DNS" else "AdGod Home DNS enabled"
            }
            snackbarHostState.showSnackbar(msg)
        }
    }

    if (pendingHomeImport != null) {
        AdGodHomeImportDialog(
            profile = pendingHomeImport,
            onDismiss = onDismissHomeImport,
            onConfirmApply = ::applyHomeImport
        )
    }

    if (!settings.general.onboardingCompleted) {
        OnboardingScreen(
            settings = settings,
            detectedProxies = runtime.detectedProxyApps,
            onUpdateSettings = container::updateSettingsAndReload,
            onChangeLanguage = onChangeLanguage,
            onRequestPermissions = onRequestNotificationPermission,
            onFinish = {
                container.settingsRepository.update { it.copy(general = it.general.copy(onboardingCompleted = true)) }
            }
        )
        return
    }

    val navController = rememberNavController()
    val backStack by navController.currentBackStackEntryAsState()
    val currentRoute = backStack?.destination?.route ?: "home"
    val showBottomBar = currentRoute in TOP_LEVEL_ROUTES

    fun navigateSafe(route: String) {
        runCatching {
            if (navController.currentDestination?.route == route) return
            navController.navigate(route) {
                launchSingleTop = true
            }
        }
    }

    fun navigateTab(route: String) {
        runCatching {
            navController.navigate(route) {
                popUpTo(navController.graph.findStartDestination().id) {
                    saveState = true
                }
                launchSingleTop = true
                restoreState = true
            }
        }
    }

    fun popBackSafe() {
        runCatching {
            if (navController.previousBackStackEntry != null) {
                navController.popBackStack()
            }
        }
    }

    LaunchedEffect(initialRoute) {
        if (!initialRoute.isNullOrBlank() && initialRoute != "home") {
            navigateSafe(initialRoute)
        }
    }

    var selectedRange by remember { mutableStateOf(StatRange.H24) }
    var queriedBundle by remember { mutableStateOf<StatisticsBundle?>(null) }
    LaunchedEffect(selectedRange, runtime.stats24h) {
        queriedBundle = if (selectedRange == StatRange.H24) {
            runtime.stats24h
        } else {
            withContext(Dispatchers.IO) {
                runCatching { container.statsStore.queryBundle(selectedRange) }
                    .getOrDefault(StatisticsBundle(range = selectedRange.wireValue))
            }
        }
    }
    val currentBundle = if (selectedRange == StatRange.H24) {
        runtime.stats24h
    } else {
        queriedBundle ?: StatisticsBundle(range = selectedRange.wireValue)
    }

    fun toggleModule(key: String, on: Boolean) {
        container.updateSettingsAndReload { cur ->
            when (key) {
                "adblocker" -> cur.copy(adBlocker = cur.adBlocker.copy(enabled = on))
                "dns" -> cur.copy(dns = cur.dns.copy(enabled = on))
                "stealth" -> cur.copy(stealth = cur.stealth.copy(enabled = on))
                "security" -> cur.copy(browsingSecurity = cur.browsingSecurity.copy(enabled = on))
                "https" -> cur.copy(https = cur.https.copy(enabled = on))
                else -> cur
            }
        }
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            if (showBottomBar) {
                AdGodBottomBar(
                    currentRoute = currentRoute,
                    onSelectTab = ::navigateTab
                )
            }
        }
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = "home",
            modifier = Modifier.padding(innerPadding)
        ) {
            composable("home") {
                HomeScreen(
                    settings = settings,
                    runtime = runtime,
                    onToggleProtection = {
                        val active = runtime.status == EngineStatus.RUNNING ||
                            runtime.status == EngineStatus.LOCAL_PROXY_RUNNING
                        if (active) container.stopProtectionService() else onRequestStartProtection()
                    },
                    onToggleModule = ::toggleModule,
                    onUpdateAll = { scope.launch { container.updateAllSubscriptions() } },
                    onOpenFilteringLog = { navigateSafe("filtering_log") },
                    onOpenStats = { navigateTab("stats") },
                    onOpenModule = { route -> navigateSafe(route) }
                )
            }
            composable("protection") {
                ProtectionScreen(
                    settings = settings,
                    runtime = runtime,
                    onToggleModule = ::toggleModule,
                    onNavigate = ::navigateSafe
                )
            }
            composable("apps") {
                AppManagementScreen(
                    settings = settings,
                    appsRepo = container.installedAppsRepo,
                    isTopLevel = true,
                    onUpdateSettings = container::updateSettingsAndReload,
                    onBack = ::popBackSafe
                )
            }
            composable("stats") {
                StatisticsScreen(
                    bundle = currentBundle,
                    selectedRange = selectedRange,
                    onSelectRange = { selectedRange = it },
                    onClearStats = {
                        scope.launch(Dispatchers.IO) {
                            runCatching { container.statsStore.clear() }
                            container.refreshStatsNow()
                            queriedBundle = StatisticsBundle(range = selectedRange.wireValue)
                        }
                    },
                    onOpenFilteringLog = { navigateSafe("filtering_log") }
                )
            }
            composable("settings") {
                SettingsScreen(
                    settings = settings,
                    onUpdateSettings = container::updateSettingsAndReload,
                    onChangeLanguage = onChangeLanguage,
                    onOpenProxyConflict = { navigateSafe("proxy_conflict") },
                    onExportConfig = onExportConfig,
                    onImportConfig = onImportConfig,
                    onRerunOnboarding = {
                        container.settingsRepository.update { it.copy(general = it.general.copy(onboardingCompleted = false)) }
                    },
                    webDavClient = container.webDavClient,
                    onWebDavSave = { wd ->
                        container.settingsRepository.update { it.copy(webdav = wd) }
                    },
                    onWebDavBackup = { draft -> container.performWebDavBackup(draft) },
                    onWebDavRestore = { fileName, pwd, draft ->
                        container.restoreWebDavBackup(fileName, pwd, draft)
                    },
                    onWebDavSync = { draft, pwdOverride ->
                        container.performWebDavSync(draft, pwdOverride)
                    },
                    onWebDavResetSyncBaseline = {
                        container.resetWebDavSyncBaseline()
                    }
                )
            }
            composable("adblocker") {
                AdBlockerScreen(
                    settings = settings,
                    isUpdating = runtime.isUpdatingFilters,
                    onUpdateAll = { scope.launch { container.updateAllSubscriptions() } },
                    onUpdateSettings = container::updateSettingsAndReload,
                    onBack = ::popBackSafe
                )
            }
            composable("dns") {
                DnsProtectionScreen(
                    settings = settings,
                    cacheSize = runtime.dnsCacheSize,
                    dnsRuleCount = runtime.dnsRuleCount,
                    upstreamClient = container.dnsUpstreamClient,
                    onClearCache = {
                        container.dnsCache.clear()
                        container.refreshStatsNow()
                    },
                    onUpdateSettings = container::updateSettingsAndReload,
                    onOpenHomeImportProfile = onOpenHomeImportProfile,
                    onImportConfigFile = onImportConfig,
                    onBack = ::popBackSafe
                )
            }
            composable("stealth") {
                StealthScreen(
                    settings = settings,
                    onUpdateSettings = container::updateSettingsAndReload,
                    onBack = ::popBackSafe
                )
            }
            composable("security") {
                BrowsingSecurityScreen(
                    settings = settings,
                    threatCount = runtime.threatCount,
                    engine = container.browsingSecurityEngine,
                    onUpdateThreats = { scope.launch { container.updateAllSubscriptions() } },
                    onUpdateSettings = container::updateSettingsAndReload,
                    onBack = ::popBackSafe
                )
            }
            composable("https") {
                HttpsFilteringScreen(
                    settings = settings,
                    caManager = container.caManager,
                    pinnedBypassStore = container.pinnedBypassStore,
                    onUpdateSettings = container::updateSettingsAndReload,
                    onExportMagiskZip = onExportMagiskZip,
                    onBack = ::popBackSafe
                )
            }
            composable("filtering_log") {
                FilteringLogScreen(
                    events = logs,
                    onBlockDomain = { domain ->
                        container.addQuickRule("||$domain^", comment = "Added from Filtering Log")
                        scope.launch { snackbarHostState.showSnackbar("||$domain^") }
                    },
                    onAllowDomain = { domain ->
                        container.allowDomain(domain)
                        scope.launch { snackbarHostState.showSnackbar("Allowed $domain") }
                    },
                    onClearLogs = { container.logBus.clear() },
                    onBack = ::popBackSafe
                )
            }
            composable("proxy_conflict") {
                ProxyConflictScreen(
                    settings = settings,
                    detectedProxies = runtime.detectedProxyApps,
                    outboundDialer = container.outboundDialer,
                    onUpdateSettings = container::updateSettingsAndReload,
                    onBack = ::popBackSafe
                )
            }
        }
    }
}

/**
 * Official AdGuard for Android v4.16-style 5-tab flat bottom navigation bar:
 * Home | Protection | App management | Statistics | Settings
 * Outlined icons + centered short green indicator bar on the active tab (no M3 oval pill).
 */
@Composable
private fun AdGodBottomBar(
    currentRoute: String,
    onSelectTab: (String) -> Unit
) {
    val s = appStrings()
    val inactiveColor = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.72f)
    val activeColor = AdGodColors.PrimaryGreen

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(MaterialTheme.colorScheme.background)
            .windowInsetsPadding(WindowInsets.navigationBars)
    ) {
        AdGodHairlineDivider()
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(58.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically
        ) {
            BottomTabItem(
                selected = currentRoute == "home",
                label = s.navHome,
                onClick = { onSelectTab("home") },
                modifier = Modifier.weight(1f)
            ) {
                Icon(
                    imageVector = Icons.Outlined.Home,
                    contentDescription = s.navHome,
                    tint = if (currentRoute == "home") activeColor else inactiveColor,
                    modifier = Modifier.size(24.dp)
                )
            }
            BottomTabItem(
                selected = currentRoute == "protection",
                label = s.navProtection,
                onClick = { onSelectTab("protection") },
                modifier = Modifier.weight(1f)
            ) {
                Icon(
                    imageVector = Icons.Outlined.Shield,
                    contentDescription = s.navProtection,
                    tint = if (currentRoute == "protection") activeColor else inactiveColor,
                    modifier = Modifier.size(24.dp)
                )
            }
            BottomTabItem(
                selected = currentRoute == "apps",
                label = s.appManagement,
                onClick = { onSelectTab("apps") },
                modifier = Modifier.weight(1f)
            ) {
                AdGodAppManagementIcon(
                    color = if (currentRoute == "apps") activeColor else inactiveColor,
                    size = 23.dp,
                    strokeWidth = 1.7.dp
                )
            }
            BottomTabItem(
                selected = currentRoute == "stats",
                label = s.navStats,
                onClick = { onSelectTab("stats") },
                modifier = Modifier.weight(1f)
            ) {
                Icon(
                    imageVector = Icons.Outlined.PieChart,
                    contentDescription = s.navStats,
                    tint = if (currentRoute == "stats") activeColor else inactiveColor,
                    modifier = Modifier.size(24.dp)
                )
            }
            BottomTabItem(
                selected = currentRoute == "settings",
                label = s.navSettings,
                onClick = { onSelectTab("settings") },
                modifier = Modifier.weight(1f)
            ) {
                Icon(
                    imageVector = Icons.Outlined.Settings,
                    contentDescription = s.navSettings,
                    tint = if (currentRoute == "settings") activeColor else inactiveColor,
                    modifier = Modifier.size(24.dp)
                )
            }
        }
    }
}

@Composable
private fun BottomTabItem(
    selected: Boolean,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: @Composable () -> Unit
) {
    Box(
        modifier = modifier
            .height(58.dp)
            .semantics { contentDescription = label }
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick
            ),
        contentAlignment = Alignment.Center
    ) {
        icon()
        Spacer(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 0.dp)
                .width(30.dp)
                .height(3.dp)
                .clip(RoundedCornerShape(topStart = 2.dp, topEnd = 2.dp))
                .background(if (selected) AdGodColors.PrimaryGreen else Color.Transparent)
        )
    }
}
