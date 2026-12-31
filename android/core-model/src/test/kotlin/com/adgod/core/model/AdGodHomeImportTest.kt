package com.adgod.core.model

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AdGodHomeImportTest {
    @Test
    fun parsesFullDeepLinkAndBuildsClientIdDohEndpoint() {
        val uri = "adgod://home?v=1&host=192.168.1.7&api=https%3A%2F%2F192.168.1.7%3A8443" +
            "&proto=doq&doh=https%3A%2F%2F192.168.1.7%3A8443%2Fdns-query" +
            "&dot=tls%3A%2F%2F192.168.1.7%3A853&doq=quic%3A%2F%2F192.168.1.7%3A853" +
            "&udp=5353&cid=android-phone_01&name=My%20NAS&insecure=1&token=agh_secret_987654&sync=1&target=android"

        val profile = AdGodHomeImportParser.parseDeepLink(uri).getOrThrow()
        assertEquals("My NAS", profile.name)
        assertEquals("192.168.1.7", profile.host)
        assertEquals("https://192.168.1.7:8443", profile.apiUrl)
        assertEquals(DnsProtocol.DOQ, profile.preferredProtocol)
        assertEquals("192.168.1.7:5353", profile.dnsAddresses.udp)
        assertEquals("android-phone_01", profile.clientId)
        assertTrue(profile.allowInsecureTls)
        assertTrue(profile.syncConfig)
        assertEquals("agh••••7654", profile.maskedToken())

        val cfg = profile.toAdGodHomeConfig(selectedProtocol = DnsProtocol.DOH)
        assertEquals("https://192.168.1.7:8443/dns-query/android-phone_01", cfg.buildEndpoint())
        assertEquals("quic://192.168.1.7:853", cfg.buildEndpoint(DnsProtocol.DOQ))
        assertEquals("tls://192.168.1.7:853", cfg.buildEndpoint(DnsProtocol.DOT))
        assertEquals("192.168.1.7:5353", cfg.buildEndpoint(DnsProtocol.UDP))
        assertTrue(cfg.allowInsecureTls)

        val active = DnsSettings(adGodHome = cfg).activeServer()
        assertTrue(active.allowInsecureTls)
        assertEquals("https://192.168.1.7:8443/dns-query/android-phone_01", active.endpoint)
    }

    @Test
    fun avoidsDuplicateClientIdAndSupportsHttpDohAndUdpVariants() {
        val alreadySuffixed = AdGodHomeConfig.appendClientIdToDohUrl(
            "http://192.168.1.7:3000/dns-query/existing-id",
            "android-phone"
        )
        assertEquals("http://192.168.1.7:3000/dns-query/existing-id", alreadySuffixed)

        val httpCfg = AdGodHomeConfig(
            enabled = true,
            host = "192.168.1.7",
            dohUrl = "http://192.168.1.7:3000/dns-query",
            clientId = "phone 1"
        )
        assertEquals("http://192.168.1.7:3000/dns-query/phone+1", httpCfg.buildEndpoint())

        val p1 = AdGodHomeImportParser.parseDeepLink("adgod://home?udp=udp://192.168.1.7:5353").getOrThrow()
        assertEquals("192.168.1.7:5353", p1.dnsAddresses.udp)
        assertEquals("192.168.1.7", p1.host)

        val p2 = AdGodHomeImportParser.parseDeepLink("adgod://home?udp=192.168.1.8:53").getOrThrow()
        assertEquals("192.168.1.8:53", p2.dnsAddresses.udp)
        assertEquals("192.168.1.8", p2.host)
    }

    @Test
    fun detectsAndParsesHomeProfileJsonAndSchemaV1Json() {
        val homeJson = """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "name": "Router Home",
              "version": "1.0.1",
              "host": "192.168.50.1",
              "apiUrl": "http://192.168.50.1:3000",
              "preferredProtocol": "doh",
              "dnsAddresses": {
                "udp": "udp://192.168.50.1:5353",
                "tcp": "tcp://192.168.50.1:5353",
                "doh": "http://192.168.50.1:3000/dns-query",
                "dot": "tls://192.168.50.1:853",
                "doq": "quic://192.168.50.1:853"
              },
              "clientId": "pixel-8",
              "allowInsecureTls": false,
              "syncConfig": true
            }
        """.trimIndent()

        assertEquals(ImportPayloadKind.HOME_PROFILE_JSON, AdGodHomeImportParser.detectImportKind(homeJson))
        assertEquals(ImportPayloadKind.DEEP_LINK, AdGodHomeImportParser.detectImportKind("adgod://home?host=192.168.1.2"))
        assertEquals(ImportPayloadKind.SCHEMA_V1_JSON, AdGodHomeImportParser.detectImportKind("""{"schemaVersion":1,"allowlist":[]}"""))
        assertEquals(ImportPayloadKind.UNKNOWN, AdGodHomeImportParser.detectImportKind("hello"))

        val parsed = AdGodHomeImportParser.parseProfileJson(homeJson).getOrThrow()
        assertEquals("Router Home", parsed.name)
        assertEquals("192.168.50.1:5353", parsed.dnsAddresses.udp)
        assertEquals("http://192.168.50.1:3000/dns-query/pixel-8", parsed.previewEndpoint(DnsProtocol.DOH))
    }

    @Test
    fun rejectsIllegalSchemesVersionsClientIdsAndEmptyPayload() {
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?v=2&host=192.168.1.2").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?api=javascript:alert(1)").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?doh=file:///etc/passwd").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?dot=http://192.168.1.2:853").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?doq=ftp://192.168.1.2:853").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?host=192.168.1.2&cid=bad/id").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?host=192.168.1.2&cid=${"a".repeat(65)}").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("adgod://home?name=OnlyName").isFailure)
        assertTrue(AdGodHomeImportParser.parseDeepLink("https://evil.example/home").isFailure)
    }

    @Test
    fun legacySettingsJsonDeserializesWithoutNewAdGodHomeFields() {
        val legacyJson = """
            {
              "enabled": true,
              "host": "192.168.1.2",
              "httpPort": 3000,
              "dnsProtocol": "dot",
              "dohPath": "/dns-query",
              "dotPort": 853,
              "doqPort": 853,
              "udpPort": 53,
              "authToken": "tok"
            }
        """.trimIndent()
        val codec = Json { ignoreUnknownKeys = true }
        val cfg = codec.decodeFromString(AdGodHomeConfig.serializer(), legacyJson)
        assertEquals("192.168.1.2", cfg.host)
        assertEquals("", cfg.apiUrl)
        assertEquals("android-phone", cfg.clientId)
        assertFalse(cfg.allowInsecureTls)
        assertNotNull(cfg.buildEndpoint())
    }

    @Test
    fun parsesHomeProfileJsonWithNullClientIdAndNullableFields() {
        val homeNullClientJson = """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "exportedAt": null,
              "name": null,
              "version": null,
              "host": "192.168.1.7",
              "apiUrl": "http://192.168.1.7:3000",
              "preferredProtocol": null,
              "dnsAddresses": {
                "udp": null,
                "tcp": null,
                "doh": null,
                "dot": "tls://192.168.1.7:853",
                "doq": null
              },
              "clientId": null,
              "allowInsecureTls": false,
              "apiToken": null,
              "syncConfig": false,
              "target": null,
              "deepLink": null
            }
        """.trimIndent()

        val parsed = AdGodHomeImportParser.parseProfileJson(homeNullClientJson).getOrThrow()
        assertEquals("android-phone", parsed.clientId)
        assertEquals("AdGod Home", parsed.name)
        assertEquals(DnsProtocol.DOT, parsed.preferredProtocol)
        assertEquals("tls://192.168.1.7:853", parsed.dnsAddresses.dot)

        val omittedFieldsJson = """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "host": "192.168.1.8",
              "dnsAddresses": null
            }
        """.trimIndent()
        val parsedOmitted = AdGodHomeImportParser.parseProfileJson(omittedFieldsJson).getOrThrow()
        assertEquals("android-phone", parsedOmitted.clientId)
        assertEquals(DnsProtocol.DOH, parsedOmitted.preferredProtocol)
    }

    @Test
    fun fallsBackDefaultProtocolInOrderWhenProtoOmitted() {
        val allEndpoints = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7&doh=https://192.168.1.7:8443/dns-query&dot=tls://192.168.1.7:853&doq=quic://192.168.1.7:853&udp=192.168.1.7:53"
        ).getOrThrow()
        assertEquals(DnsProtocol.DOH, allEndpoints.preferredProtocol)

        val dotOnly = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7&dot=tls://192.168.1.7:853"
        ).getOrThrow()
        assertEquals(DnsProtocol.DOT, dotOnly.preferredProtocol)

        val dotDoqUdp = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7&dot=tls://192.168.1.7:853&doq=quic://192.168.1.7:853&udp=5353"
        ).getOrThrow()
        assertEquals(DnsProtocol.DOT, dotDoqUdp.preferredProtocol)

        val doqUdp = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7&doq=quic://192.168.1.7:853&udp=5353"
        ).getOrThrow()
        assertEquals(DnsProtocol.DOQ, doqUdp.preferredProtocol)

        val udpOnly = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7&proto=&udp=192.168.1.7:5353"
        ).getOrThrow()
        assertEquals(DnsProtocol.UDP, udpOnly.preferredProtocol)

        val noEndpoints = AdGodHomeImportParser.parseDeepLink(
            "adgod://home?host=192.168.1.7"
        ).getOrThrow()
        assertEquals(DnsProtocol.DOH, noEndpoints.preferredProtocol)

        val jsonUdpOnly = """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "host": "192.168.1.9",
              "preferredProtocol": "",
              "dnsAddresses": {
                "udp": "udp://192.168.1.9:5353"
              }
            }
        """.trimIndent()
        assertEquals(DnsProtocol.UDP, AdGodHomeImportParser.parseProfileJson(jsonUdpOnly).getOrThrow().preferredProtocol)

        val jsonUnsupportedProto = """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "host": "192.168.1.9",
              "preferredProtocol": "tcp",
              "dnsAddresses": {
                "udp": "udp://192.168.1.9:5353"
              }
            }
        """.trimIndent()
        assertTrue(AdGodHomeImportParser.parseProfileJson(jsonUnsupportedProto).isFailure)
    }

    @Test
    fun stripsLeadingUtf8BomInDetectAndParseFunctions() {
        val bomHomeJson = "\uFEFF  \n" + """
            {
              "profileVersion": 1,
              "type": "adgod-home-connect",
              "name": "BOM Home",
              "host": "192.168.1.10",
              "apiUrl": "http://192.168.1.10:3000",
              "clientId": null,
              "dnsAddresses": {
                "doh": "http://192.168.1.10:3000/dns-query"
              }
            }
        """.trimIndent()

        assertEquals(ImportPayloadKind.HOME_PROFILE_JSON, AdGodHomeImportParser.detectImportKind(bomHomeJson))
        val parsedJson = AdGodHomeImportParser.parseProfileJson(bomHomeJson).getOrThrow()
        assertEquals("BOM Home", parsedJson.name)
        assertEquals("android-phone", parsedJson.clientId)
        assertEquals(DnsProtocol.DOH, parsedJson.preferredProtocol)

        val parsedAnyJson = AdGodHomeImportParser.parseAnyHomeInput(bomHomeJson).getOrThrow()
        assertEquals("192.168.1.10", parsedAnyJson.host)

        val bomDeepLink = "\uFEFF\uFEFF  adgod://home?host=192.168.1.11&dot=tls://192.168.1.11:853  "
        assertEquals(ImportPayloadKind.DEEP_LINK, AdGodHomeImportParser.detectImportKind(bomDeepLink))
        val parsedLink = AdGodHomeImportParser.parseAnyHomeInput(bomDeepLink).getOrThrow()
        assertEquals("192.168.1.11", parsedLink.host)
        assertEquals(DnsProtocol.DOT, parsedLink.preferredProtocol)
        assertEquals("adgod://home?host=192.168.1.11&dot=tls://192.168.1.11:853", parsedLink.deepLink)

        val bomSchemaJson = "\uFEFF{\"schemaVersion\":1,\"allowlist\":[]}"
        assertEquals(ImportPayloadKind.SCHEMA_V1_JSON, AdGodHomeImportParser.detectImportKind(bomSchemaJson))
    }
}
