# AdGod 交付回执 — iOS

- **归属端**：iOS（`AdGod for iOS` — iOS 16+，Swift 5.10 + SwiftUI + `AdGodCore` SwiftPM + Safari Content Blocker + `NEPacketTunnelProvider` / `NEDNSSettingsManager`）
- **独占目录**：`ios/**`、`docs/sync/reports/ios.md`
- **当前冻结版本**：`1.0.2`（`MARKETING_VERSION = 1.0.2` / `CURRENT_PROJECT_VERSION = 10002`）

---

## [T-20270101-06] 从零构建完整 `AdGod for iOS` 工程（`v1.0.2`：AdGodCore + SwiftUI App + Safari 扩展 + VPN/DNS 隧道）
- **状态**：`DONE`
- **完成时间**：`2027-01-01`
- **版本确认**：`MARKETING_VERSION = 1.0.2`、`CURRENT_PROJECT_VERSION = 10002`（全 Target 与 `AdGodConstants` 严格一致，零擅自变更）
- **第三方依赖**：`0`（100% Apple 原生框架：`Foundation`、`SwiftUI`、`CryptoKit`、`CommonCrypto`、`NetworkExtension`、`SafariServices`、`Network`、`Combine`、`UniformTypeIdentifiers`、`Security`、`XCTest`）

### 1. 改动文件清单（共新增 58 个工程文件 + 本回执）

#### 工程与构建脚手架（`ios/`）
- `ios/project.yml`：XcodeGen 规范（iOS `16.0+`、Swift `5.10`、App Group `group.com.adgod.ios`），声明 3 个 Target（`AdGod`、`SafariContentBlocker`、`PacketTunnel`）并接入本地 SwiftPM `AdGodCore`，显式排除 `Info.plist` / `*.entitlements` 防止 Xcode 16 重复产物冲突。
- `ios/README.md`：包含 macOS `swift test`、XcodeGen + 无签名 `xcodebuild` CI 构建命令，以及 Xcode / AltStore / TrollStore 签名与侧载说明。
- `ios/AdGodApp/Info.plist` & `ios/AdGodApp/AdGod.entitlements`（注册 `adgod://` URL Scheme、`com.adgod.home-profile` UTExportedTypeDeclarations、`.json` 文档打开、`NSLocalNetworkUsageDescription`、`NSAllowsLocalNetworking`、`group.com.adgod.ios`、`packet-tunnel-provider`）。
- `ios/SafariContentBlocker/Info.plist` & `ios/SafariContentBlocker/SafariContentBlocker.entitlements`。
- `ios/PacketTunnel/Info.plist` & `ios/PacketTunnel/PacketTunnel.entitlements`。

#### 品牌图标与内置资产
- `ios/AdGodApp/Resources/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png`：`1024×1024` 纯白 `#FFFFFF` 不透明 RGB PNG（无 Alpha 通道，`92,711` 字节），基于只读 `src-tauri/icons/icon.png` 居中重采样。
- `ios/AdGodApp/Resources/Assets.xcassets/AdGodLogo.imageset/adgod-logo.png`：`256×256` RGBA 透明原图（`4,772` 字节）。
- `ios/AdGodApp/Resources/Assets.xcassets/{Contents.json,AccentColor.colorset/Contents.json,AppIcon.appiconset/Contents.json,AdGodLogo.imageset/Contents.json}`（`AccentColor = #67B279`）。
- `ios/AdGodCore/Sources/AdGodCore/Resources/{starter_filters.txt,starter_dns_filters.txt,starter_threats.txt}`（Unix LF：`6,530` / `2,616` / `501` 字节）。

#### 纯 Swift 核心包 `ios/AdGodCore/`（支持 `macOS(.v13)` & `iOS(.v16)`，零 UIKit/NetworkExtension 依赖）
- `ios/AdGodCore/Package.swift`
- **Models**：
  - `ios/AdGodCore/Sources/AdGodCore/Models/AppSettings.swift`（完整配置模型 + 向后兼容缺省字段解码 + `syncDeviceId` 自动生成）
  - `ios/AdGodCore/Sources/AdGodCore/Models/CrossPlatformConfigV1.swift`（§4 Schema v1 互导、零凭据泄露导出、恢复隔离、`IsoTimestamp` 定宽 UTC 毫秒）
  - `ios/AdGodCore/Sources/AdGodCore/Models/StatisticsModels.swift`（§5 `24h`/`7d`/`30d`/`all` 零填充连续时间线、精确对账不变量、空域名防写入、拦截率上限钳制 `100%`）
  - `ios/AdGodCore/Sources/AdGodCore/Models/CompanyDb.swift`（完整移植只读参考 `src-tauri/src/engine/company_db.rs`）
  - `ios/AdGodCore/Sources/AdGodCore/Models/AppGroupStore.swift`（App Group `group.com.adgod.ios` 跨进程共享配置/Safari 规则/统计日志 + 私有目录 `webdav_sync_baseline.json`）
