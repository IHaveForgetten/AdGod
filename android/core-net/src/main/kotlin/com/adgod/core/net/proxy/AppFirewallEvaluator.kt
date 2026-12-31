package com.adgod.core.net.proxy

import com.adgod.core.engine.BuiltinExclusions
import com.adgod.core.model.AppSettings

enum class FirewallAction {
    ALLOW,
    BLOCK_NETWORK,
    BYPASS_VPN
}

data class FirewallDecision(
    val action: FirewallAction,
    val filterTraffic: Boolean,
    val filterHttps: Boolean
)

object AppFirewallEvaluator {
    fun evaluate(
        packageName: String,
        isWifi: Boolean,
        isCellular: Boolean,
        isScreenOn: Boolean,
        settings: AppSettings
    ): FirewallDecision {
        // Never block unknown or core Android system traffic via accidental blank policy match,
        // while preserving explicit https.enabled && !https.browsersOnly behavior.
        if (packageName.isBlank() || packageName == "android") {
            val defaultHttps = settings.https.enabled && !settings.https.browsersOnly
            return FirewallDecision(
                action = FirewallAction.ALLOW,
                filterTraffic = settings.protectionEnabled,
                filterHttps = defaultHttps
            )
        }
        val policy = settings.appPolicies.firstOrNull { it.packageName == packageName }
        if (policy == null) {
            val defaultHttps = settings.https.enabled &&
                (!settings.https.browsersOnly || packageName in BuiltinExclusions.USER_CA_FRIENDLY_BROWSERS)
            return FirewallDecision(
                action = FirewallAction.ALLOW,
                filterTraffic = settings.protectionEnabled,
                filterHttps = defaultHttps
            )
        }

        if (policy.excludeFromVpn) {
            return FirewallDecision(
                action = FirewallAction.BYPASS_VPN,
                filterTraffic = false,
                filterHttps = false
            )
        }

        if (isWifi && !policy.allowWifi) {
            return FirewallDecision(FirewallAction.BLOCK_NETWORK, filterTraffic = false, filterHttps = false)
        }
        if (isCellular && !isWifi && !policy.allowCellular) {
            return FirewallDecision(FirewallAction.BLOCK_NETWORK, filterTraffic = false, filterHttps = false)
        }
        if (!isScreenOn && !policy.allowScreenOff) {
            return FirewallDecision(FirewallAction.BLOCK_NETWORK, filterTraffic = false, filterHttps = false)
        }

        val effectiveHttps = settings.https.enabled && policy.filterHttps
        return FirewallDecision(
            action = FirewallAction.ALLOW,
            filterTraffic = settings.protectionEnabled && policy.filterTraffic,
            filterHttps = effectiveHttps
        )
    }
}
