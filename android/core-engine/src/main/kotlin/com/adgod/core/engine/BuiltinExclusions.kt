package com.adgod.core.engine

object BuiltinExclusions {
    /**
     * Built-in HTTPS exclusions for banking, payment, certificate revocation, OS updates,
     * Android GMS/Play, and streaming AI endpoints.
     */
    val HTTPS_EXCLUSION_PATTERNS: List<String> = listOf(
        // Local & revocation
        "localhost",
        "127.0.0.1",
        "*.local",
        "ocsp.*",
        "crl.*",
        "*.pki.goog",
        // Android / Google / OS update
        "*.googleapis.com",
        "*.gvt1.com",
        "*.gvt2.com",
        "play.google.com",
        "android.clients.google.com",
        "mtalk.google.com",
        "*.windowsupdate.com",
        "*.update.microsoft.com",
        "*.apple.com",
        "*.icloud.com",
        // Payments & Global Banking
        "*.paypal.com",
        "*.stripe.com",
        "*.visa.com",
        "*.mastercard.com",
        "*.americanexpress.com",
        "*.chase.com",
        "*.bankofamerica.com",
        "*.citibank.com",
        "*.wellsfargo.com",
        "*.hsbc.com",
        "*.revolut.com",
        "*.wise.com",
        // Chinese Banking & Payment
        "*.alipay.com",
        "*.alipayobjects.com",
        "*.unionpay.com",
        "*.95516.com",
        "*.tenpay.com",
        "*.icbc.com.cn",
        "*.ccb.com",
        "*.abchina.com",
        "*.boc.cn",
        "*.cmbchina.com",
        "*.bankcomm.com",
        "*.psbc.com",
        "*.spdb.com.cn",
        "*.cib.com.cn",
        "*.pingan.com",
        "*.jdpay.com",
        "*.meituanpay.com",
        // Streaming AI / Auth
        "*.chatgpt.com",
        "*.openai.com",
        "*.claude.ai",
        "gemini.google.com",
        "accounts.google.com",
        "login.microsoftonline.com",
        "login.live.com",
        "auth0.com",
        "*.okta.com",
        // Native binary / pinned IM core endpoints
        "msfwifi.3g.qq.com",
        "msfxg.3g.qq.com",
        "*.weixin.qq.com",
        "*.wechat.com",
        // Banking / Govt / Crypto
        "*.coinbase.com",
        "*.binance.com",
        "*.kraken.com"
    )

    /**
     * Common third-party Android VPN / proxy apps for automatic anti-conflict detection and exclusion.
     */
    val KNOWN_PROXY_PACKAGES: Set<String> = setOf(
        "com.github.kr328.clash",
        "com.github.metacubex.clash.meta",
        "com.follow.clash",
        "com.v2ray.ang",
        "com.v2ray.v2rayng",
        "moe.nb4a",
        "io.nekohasekai.sfa",
        "me.matsumo.singbox",
        "com.hiddify.app",
        "com.getsurfboard",
        "com.github.shadowsocks",
        "com.github.shadowsocks.plugin",
        "com.wireguard.android",
        "org.torproject.android",
        "com.tailscale.ipn",
        "com.zerotier.one",
        "app.hysteria",
        "com.karing.app"
    )

    /**
     * Browsers that trust user-installed CA certificates on non-rooted Android 7+ by default or toggle.
     */
    val USER_CA_FRIENDLY_BROWSERS: Set<String> = setOf(
        "org.mozilla.firefox",
        "org.mozilla.fenix",
        "org.mozilla.firefox_beta",
        "org.mozilla.focus",
        "mark.via.gp",
        "mark.via",
        "com.kiwibrowser.browser",
        "com.yandex.browser",
        "com.duckduckgo.mobile.android",
        "org.cromite.cromite"
    )

    fun isHostHttpsExcluded(host: String, userExclusions: List<String>, useBuiltin: Boolean): Boolean {
        val clean = DomainUtils.normalizeHost(host)
        if (clean.isEmpty() || isPrivateOrLoopback(clean)) return true
        if (useBuiltin && HTTPS_EXCLUSION_PATTERNS.any { DomainUtils.matchesWildcard(clean, it) }) {
            return true
        }
        return userExclusions.any { DomainUtils.matchesWildcard(clean, it) }
    }

    fun isPrivateOrLoopback(host: String): Boolean {
        val h = DomainUtils.normalizeHost(host)
        if (h == "localhost" || h == "::1" || h.startsWith("fe80:") || h.startsWith("fc") || h.startsWith("fd")) {
            return true
        }
        val parts = h.split('.')
        if (parts.size == 4) {
            val octets = parts.map { it.toIntOrNull() ?: return false }
            val (a, b) = octets[0] to octets[1]
            return a == 127 || a == 10 || (a == 192 && b == 168) || (a == 172 && b in 16..31) || (a == 169 && b == 254)
        }
        return false
    }
}
