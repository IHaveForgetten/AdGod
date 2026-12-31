package com.adgod.android

import com.adgod.android.ui.theme.AppStrings
import com.adgod.core.model.AppSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppSmokeTest {
    @Test
    fun bilingualStringsAndDefaultsAlignWithProtocol() {
        val zh = AppStrings.forLanguage("zh-CN")
        val en = AppStrings.forLanguage("en-US")
        assertTrue(zh.isZh)
        assertFalse(en.isZh)
        assertEquals("主页", zh.navHome)
        assertEquals("Home", en.navHome)
        assertEquals("防护", zh.navProtection)
        assertEquals("Protection", en.navProtection)
        assertEquals("统计", zh.navStats)
        assertEquals("Statistics", en.navStats)
        assertEquals("设置", zh.navSettings)
        assertEquals("Settings", en.navSettings)

        val settings = AppSettings()
        assertEquals("zh-CN", settings.general.language)
        assertEquals("alidns-doh", settings.dns.selectedServerId)
    }
}
