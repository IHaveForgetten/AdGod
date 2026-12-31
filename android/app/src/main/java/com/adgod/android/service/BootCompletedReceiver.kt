package com.adgod.android.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.adgod.android.AdGodApp

class BootCompletedReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        runCatching {
            val container = (context.applicationContext as? AdGodApp)?.container ?: return
            val cfg = container.settingsRepository.current()
            if (cfg.general.autostart && cfg.protectionEnabled) {
                container.requestStartProtection { }
            }
        }
    }
}
