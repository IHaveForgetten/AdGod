# AdGod for iOS (`v1.0.2` / Build `10002`)

Native Swift + SwiftUI iOS 16+ client for **AdGod**, built with zero third-party dependencies using Apple native frameworks (`Foundation`, `SwiftUI`, `CryptoKit`, `CommonCrypto`, `NetworkExtension`, `SafariServices`, `Network`, `Combine`, `UniformTypeIdentifiers`, `Security`).

## Architecture

- **`AdGodCore/`** (SwiftPM library, supports `macOS(.v13)` & `iOS(.v16)`):
  - `Models/`: `AppSettings`, `CrossPlatformConfigV1` (Schema v1), `StatisticsModels` (zero-filled `24h`/`7d`/`30d`/`all` timelines & reconciliation invariants), `CompanyDb`, `AppGroupStore`.
  - `Engine/`: `BuiltinAssets` (bundled `starter_filters.txt`, `starter_dns_filters.txt`, `starter_threats.txt`), `DnsFilterEngine` (anti-overblocking DNS rule engine), `ContentBlockerConverter` (WebKit-safe Safari `blockerList.json` compiler up to 150,000 rules).
  - `Import/`: `AdGodHomeImport` (`adgod://home?...` deep link & `.adgod-home.json` parser with protocol whitelist, `doq` -> `doh`/`dot`/`udp` auto-downgrade, DoH `/dns-query/<cid>` deduplication, token redaction).
  - `WebDAV/`: `WebDavModels`, `WebDavCrypto` (`CommonCrypto` PBKDF2-HMAC-SHA256 200k + `CryptoKit` AES-256-GCM AAD `"adgod-backup-v1"` binary-compatible with Desktop/Android/Home), `WebDavXmlParser`, `WebDavClient`, `WebDavSyncEngine` (three-way baseline + LWW-Element-Set bidirectional sync, 90-day tombstone GC, built-in filter downgrade anti-resurrection, remote `doq` preservation, `ETag`/`If-Match` 412 retry, encryption anti-fork).
- **`AdGodApp/`**: SwiftUI 5-Tab app (`Home`, `Protection`, `Activity`, `Statistics`, `Settings`) + global confirmation `HomeImportSheet`.
- **`SafariContentBlocker/`**: `com.apple.Safari.content-blocker` App Extension reading compiled `blockerList.json` from App Group `group.com.adgod.ios`.
- **`PacketTunnel/`**: Lightweight pure-DNS `NEPacketTunnelProvider` routing only virtual DNS `10.111.222.2/32` for on-device DNS filtering, live logging, and DoH / DoT / UDP upstream forwarding.

## Running Core Unit Tests (macOS)

```bash
cd ios/AdGodCore
swift test
```

## Generating Xcode Project & Building (Xcode 16 / GitHub Actions `macos-latest`)

1. Install [XcodeGen](https://github.com/yonaskolb/XcodeGen):
   ```bash
   brew install xcodegen
   ```
2. Generate `AdGod.xcodeproj`:
   ```bash
   cd ios
   xcodegen generate
   ```
3. Unsigned CI / TrollStore / AltStore build:
   ```bash
   xcodebuild \
     -project AdGod.xcodeproj \
     -scheme AdGod \
     -configuration Release \
     -destination 'generic/platform=iOS' \
     CODE_SIGNING_ALLOWED=NO \
     CODE_SIGNING_REQUIRED=NO \
     CODE_SIGN_IDENTITY="" \
     build
   ```

## Signing & Sideloading Notes

- **Xcode Personal / Apple Developer Account**:
  - Open `ios/AdGod.xcodeproj` in Xcode 16 and select your Development Team across all three targets (`AdGod`, `SafariContentBlocker`, `PacketTunnel`).
  - Update the Bundle Identifiers (`com.adgod.ios`, `com.adgod.ios.SafariContentBlocker`, `com.adgod.ios.PacketTunnel`) and App Group (`group.com.adgod.ios`) in all three `.entitlements` files and `AdGodConstants` if using your own Team prefix.
  - Note: `NEPacketTunnelProvider` (`packet-tunnel-provider`) and `NEDNSSettingsManager` require a paid Apple Developer provisioning profile for standard App Store / TestFlight distribution.
- **AltStore / SideStore**:
  - Re-signing with a free Apple ID automatically strips NetworkExtension entitlements; **Safari Content Blocker** continues to work on free Apple IDs.
- **TrollStore**:
  - Supports unsigned `.ipa` builds packaged directly from the `Release-iphoneos/AdGod.app` output of the unsigned `xcodebuild` command above, retaining full App Group and NetworkExtension entitlements on compatible iOS versions.
