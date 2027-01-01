# AdGod 任务单 — iOS

- **归属端**：iOS（`AdGod for iOS` — iOS 16+，Swift + SwiftUI + `AdGodCore` SwiftPM + Safari Content Blocker + `NEPacketTunnelProvider` / `NEDNSSettingsManager`）
- **独占可写目录**：`ios/`
- **共享只读参考**：`src-tauri/assets/*`、`src-tauri/icons/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`（严禁修改）
- **专属回执文件**：[reports/ios.md](../reports/ios.md)（由 `adgod-ios-worker` 创建并维护，主对话只读）
- **调度子代理**：`adgod-ios-worker`（独占 `ios/**`, `docs/sync/reports/ios.md`）
- **契约与看板**：[PROTOCOL.md](../PROTOCOL.md) ｜ [ROADMAP.md](../ROADMAP.md)

## 本端红线与构建提醒
1. **品牌与视觉**：严格使用 `AdGod` / `AdGod for iOS`（`A`、`G` 大写），主色 `#67B279`，支持深浅色与中英双语；AppIcon 直接基于 `src-tauri/icons/icon.png` 生成 `1024x1024` 纯白不透明 RGB PNG（无 Alpha 通道）。
2. **版本号**：`MARKETING_VERSION = 1.0.2`，`CURRENT_PROJECT_VERSION = 10002`（严禁擅自更改）。
3. **环境红线**：宿主机为 Windows PowerShell 5.1（严禁 `&&` / `||`）；严禁修改系统代理（`127.0.0.1:7890`）；严禁触碰 `e:\WorkSpace\RustGuard`；严禁执行 `git checkout` / `git reset` / `git clean`。
4. **验证纪律**：Windows 本地无 Xcode/Swift，须用 Python 对全部 Swift 源码、`Package.swift`、`project.yml`、`Info.plist`、`.entitlements`、内置资源与图标做完整静态核验，确保 GitHub Actions `macos-latest` 云端 `swift test` + `xcodegen` + `xcodebuild` 一次编译通过。

---

## 任务队列

<!-- 主对话在此行下方顶部追加新任务卡 -->

