package com.adgod.android

import com.adgod.android.data.RootMagiskManager
import com.adgod.android.data.RootManagerKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RootMagiskManagerTest {
    @Test
    fun detectionScriptUsesOfficialPathsAndPriorityWithoutLegacyGating() {
        val script = RootMagiskManager.buildDetectionScript("1234abcd.0")
        val ksuIdx = script.indexOf("/data/adb/ksud")
        val ksuBinIdx = script.indexOf("/data/adb/ksu/bin/ksud")
        val apdIdx = script.indexOf("/data/adb/apd")
        val apBinIdx = script.indexOf("/data/adb/ap/bin/apd")
        val magiskIdx = script.indexOf("/debug_ramdisk/magisk")
        assertTrue(ksuIdx in 0 until ksuBinIdx)
        assertTrue(ksuBinIdx < apdIdx)
        assertTrue(apdIdx < apBinIdx)
        assertTrue(apBinIdx < magiskIdx)
        assertTrue(script.contains("--path"))
        assertTrue(script.contains("module.prop"))
        assertTrue(script.contains("/disable"))
        assertTrue(script.contains("/remove"))
        assertTrue(script.contains("/update"))
        assertFalse(script.contains("\r"))
    }

    @Test
    fun installAndUninstallScriptsUseOfficialCliAndNeverCopyDirectlyToModules() {
        val installScript = RootMagiskManager.buildInstallScript("/data/user/0/com.adgod.android/cache/AdGod-RootCA-Magisk.zip")
        assertTrue(installScript.contains("module install"))
        assertTrue(installScript.contains("--install-module"))
        assertFalse("Must never fallback to cp -a directly into /data/adb/modules/", installScript.contains("cp -a"))

        val uninstallScript = RootMagiskManager.buildUninstallScript()
        assertTrue(uninstallScript.contains("module uninstall adgod_cert"))
        assertTrue(uninstallScript.contains("touch \"/data/adb/modules/adgod_cert/remove\""))
        assertFalse(uninstallScript.contains("cp -a"))
    }

    @Test
    fun parseProbeOutputHandlesSukiSuKernelSuApatchMagiskAndFlags() {
        val sukiOut = """
            UID=0
            MGR_KIND=SUKISU
            MGR_BIN=/data/adb/ksud
            MGR_VER=ksud 1.0.5 (SukiSU-Ultra)
            STATE=INSTALLED
            REMOVE=0
            DISABLED=1
            UPDATE_FLAG=1
            HASH_EXISTS=1
            PEM_BEGIN
            -----BEGIN CERTIFICATE-----
            AAAA
            -----END CERTIFICATE-----
            PEM_END
        """.trimIndent()
        val suki = RootMagiskManager.parseProbeOutput(sukiOut)
        assertTrue(suki.isRoot)
        assertEquals(RootManagerKind.SUKISU, suki.rootManager)
        assertEquals("/data/adb/ksud", suki.managerBinaryPath)
        assertTrue(suki.moduleInstalled)
        assertTrue(suki.moduleDisabled)
        assertFalse(suki.modulePendingRemove)
        assertTrue(suki.modulePendingUpdate)
        assertTrue(suki.pemText!!.contains("BEGIN CERTIFICATE"))

        val nonRoot = RootMagiskManager.parseProbeOutput("UID=2000\n")
        assertFalse(nonRoot.isRoot)
        assertEquals(RootManagerKind.NONE, nonRoot.rootManager)

        val apatch = RootMagiskManager.parseProbeOutput("UID=0\nMGR_KIND=APATCH\nMGR_BIN=/data/adb/apd\nMGR_VER=10955\nSTATE=NONE\nREMOVE=0\nDISABLED=0\nUPDATE_FLAG=0\nHASH_EXISTS=0\n")
        assertEquals(RootManagerKind.APATCH, apatch.rootManager)
        assertFalse(apatch.moduleInstalled)

        val magisk = RootMagiskManager.parseProbeOutput("UID=0\nMGR_KIND=MAGISK\nMGR_BIN=/debug_ramdisk/magisk\nMGR_VER=28.1:MAGISK\nMAGISK_PATH=/debug_ramdisk\nSTATE=UPDATE\nREMOVE=1\nDISABLED=0\nUPDATE_FLAG=1\nHASH_EXISTS=0\n")
        assertEquals(RootManagerKind.MAGISK, magisk.rootManager)
        assertTrue(magisk.moduleInstalled)
        assertTrue(magisk.modulePendingRemove)
        assertTrue(magisk.modulePendingUpdate)
    }

    @Test
    fun mountMasterFallbackDetectsUnsupportedFlagErrors() {
        assertTrue(RootMagiskManager.isUnsupportedMountMasterError("su: unrecognized option '--mount-master'"))
        assertTrue(RootMagiskManager.isUnsupportedMountMasterError("invalid option -- mount-master"))
        assertFalse(RootMagiskManager.isUnsupportedMountMasterError("Permission denied"))
    }

    @Test
    fun rootMagiskManagerSourceRemovesLegacyPreflightAndFiltersSystemCaPrefix() {
        val srcFile = File("src/main/java/com/adgod/android/data/RootMagiskManager.kt")
        val source = if (srcFile.isFile) srcFile.readText() else File("app/src/main/java/com/adgod/android/data/RootMagiskManager.kt").readText()
        assertFalse("Must remove hasSuBinary() preflight gate", source.contains("if (!hasSuBinary())"))
        assertFalse("Must not contain /data/adb/magisk/su static path", source.contains("/data/adb/magisk/su"))
        assertFalse("Must not contain /data/adb/ksu/bin/su static path", source.contains("/data/adb/ksu/bin/su"))
        assertFalse("Must not contain /data/adb/ap/bin/su static path", source.contains("/data/adb/ap/bin/su"))
        assertTrue("Must strictly check system: alias prefix", source.contains("alias.startsWith(\"system:\")"))
        assertTrue("Must keep stdout and stderr separated", source.contains(".redirectErrorStream(false)"))
        assertTrue("Must invoke su --mount-master", source.contains("\"--mount-master\""))
    }
}
