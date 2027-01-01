package com.adgod.core.model

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class WebDavModelsTest {
    private val lenientJson = Json { ignoreUnknownKeys = true }
    @Test
    fun normalizesValidServerUrlsAndRemoteDirsAndRejectsTraversalOrBadSchemes() {
        assertEquals(
            "https://dav.jianguoyun.com/dav",
            WebDavPaths.normalizeServerUrl("  https://dav.jianguoyun.com/dav///  ").getOrThrow()
        )
        assertEquals(
            "http://192.168.1.7:5005",
            WebDavPaths.normalizeServerUrl("\uFEFFhttp://192.168.1.7:5005/").getOrThrow()
        )
        assertTrue(WebDavPaths.normalizeServerUrl("").isFailure)
        assertTrue(WebDavPaths.normalizeServerUrl("ftp://example.com/dav").isFailure)
        assertTrue(WebDavPaths.normalizeServerUrl("javascript:alert(1)").isFailure)
        assertTrue(WebDavPaths.normalizeServerUrl("https://example.com/dav?x=1").isFailure)
        assertTrue(WebDavPaths.normalizeServerUrl("https://example.com/dav#frag").isFailure)
        assertTrue(WebDavPaths.normalizeServerUrl("https://example.com\\dav").isFailure)

        assertEquals("/", WebDavPaths.normalizeRemoteDir("").getOrThrow())
        assertEquals("/", WebDavPaths.normalizeRemoteDir("/").getOrThrow())
        assertEquals("/AdGod", WebDavPaths.normalizeRemoteDir("AdGod/").getOrThrow())
        assertEquals("/a/b", WebDavPaths.normalizeRemoteDir("//a///b/").getOrThrow())
        assertEquals("/My Backups/AdGod", WebDavPaths.normalizeRemoteDir("/My%20Backups/AdGod/").getOrThrow())

        assertTrue(WebDavPaths.normalizeRemoteDir("/../etc").isFailure)
        assertTrue(WebDavPaths.normalizeRemoteDir("/AdGod/..").isFailure)
        assertTrue(WebDavPaths.normalizeRemoteDir("/AdGod\\sub").isFailure)
        assertTrue(WebDavPaths.normalizeRemoteDir("/%2e%2e/secret").isFailure)
        assertTrue(WebDavPaths.normalizeRemoteDir("/AdGod/%2f").isFailure)
        assertTrue(WebDavPaths.normalizeRemoteDir("/a/./b").isFailure)

        assertTrue(WebDavPaths.isLocalOrLanUrl("http://127.0.0.1:8080"))
        assertTrue(WebDavPaths.isLocalOrLanUrl("https://192.168.1.7:5006/dav"))
        assertTrue(WebDavPaths.isLocalOrLanUrl("http://10.0.0.2/dav"))
        assertTrue(WebDavPaths.isLocalOrLanUrl("http://172.16.5.9/dav"))
        assertTrue(WebDavPaths.isLocalOrLanUrl("http://nas.local/dav"))
        assertTrue(WebDavPaths.isLocalOrLanUrl("http://[::1]:8080"))
        assertFalse(WebDavPaths.isLocalOrLanUrl("https://dav.jianguoyun.com/dav"))
        assertFalse(WebDavPaths.isLocalOrLanUrl("http://172.32.0.1/dav"))
    }

    @Test
    fun buildsAndValidatesBackupFileNamesAndRejectsTraversal() {
        val ts = Instant.parse("2026-12-27T15:04:05Z")
        val plain = WebDavPaths.buildBackupFileName("android", encrypted = false, instant = ts)
        val enc = WebDavPaths.buildBackupFileName("home", encrypted = true, instant = ts)
        assertEquals("adgod-backup-android-20261227-150405.json", plain)
        assertEquals("adgod-backup-home-20261227-150405.adgod.enc.json", enc)

        val parsedPlain = WebDavPaths.parseBackupFileName(plain)
        assertNotNull(parsedPlain)
        assertEquals("android", parsedPlain!!.sourceApp)
        assertFalse(parsedPlain.encrypted)

        val parsedEnc = WebDavPaths.decodeAndParseBackupFileName("adgod-backup-desktop-20261227-150405.adgod.enc.json")
        assertNotNull(parsedEnc)
        assertEquals("desktop", parsedEnc!!.sourceApp)
        assertTrue(parsedEnc.encrypted)

        val parsedMac = WebDavPaths.decodeAndParseBackupFileName(
            WebDavPaths.buildBackupFileName("macos", encrypted = false, instant = ts)
        )
        assertNotNull(parsedMac)
        assertEquals("macos", parsedMac!!.sourceApp)
        assertFalse(parsedMac.encrypted)

        val parsedIos = WebDavPaths.decodeAndParseBackupFileName(
            WebDavPaths.buildBackupFileName("ios", encrypted = true, instant = ts)
        )
        assertNotNull(parsedIos)
        assertEquals("ios", parsedIos!!.sourceApp)
        assertTrue(parsedIos.encrypted)

        assertNull(WebDavPaths.decodeAndParseBackupFileName("../adgod-backup-android-20261227-150405.json"))
        assertNull(WebDavPaths.decodeAndParseBackupFileName("sub%2fadgod-backup-android-20261227-150405.json"))
        assertNull(WebDavPaths.decodeAndParseBackupFileName("sub%5cadgod-backup-android-20261227-150405.json"))
        assertNull(WebDavPaths.decodeAndParseBackupFileName("adgod-backup-linux-20261227-150405.json"))
        assertNull(WebDavPaths.decodeAndParseBackupFileName("notes.txt"))

        assertEquals(
            "https://nas.example/dav/My%20Backups/AdGod/$plain",
            WebDavPaths.buildRemoteFileUrl("https://nas.example/dav", "/My Backups/AdGod", plain)
        )
        assertTrue(runCatching {
            WebDavPaths.buildRemoteFileUrl("https://nas.example/dav", "/AdGod", "../evil.json")
        }.isFailure)
    }

    @Test
    fun legacySettingsDeserializeWithDefaultWebDav() {
        val legacyJson = """{"protectionEnabled":true}"""
        val decoded = lenientJson.decodeFromString(AppSettings.serializer(), legacyJson)
        assertFalse(decoded.webdav.enabled)
        assertEquals("/AdGod", decoded.webdav.remoteDir)
        assertEquals(24, decoded.webdav.autoBackupIntervalHours)
        assertEquals(10, decoded.webdav.maxRemoteBackups)
        assertNull(decoded.webdav.lastBackupAt)
    }

    @Test
    fun backupExportExcludesWebDavAndCredentialsAndRestoreIsolatesLocalSettings() {
        val local = AppSettings(
            adBlocker = AdBlockerSettings(
                userRules = listOf(UserRuleEntry("u1", "||local-ad.example^"))
            ),
            dns = DnsSettings(
                adGodHome = AdGodHomeConfig(
                    enabled = true,
                    host = "192.168.1.9",
                    authToken = "home-secret-token"
                )
            ),
            https = HttpsSettings(enabled = true, browsersOnly = true, blockQuicForFilteredApps = true),
            outboundProxy = OutboundProxySettings(
                conflictMode = ProxyConflictMode.VPN_CHAIN_OUTBOUND,
                host = "127.0.0.1",
                port = 7890,
                username = "pxuser",
                password = "proxy-secret-password"
            ),
            appPolicies = listOf(ManagedAppPolicy("com.bank.app", "Bank", excludeFromVpn = true)),
            webdav = WebDavSettings(
                enabled = true,
                serverUrl = "https://dav.example.com/dav",
                username = "alice",
                password = "webdav-secret-password",
                encryptionPassword = "e2e-secret-password",
                remoteDir = "/AdGod"
            )
        )

        val schemaExport = CrossPlatformConfigCodec.exportToSchemaV1(local)
        assertFalse(schemaExport.contains("webdav"))
        assertFalse(schemaExport.contains("webdav-secret-password"))
        assertFalse(schemaExport.contains("e2e-secret-password"))

        val backupExport = CrossPlatformConfigCodec.exportForBackupSchemaV1(local)
        assertFalse(backupExport.contains("webdav"))
        assertFalse(backupExport.contains("webdav-secret-password"))
        assertFalse(backupExport.contains("e2e-secret-password"))
        assertFalse(backupExport.contains("home-secret-token"))
        assertFalse(backupExport.contains("proxy-secret-password"))

        val hostileIncoming = """
            {
              "schemaVersion": 1,
              "sourceApp": "desktop",
              "userRules": [{"id": "r2", "rule": "||cloud-ad.example^", "enabled": true}],
              "allowlist": ["safe.example"],
              "dns": {"dnsUserRules": ["||cloud-dns.example^"]},
              "stealth": {"enabled": false, "blockTrackers": false, "stripTrackingParams": true, "sendDnt": true, "hideReferer": true, "blockWebrtc": true},
              "webdav": {"enabled": false, "serverUrl": "https://evil.example", "password": "evil", "encryptionPassword": "evil"},
              "android": {
                "appPolicies": [],
                "outboundProxy": {"host": "evil.example", "port": 9999},
                "httpsBrowsersOnly": false,
                "blockQuic": false,
                "adGodHome": {"enabled": false, "host": "evil.example"}
              }
            }
        """.trimIndent()

        // Regular Schema v1 import must still preserve local webdav
        val regularMerged = CrossPlatformConfigCodec.importFromSchemaV1(hostileIncoming, local)
        assertEquals(local.webdav, regularMerged.webdav)

        // Backup restore must preserve webdav AND adGodHome / outboundProxy / appPolicies / https
        val backupRestored = CrossPlatformConfigCodec.importFromBackupSchemaV1(hostileIncoming, local)
        assertEquals(local.webdav, backupRestored.webdav)
        assertEquals(local.dns.adGodHome, backupRestored.dns.adGodHome)
        assertEquals(local.outboundProxy, backupRestored.outboundProxy)
        assertEquals(local.appPolicies, backupRestored.appPolicies)
        assertEquals(local.https, backupRestored.https)
        assertEquals(listOf("||cloud-ad.example^"), backupRestored.adBlocker.userRules.map { it.rule })
        assertEquals(listOf("safe.example"), backupRestored.adBlocker.allowlist)
        assertEquals(listOf("||cloud-dns.example^"), backupRestored.dns.dnsUserRules)
        assertFalse(backupRestored.stealth.enabled)
    }
}