- **Engine**：
  - `ios/AdGodCore/Sources/AdGodCore/Engine/BuiltinAssets.swift`（`Bundle.module` 加载内置规则）
  - `ios/AdGodCore/Sources/AdGodCore/Engine/DnsFilterEngine.swift`（`||domain^`、`@@||domain^`、hosts、`/regex/`、`$important`、威胁列表分类及严格防误杀跳过路径/CSS/HTTP-only 修饰符）
  - `ios/AdGodCore/Sources/AdGodCore/Engine/ContentBlockerConverter.swift`（编译 `blockerList.json`：纯 ASCII WebKit 安全正则无 `|`/`{m,n}`/`(?:...)`、`if-domain`/`unless-domain` 严格互斥、150,000 条安全截断保留白名单、支持 `allowlist` 与 `allowlistInverted`、内置校验器 `validateBlockerJson` 与 noop 安全回退）
- **Import**：
  - `ios/AdGodCore/Sources/AdGodCore/Import/AdGodHomeImport.swift`（§6.3 `adgod://home?...` 与 `.adgod-home.json` 解析、协议白名单拦截 `javascript:`/`file:`、`v <= 1`、`cid` 校验、`doq` 自动降级 `doh -> dot -> udp`、DoH `/dns-query/<cid>` 防重拼接、Token 脱敏、JSON 自动识别 Home Profile vs Schema v1）
- **WebDAV (§10 & §11)**：
  - `ios/AdGodCore/Sources/AdGodCore/WebDAV/WebDavModels.swift`（路径/防穿越校验、备份正则严格隔离 `adgod-sync-state*.json`、`remoteFingerprint`、32 MB 下载上限）
  - `ios/AdGodCore/Sources/AdGodCore/WebDAV/WebDavCrypto.swift`（`CommonCrypto` `CCKeyDerivationPBKDF` PBKDF2-HMAC-SHA256 `200,000` 次迭代 + `CryptoKit` `AES.GCM` AAD `"adgod-backup-v1"` + `ciphertext || 16B tag`，与 Rust `ring` / Android 二进制互通）
  - `ios/AdGodCore/Sources/AdGodCore/WebDAV/WebDavXmlParser.swift`（命名空间/大小写无关 `XMLParser`，忽略 `404 propstat`、目录自身与 `%2F`/`..` 穿越）
  - `ios/AdGodCore/Sources/AdGodCore/WebDAV/WebDavClient.swift`（`URLSession` `PROPFIND`/递归 `MKCOL`/`PUT`/`GET`/`DELETE`、Basic Auth、作用域自签 TLS、`ETag`/`If-Match`、412/501 检测、保留策略仅清理 `sourceApp == "ios"`）
  - `ios/AdGodCore/Sources/AdGodCore/WebDAV/WebDavSyncEngine.swift`（§11 三方基线含 `remoteFingerprint` + `syncedScope` 隔离、首次同步防复活 `1970-01-01T00:00:01.000Z`、LWW 墓碑与 90 天 GC、内置过滤器降级防二次同步复活、云端 `doq` 跨多次同步保留不生墓碑、无差异跳过 `PUT`、`412` 重拉重并重试 1 次、`501` 降级、加密防分叉与明文迁加密删旧明文、配置隔离）
- **单元测试 `ios/AdGodCore/Tests/AdGodCoreTests/`（7 个测试文件）**：
  - `CrossPlatformConfigTests.swift`、`ContentBlockerConverterTests.swift`、`DnsFilterEngineTests.swift`、`AdGodHomeImportTests.swift`、`WebDavCryptoAndXmlTests.swift`（含 Python `hashlib.pbkdf2_hmac` 字节级 KAT 校验）、`WebDavSyncEngineTests.swift`、`StatisticsTests.swift`。

