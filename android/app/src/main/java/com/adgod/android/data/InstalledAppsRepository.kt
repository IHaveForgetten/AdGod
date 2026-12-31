package com.adgod.android.data

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.drawable.Drawable
import com.adgod.core.engine.BuiltinExclusions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.concurrent.ConcurrentHashMap

data class InstalledAppInfo(
    val packageName: String,
    val appName: String,
    val uid: Int,
    val isSystemApp: Boolean,
    val isKnownProxy: Boolean,
    val isUserCaBrowser: Boolean,
    val icon: Drawable? = null
)

class InstalledAppsRepository(
    private val context: Context
) {
    private val pm: PackageManager = context.packageManager
    private val uidToApp = ConcurrentHashMap<Int, Pair<String, String>>()

    @Volatile
    private var cachedApps: List<InstalledAppInfo> = emptyList()

    suspend fun loadAllApps(forceRefresh: Boolean = false): List<InstalledAppInfo> = withContext(Dispatchers.IO) {
        if (!forceRefresh && cachedApps.isNotEmpty()) return@withContext cachedApps
        val ownPkg = context.packageName
        val apps = runCatching {
            @Suppress("DEPRECATION")
            pm.getInstalledApplications(PackageManager.GET_META_DATA)
        }.getOrDefault(emptyList())

        val result = apps
            .filter { it.packageName != ownPkg }
            .distinctBy { it.packageName }
            .map { info ->
                val label = runCatching { pm.getApplicationLabel(info).toString() }
                    .getOrDefault(info.packageName)
                val isSystem = (info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
                    (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
                val isProxy = info.packageName in BuiltinExclusions.KNOWN_PROXY_PACKAGES
                val isBrowser = info.packageName in BuiltinExclusions.USER_CA_FRIENDLY_BROWSERS
                uidToApp[info.uid] = label to info.packageName
                InstalledAppInfo(
                    packageName = info.packageName,
                    appName = label,
                    uid = info.uid,
                    isSystemApp = isSystem,
                    isKnownProxy = isProxy,
                    isUserCaBrowser = isBrowser,
                    icon = null
                )
            }
            .sortedWith(compareBy<InstalledAppInfo> { !it.isKnownProxy }.thenBy { it.isSystemApp }.thenBy { it.appName.lowercase() })

        cachedApps = result
        result
    }

    fun resolveByUid(uid: Int): Pair<String, String> {
        if (uid <= 0) return "System" to "android"
        uidToApp[uid]?.let { return it }
        val pkg = runCatching { pm.getPackagesForUid(uid)?.firstOrNull() }.getOrNull()
            ?: return "UID $uid" to ""
        val label = runCatching {
            val ai = pm.getApplicationInfo(pkg, 0)
            pm.getApplicationLabel(ai).toString()
        }.getOrDefault(pkg)
        return (label to pkg).also { uidToApp[uid] = it }
    }
}
