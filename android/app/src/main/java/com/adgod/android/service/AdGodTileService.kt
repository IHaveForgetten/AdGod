package com.adgod.android.service

import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import com.adgod.android.AdGodApp
import com.adgod.android.EngineStatus

class AdGodTileService : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        syncTile()
    }

    override fun onClick() {
        super.onClick()
        val container = (application as AdGodApp).container
        val active = container.runtime.value.status == EngineStatus.RUNNING ||
            container.runtime.value.status == EngineStatus.LOCAL_PROXY_RUNNING
        if (active) {
            container.stopProtectionService()
        } else {
            container.requestStartProtection {
                // If VPN permission hasn't been granted yet, let user tap app notification/main UI
            }
        }
        syncTile()
    }

    private fun syncTile() {
        val tile = qsTile ?: return
        val status = (application as AdGodApp).container.runtime.value.status
        val active = status == EngineStatus.RUNNING || status == EngineStatus.LOCAL_PROXY_RUNNING
        tile.state = if (active) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.updateTile()
    }
}