#### App Extensions
- `ios/SafariContentBlocker/ContentBlockerRequestHandler.swift`（读取并校验 App Group `blockerList.json`，缺失或异常时自动重编或安全回退最小合法 noop 规则集）。
- `ios/PacketTunnel/DnsPacketCodec.swift` & `ios/PacketTunnel/PacketTunnelProvider.swift`（纯 DNS 路由 `10.111.222.2/32` 本地 VPN 隧道、IPv4/UDP:53 解析与校验和封装、`0.0.0.0`/`::`/`NXDOMAIN` 拦截响应、DoH RFC 8484 POST / DoT `NWConnection` TLS 853 / UDP 转发、上游域名自举防死锁旁路、热重载配置与实时统计/日志写入 App Group）。

#### SwiftUI 主应用（`ios/AdGodApp/Sources/`）
- `AdGodApp.swift`、`AppState.swift`（`onOpenURL`、`NEVPNStatus` 监听、定时 + 12 秒防抖自动同步、统一防重入）。
- `Theme/AdGodTheme.swift`（`#67B279` 品牌色、浅/深色 Token、发丝分割线与扁平卡片）& `L10n/AppStrings.swift`（`zh-CN` / `en-US` 双语）。
- `Services/{SafariBlockerCoordinator.swift,DnsProfileCoordinator.swift,TunnelCoordinator.swift,WebDavCoordinator.swift}`。
- `Views/{ContentView.swift,HomeView.swift,ProtectionView.swift,ActivityView.swift,StatisticsView.swift,SettingsView.swift,WebDavSectionView.swift,HomeImportSheet.swift}`（5 Tab 现代扁平导航 + 首页大号胶囊开关与翠绿光晕 + Safari/双模 DNS/AdGod Home/跟踪保护 + 实时过滤日志一键屏蔽/放行 + 统计图表 + WebDAV 双向同步 7 项范围/缺密弹窗/快照恢复删除二次确认 + `HomeImportSheet` 全局确认弹窗）。

### 2. 静态校验与自审摘要
- **Python 全量静态审计（58 文件，41 份 Swift）**：`Errors: 0`（全部通过）。
  - **Swift 语法与平台纯净度**：全部 41 份 `.swift` 括号/引号/注释严格平衡；`AdGodCore/` 零 UIKit/SwiftUI/SafariServices/NetworkExtension/Network 导入；`AdGodCore/Sources/` 中全部 `public struct` 均具备显式 `public init`；全部 `AdGodApp/` 视图满足 iOS 16 `ViewBuilder` ≤ 10 子视图约束、零 iOS 17+ 专属 API、零 tuple keypath、`@MainActor deinit` 安全隔离。
  - **配置文件合法性**：`project.yml` 通过 PyYAML 解析且全部引用路径存在；3 份 `Info.plist` 与 3 份 `.entitlements` 通过 `plistlib` 解析且声明 `group.com.adgod.ios` 与 `packet-tunnel-provider`；全部 `.json` 通过 `json.load`。
  - **品牌、版本与换行**：全目录 `AdGuard` 品牌残留 `0`；版本冻结 `1.0.2` / `10002`；全部文本文件严格 Unix LF（`0` CRLF）。
  - **图标校验**：`AppIcon-1024.png` 为 `(1024, 1024) RGB` 无 Alpha 通道（`92,711` 字节）；`adgod-logo.png` 为 `(256, 256) RGBA`（`4,772` 字节）。
  - **PBKDF2 跨端测试向量**：使用 Python `hashlib.pbkdf2_hmac('sha256', b'AdGod-Pass-2027!', bytes(range(16)), 10000, 32)` 预计算 KAT 写入 `WebDavCryptoAndXmlTests.swift`，用于在 `macos-latest` CI `swift test` 中验证 CommonCrypto 与 Rust/Android 字节级互通。

### 3. 待云端验证 / 跨端事项
- **云端 CI 验证**：宿主机为 Windows，无法本地执行 `swift test` / `xcodegen` / `xcodebuild`；请总控安排通过 GitHub Actions `macos-latest` 执行：
  1. `cd ios/AdGodCore && swift test`
  2. `cd ios && xcodegen generate && xcodebuild -project AdGod.xcodeproj -scheme AdGod -configuration Release -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" build`
- **无阻塞 / 无契约变更请求**：全部能力严格对齐 `PROTOCOL.md` v1.0.2 §1–§6、§10、§11。