## [T-20270101-06] 从零构建完整 `AdGod for iOS` 工程（`v1.0.2`：AdGodCore + SwiftUI App + Safari 扩展 + VPN/DNS 隧道）
- **状态**：VERIFIED（2027-01-01 总控抽查验收通过：`ios/` 58 文件零第三方依赖、CryptoKit+CommonCrypto 跨端加密互通校验、1024×1024 无 Alpha 图标与静态审计 0 错误；已配 GitHub Actions `macos-15` 云端 `swift test` + `xcodebuild` 验证）
- **优先级**：P0
- **前置依赖**：无（契约已更新至 `PROTOCOL.md` v1.0.2，与其他端并行）
- **目标与背景**：首次构建完整、规范、可在 Xcode 16 / macOS CI 直接 `swift test` 与 `xcodebuild` 编译打包的 **`AdGod for iOS`（`v1.0.2` / Build `10002`）** 原生 Swift + SwiftUI 多 Target 工程，全面支持 Safari 内容拦截、系统加密 DNS + 本地 VPN DNS 拦截隧道、`AdGod Home` 一键导入与 WebDAV 加密备份及双向智能同步。
- **明确改动范围**（仅限 `ios/` 与新建 `docs/sync/reports/ios.md`；零外部第三方 SwiftPM 依赖，全部使用 Apple 原生框架 `Foundation` / `SwiftUI` / `CryptoKit` / `CommonCrypto` / `NetworkExtension` / `SafariServices` / `Network` / `Combine` / `UniformTypeIdentifiers`）：
  1. **工程脚手架与构建配置（`ios/`）**：
     - `ios/project.yml`（XcodeGen 规范，iOS `16.0+`，`MARKETING_VERSION: "1.0.2"`，`CURRENT_PROJECT_VERSION: "10002"`，Swift `5.10`，App Group `group.com.adgod.ios`），声明 3 个 Target 并引入本地 SwiftPM 包 `AdGodCore`：
       1. `AdGod`（主 App，Bundle ID `com.adgod.ios`，注册 `adgod://` URL Scheme、`UTExportedTypeDeclarations` / 文档打开 `.json`）
       2. `SafariContentBlocker`（App Extension，Bundle ID `com.adgod.ios.SafariContentBlocker`，`NSExtensionPointIdentifier = com.apple.Safari.content-blocker`）
       3. `PacketTunnel`（App Extension，Bundle ID `com.adgod.ios.PacketTunnel`，`NSExtensionPointIdentifier = com.apple.networkextension.packet-tunnel`）
     - 同步准备三份 `Info.plist`、三份 `.entitlements`（App Group `group.com.adgod.ios`，主 App + PacketTunnel 声明 `packet-tunnel-provider`；提供清晰的 Xcode / AltStore / TrollStore / GitHub Actions 无签名构建说明 `ios/README.md`）。
     - 复用只读资产：将 `src-tauri/assets/starter_filters.txt`、`starter_dns_filters.txt`、`starter_threats.txt` 拷贝到 `ios/AdGodCore/Sources/AdGodCore/Resources/`（SwiftPM `.process("Resources")`），并基于 `src-tauri/icons/icon.png` 用 Pillow 生成 `ios/AdGodApp/Resources/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png`（1024×1024 纯白不透明 RGB、无 Alpha 通道）与透明原图 `AdGodLogo.imageset/adgod-logo.png` + `Contents.json`。
  2. **纯 Swift 核心包 `ios/AdGodCore/`（`Package.swift`，支持 `macOS(.v13)` & `iOS(.v16)` 以便在 macOS Runner 直接运行 `swift test`！）**：
     - **`Models/`**：
       - `AppSettings.swift`：完整配置模型（`AdBlockerSettings`, `DnsSettings`, `StealthSettings`, `WebDavSettings` + `WebDavSyncScope`, `AdGodHomeSettings`, `GeneralSettings`, `SafariBlockerSettings`），支持旧配置缺省字段安全解码。
       - `CrossPlatformConfigV1.swift`：严格对齐 `PROTOCOL.md` §4（`schemaVersion = 1`, `sourceApp = "ios"`, 导出不含 WebDAV/Token 等敏感信息）。
       - `StatisticsModels.swift`：严格对齐 §5（`24h`/`7d`/`30d`/`all` 零填充连续时间线与对账不变量）+ `AppGroupStatsStore`（共享 App Group JSON/轻存储，App 与 PacketTunnel 实时互通统计与过滤日志）。
       - `CompanyDb.swift`：移植核心域名→公司/分类映射表（只读参考 `src-tauri/src/engine/company_db.rs`）。
     - **`Engine/`**：
       - `DnsFilterEngine.swift`：完整 AdGuard DNS 规则引擎（`||domain^`、`@@||domain^`、hosts、`/regex/`、`$important`、仅允许支持修饰符防误杀、跳过路径/CSS 规则，同步参考 Android `DnsFilterEngine` 防误杀规范）+ 内置 `starter_dns_filters.txt` / `starter_threats.txt` 加载。
       - `ContentBlockerConverter.swift`：将 AdGuard/EasyList 网络与元素隐藏规则（`||domain^`、`@@||domain^`、`$third-party`、`##selector`、`#@#selector`、`allowlist`、`allowlistInverted`、隐私追踪器规则）转换为 Apple Safari `blockerList.json`（严格遵守 Safari Content Blocker 正则 ASCII 限制、上限 `150,000` 条安全截断、`if-domain`/`unless-domain` 互斥规范，保证零无效 JSON 导致 Safari 拒绝加载！）。
     - **`Import/`**：
       - `AdGodHomeImport.swift`：严格对齐 `PROTOCOL.md` §6.3 解析 `adgod://home?...` 与 `.adgod-home.json`（白名单协议校验、拒绝 `javascript:`/`file:`、`v <= 1`、`cid` 校验、`doq` 自动降级 `doh -> dot -> udp` 并返回降级提示、DoH `/dns-query/<cid>` 防重拼接、Token 脱敏）。
     - **`WebDAV/`**：
       - `WebDavModels.swift`：`WebDavPaths`（`adgod-backup-(desktop|macos|android|ios|home)-...` 与 `adgod-sync-state[.adgod.enc].json` 严格互斥、URL/目录/防穿越校验、`remoteFingerprint`）。
       - `WebDavCrypto.swift`：使用 `CommonCrypto`（`CCKeyDerivationPBKDF`, `kCCPRFHmacAlgSHA256`, 16B 随机 salt, `200000` 迭代, 解密校验 `10_000..=2_000_000`）+ `CryptoKit`（`AES.GCM.seal/open`, 12B 随机 nonce, AAD `"adgod-backup-v1"`, `ciphertext || 16B tag` Base64）实现与 Rust `ring` / Android 完全二进制互通的 §10.3 加密信封。
       - `WebDavXmlParser.swift`：命名空间/大小写无关 XML 解析器（基于 `XMLParser`，忽略 `404 propstat` 与目录本身，百分号解码防穿越）。
       - `WebDavClient.swift`：`URLSession` WebDAV 客户端（`PROPFIND` Depth 1、递归 `MKCOL`、`PUT`/`GET`/`DELETE`、Basic Auth、按需自签 TLS delegate、`ETag`/`If-Match`）。
       - `WebDavSyncEngine.swift`：严格对齐 `PROTOCOL.md` §11（规范键、定宽 UTC 毫秒时间戳 `YYYY-MM-DDTHH:MM:SS.sssZ`、三方基线 `webdav_sync_baseline.json` 含 `remoteFingerprint` 与 `syncedScope` 隔离、首次同步防复活 `1970-01-01T00:00:01.000Z`、LWW 墓碑合并与 90 天 GC、内置过滤器墓碑降级防二次同步复活、保留云端 `doq` 不误删、无差异跳过 `PUT`、`412` 重拉重并重试 1 次、`501` 降级、加密防分叉与明文迁加密删旧明文、隔离红线）。
     - **`Tests/AdGodCoreTests/`**：全面 `XCTest` 套件（覆盖 Schema v1、Safari Content Blocker JSON 合法性/白名单/反选、DNS 过滤防误杀、`adgod://home` 解析与 `doq` 降级、WebDAV `PBKDF2+AES-GCM` 加解密往返/错密/篡改/迭代越界、XML 解析防穿越、§11 首次防复活/墓碑/GC/内置过滤器二次同步不复活/未勾选分区不污染基线/保留 `doq`/本机配置隔离）——确保在 GitHub Actions `macos-latest` 运行 `swift test` 全绿！
  3. **Safari Content Blocker Extension（`ios/SafariContentBlocker/ContentBlockerRequestHandler.swift`）**：
     - 从 App Group 共享目录读取编译好的 `blockerList.json`（缺失时安全回退最小合法空规则集 `[{"trigger":{"url-filter":"^https?://adgod-noop\\.invalid/"},"action":{"type":"block"}}]` 防止 Safari 报错）。
  4. **Local VPN / DNS Packet Tunnel Extension（`ios/PacketTunnel/PacketTunnelProvider.swift` + `DnsPacketCodec.swift`）**：
     - 配置轻量纯 DNS 路由本地 VPN（仅接管虚拟 DNS `10.111.222.2`，不截断全机普通 TCP 业务流从而零断网/极低耗电！），解析 IPv4/UDP:53 DNS 查询数据包，经 `DnsFilterEngine` 过滤（拦截返回 `0.0.0.0`/`::` 或 `NXDOMAIN`），放行则通过 DoH（`URLSession` RFC 8484 POST）/ DoT（`NWConnection` TLS 853）/ UDP（`NWConnection`）上游转发并回写 IPv4/UDP 响应包，同步将统计与过滤日志写入 App Group 共享存储。
  5. **SwiftUI 主应用（`ios/AdGodApp/`）**：
     - `AdGodApp.swift` + `AppState.swift`：全局状态、`onOpenURL` 捕获 `adgod://home?...` 与 `.adgod-home.json`、管理 `NEVPNManager` / `NETunnelProviderManager`、`NEDNSSettingsManager`（系统原生 DoH/DoT 无需 VPN 也能生效）、`SFContentBlockerManager.reloadContentBlocker`、App Group 共享配置同步、WebDAV 定时/防抖自动同步与统一防重入锁。
     - `Theme/AdGodTheme.swift` + `L10n/AppStrings.swift`：品牌色 `#67B279`、深浅色、中英双语（严格 `AdGod` / `AdGod for iOS`）。
     - **5 Tab 现代扁平界面**（对齐 `PROTOCOL.md` §2）：
       1. `HomeView.swift`：顶部品牌 Logo + 标志性大号胶囊主开关 + 翠绿光晕 + 快捷模块状态（Safari 拦截 / DNS 隧道 / 系统加密 DNS / 浏览安全）+ 今日统计卡片；
       2. `ProtectionView.swift`：Safari 内容拦截管理（过滤订阅开关、用户规则、白名单、立即重编并重载 Safari 扩展）、DNS 防护（系统加密 DNS `NEDNSSettingsManager` + 本地 VPN DNS 隧道双模式、`AdGod Home` 接入配置与粘贴链接/导入文件入口）、跟踪保护开关；
       3. `StatisticsView.swift`：`24h`/`7d`/`30d`/`all` 统计总览、SwiftUI 折线/柱状图时间线、实时过滤日志查看（支持一键屏蔽/放行）；
       4. `SettingsView.swift`：主题/语言切换、WebDAV 双向智能同步（7 项范围勾选、立即同步含缺密弹窗、重置基线）与 WebDAV 历史快照备份/列表/恢复/删除（二次确认）、Schema v1 导出/导入、关于（`AdGod for iOS 1.0.2`）；
       5. `HomeImportSheet.swift`：`adgod://home` 与 `.adgod-home.json` 全局确认弹窗（严禁静默生效，展示端点预览、`doq` 降级提示、自签 TLS 提示、确认后写入并重载）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §1–§6、§10、§11。
- **验收标准**：
  1. `ios/` 下全部工程结构、`Package.swift`、`project.yml`、Info.plist、entitlements、图标（`1024x1024` 无 Alpha）与内置规则资源完整就绪。
  2. 运行 Python 静态审计脚本核验：零语法括号失配、零 `AdGuard` 品牌残留、全部 plist/JSON/YAML 合法解析、版本全为 `1.0.2`/`10002`、全部脚本与配置文件严格 Unix LF、图标尺寸与无 Alpha 校验通过。
  3. 在 `docs/sync/reports/ios.md` 顶部写入 `[T-20270101-06]` 完整回执并回报总控（后续由 GitHub Actions `macos-latest` 执行真机 `swift test` + `xcodegen` + `xcodebuild` 验证）。
- **构建与版本要求**：`MARKETING_VERSION = 1.0.2`，`CURRENT_PROJECT_VERSION = 10002`。
