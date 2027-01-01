# AdGod 全局需求看板与依赖图（ROADMAP）

> **维护方**：总控主对话（Master Coordinator）独占维护；各子对话仅只读参考。
> **最后更新**：2027-01-01 ｜ **统一版本**：`1.0.2`
> **调度模式**：总控内部直连各端子代理（`adgod-desktop-worker` / `adgod-android-worker` / `adgod-ios-worker` / `adgod-home-worker` / `adgod-ops-worker`）+ `docs/sync/` 持久文档（免手动复制；`MCP Agent Mail` 已停用）｜ 规则文件 [AGENTS.md](../../AGENTS.md)

---

## 1. 全局红线速查

- **品牌与视觉**：品牌名严格为 `AdGod`（`A`、`G` 大写：`AdGod`、`AdGod AdBlocker`、`AdGod for macOS`、`AdGod for Android`、`AdGod for iOS`、`AdGod Home`），主强调色 `#67B279`。
- **版本号冻结**：全端当前为 `1.0.2`（Android `versionCode = 10002`，iOS `CURRENT_PROJECT_VERSION = 10002`）；未经用户明确要求，任何端均不得擅自修改版本号。
- **环境与并发红线**：
  - 宿主机为 Windows PowerShell 5.1（严禁使用 `&&` / `||`）。
  - 严禁修改 Windows 系统代理（`127.0.0.1:7890` / FlClash），严禁触碰 `e:\WorkSpace\RustGuard`。
  - 并发期间严禁执行 `git checkout` / `git reset` / `git clean`。
  - 前端打包统一复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python；桌面端 Rust 测试使用 `cargo test --lib --release`；Android 端保留 `gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置。
- **规范来源**：跨端契约与调度流程详见 [PROTOCOL.md](./PROTOCOL.md)。

---

## 2. 全平台基线全景表（v1.0.2）

| 端 | 独占目录与文档 | 技术栈与基线能力 | 已核验测试与构建产物（磁盘实测） | 待关注 / 备选后续项 |
| :--- | :--- | :--- | :--- | :--- |
| **Desktop (Windows & macOS) & Extension** | 目录：`src/`、`src-tauri/`、`extension/`、`package.json`、`README.md`<br>任务单：[tasks/desktop.md](./tasks/desktop.md)<br>回执：[reports/desktop.md](./reports/desktop.md)（已提交 `T-20270101-03` 回执） | Windows 11 & macOS 12+ Tauri v2 + Rust + React 19 客户端（Windows WinDivert 2.2.2 + 计划任务自启 + WebView2 白屏防抖；macOS 原生 `networksetup` 代理/DNS + LaunchAgent 自启 + Keychain 证书 + `adgod://` URL Scheme `RunEvent::Opened` + 毛玻璃窗口 + `icon.icns`；五端 WebDAV 加密备份与三方基线 LWW 双向智能同步；SQLite 统计与 `AdGod Home` 一键导入）+ Chrome/Edge/Firefox MV3 扩展（`1.0.2`） | Rust：`cargo test --lib --release` → `63 passed; 0 failed; 1 ignored`<br>`dist/assets/index.js`（`531,661 B`）<br>`src-tauri/target/release/adgod.exe`（`28,050,432 B`，`1.0.2`）<br>`src-tauri/icons/icon.icns`（`262,555 B`）<br>`extension/adgod-firefox.xpi`（`141,694 B`，`1.0.2`） | macOS `.dmg`（`arm64`/`x64`）与实机 Rust 测试由 `.github/workflows/build-apple-macos-ios.yml` 在 `macos-15` Runner 构建验证。 |
| **Android**（AdGod for Android） | 目录：`android/`（`1.0.2` / `versionCode = 10002`）<br>任务单：[tasks/android.md](./tasks/android.md)<br>回执：[reports/android.md](./reports/android.md)（已提交 `T-20270101-04` 回执） | 5 模块 Gradle 工程，Kotlin `2.1.0` + Jetpack Compose M3，本地 `VpnService`（Android 15 真机实测全绿）、Magisk / KernelSU / SukiSU / APatch 官方规范系统 CA 模块（`v1.0.2`/`10002`）、SQLite 3.x 兼容统计、`AdGod Home` 一键导入、五端 WebDAV 加密备份与三方基线 LWW 双向智能同步、纯白底桌面原图 PNG 图标、官网 v4.16 5 Tab 扁平 UI | JVM 单测：`76 passed; 0 failed`<br>`:app:compileReleaseKotlin` 通过，`HS_ERR=0`<br>`android/app/build/outputs/apk/debug/app-debug.apk`（`23,304,963 B`，`1.0.2` / `10002`） | 可按需推送真机或打正式签名 Release APK。 |
| **iOS**（AdGod for iOS） | 目录：`ios/`（`1.0.2` / Build `10002`）<br>任务单：[tasks/ios.md](./tasks/ios.md)<br>回执：[reports/ios.md](./reports/ios.md)（已提交 `T-20270101-06` 回执） | Swift 5.10 + SwiftUI 5 Tab + `AdGodCore` SwiftPM 核心包（零第三方依赖）+ `SafariContentBlocker` 扩展 + `PacketTunnel`（纯 DNS 路由本地 VPN）+ `NEDNSSettingsManager` 系统加密 DNS、`adgod://home` 确认导入、五端 WebDAV `CommonCrypto`+`CryptoKit` 加密备份与三方基线 LWW 双向智能同步、`1024×1024` 纯白不透明图标 | `ios/` `58` 文件本地静态审计 `0` 错误；7 套 `XCTest`（含 PBKDF2 KAT）已就绪<br>`AppIcon-1024.png`（`92,711 B`，RGB 无 Alpha） | 由 `.github/workflows/build-apple-macos-ios.yml` 在 `macos-15` 执行 `swift test` + `xcodegen` + 无签名 `.ipa` 编译验证。 |
| **Home**（AdGod Home — NAS / Docker / OpenWrt） | 目录：`home/`（`1.0.2`）<br>任务单：[tasks/home.md](./tasks/home.md)<br>回执：[reports/home.md](./reports/home.md)（已提交 `T-20270101-05` 回执） | Rust 静态单二进制多协议 DNS（UDP/TCP/DoH/DoT/可选 DoQ）、AdGuard DNS 规则/重写/浏览安全/家长控制/33 项服务禁用、SQLite WAL 统计对账、Argon2id/Token 鉴权、`/api/v1/*`、`POST /control/client-import-profile` 一键导入（支持 `desktop`/`macos`/`android`/`ios`）、五端 WebDAV 加密备份与双向智能同步、零 CDN Web 控制台（`160.4 KB`）、Docker 与 OpenWrt `1.0.2` 打包工程 | lib 单测：`27 passed; 0 failed`<br>E2E：`3 passed; 0 failed`<br>实机 `1.0.2` 冒烟：`6/6` 通过<br>`--no-default-features --locked` 通过<br>`home/target/release/adgod-home.exe`（`19,513,856 B`，`1.0.2`） | 多架构 Docker 镜像与 Linux 静态包由 `.github/workflows/build-home-docker-openwrt.yml`（默认 `1.0.2`）自动构建。 |

---

## 3. 当前活跃任务看板（Active Tasks）

| 任务编号 | 归属端 | 标题 | 优先级 | 前置依赖 | 状态 | 备注 |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `T-20270101-03` | **Desktop (Win & macOS) & Extension** | 升级至 `1.0.2`、原生扩展 `AdGod for macOS`（Tauri v2）与五端 WebDAV 兼容 | `P0` | 无 | `VERIFIED` | 总控验收通过（63/63 单测、`adgod.exe` `28,050,432 B`、`icon.icns`、`Info.plist`、全清单 `1.0.2`） |
| `T-20270101-04` | **Android** | 升级至 `1.0.2`（`versionCode = 10002`）并扩展 WebDAV 五端 `sourceApp` 兼容 | `P1` | 无 | `VERIFIED` | 总控验收通过（76/76 单测、APK `23,304,963 B`、`1.0.2` / `10002`） |
| `T-20270101-05` | **Home** | 升级至 `1.0.2`、扩展 WebDAV 五端 `sourceApp` 与一键导入 `macos`/`ios` 适配 | `P1` | 无 | `VERIFIED` | 总控验收通过（27 lib + 3 E2E + OpenWrt + 6/6 `1.0.2` 冒烟、`adgod-home.exe` `19,513,856 B`） |
| `T-20270101-06` | **iOS** | 从零构建完整 `AdGod for iOS`（`1.0.2`：`AdGodCore` + SwiftUI + Safari + VPN/DNS 隧道） | `P0` | 无 | `VERIFIED` | 总控验收通过（`ios/` 58 文件零第三方依赖、静态审计 0 错误、已配 `macos-15` CI） |
| `T-20270101-02` | **Home** | 完善 Docker / OpenWrt 一体部署配置（Dockerfile、Compose、Makefile、README 与 LF 校验） | `P1` | 无 | `VERIFIED` | 总控验收通过（11/11 文件严格 LF，`adgod-ops-worker` 已接手打 `.tar.gz` 与新增 CI） |
| `T-20270101-01` | **Desktop & Extension** | 重打含 WebDAV 双向同步的 Windows NSIS 安装包（`AdGod_1.0.1_x64-setup.exe`） | `P1` | `T-20261231-07` | `VERIFIED` | 总控核验通过（`7,136,529 B`，SHA-256 `B5EB2713...`，版本冻结 `1.0.1`） |
| `T-20261231-07` | **Desktop & Extension** | 新增 WebDAV 双向智能同步（三方基线墓碑合并、可选范围与自动防抖） | `P1` | 无 | `VERIFIED` | 总控抽查验收通过（56/56 单测、`adgod.exe` `28,119,040 B`，版本冻结 `1.0.1`） |
| `T-20261231-08` | **Android** | 新增 WebDAV 双向智能同步（三方基线墓碑合并、可选范围与自动防抖） | `P1` | 无 | `VERIFIED` | 总控复核返修终验通过（76/76 单测、APK `23,965,170 B`，版本冻结 `1.0.1` / `10001`） |
| `T-20261231-09` | **Home** | 新增 WebDAV 双向智能同步（`/control/webdav/sync`、墓碑合并、白名单只读落地与 UI） | `P1` | 无 | `VERIFIED` | 总控复核返修终验通过（26 lib + 3 E2E + 11/11 冒烟、`adgod-home.exe` `19,509,248 B`，版本冻结 `1.0.1`） |
| `T-20261231-06` | **Desktop & Extension** | 完善全仓 `.gitignore`，防止上传构建产物、缓存与敏感/临时文件 | `P1` | 无 | `VERIFIED` | 2026-12-31 总控验收通过（55/55 产物忽略、31/31 源码保护；已建长期杂务子代理 `adgod-ops-worker` 移出 4,072 个历史产物索引） |
| `T-20261231-05` | **Android** | 按 Magisk / KernelSU / SukiSU / APatch 官方规范重构 Root `su` 调用与系统 CA 模块脚本 | `P1` | 无 | `VERIFIED` | 2026-12-31 总控验收通过（移除 `hasSuBinary` 硬拦、`su --mount-master`、`/data/adb/{ksud,apd}`、修复 `nsenter` 跨命名空间挂载与 `>=20` CA 安全门槛，67/67 单测） |
| `T-20261231-04` | **Android** | 安卓端图标直接复用桌面端图标原图（消除手绘矢量差异） | `P1` | 无 | `VERIFIED` | 2026-12-31 总控目视抽查通过（纯白 `#FFFFFF` 底 + 桌面 `icon.png` 高清前景 PNG + 应用内原图，62/62 单测） |
| `T-20261231-03` | **Desktop & Extension** | 重新打包 Windows 桌面端 NSIS 安装包（`AdGod_1.0.1_x64-setup.exe`） | `P1` | `T-20261231-02` | `VERIFIED` | 2026-12-31 总控验收通过（`6,960,848 B`，SHA-256 已核验） |
| `T-20261231-02` | **Desktop & Extension** | 修复 Windows 桌面端引导完成白屏与开机自启整屏白屏（GitHub Issue） | `P0` | 无 | `VERIFIED` | 2026-12-31 总控验收通过（原子导航栈修引导白屏 + WebView2 延迟创建/目录隔离/看门狗/PT10S 延迟修自启白屏） |
| `T-20261231-01` | **Android** | 连接用户 ADB 真机实测断网根因、彻底修复并真机验证联网恢复 | `P0` | 无 | `VERIFIED` | 2026-12-31 vivo V2241A Android 15 真机全套闭环实测全绿（根治 `tun0 O_NONBLOCK` 102% CPU、`SocketAdaptor` 全双工死锁、Android 15 跨线程 `soTimeout` 失效，62/62 单测） |
| `T-20261230-01` | **Android** | 根治广告拦截规则误杀（QQ/主流 App 断网）与真机 TCP/UDP/HTTPS 传输稳定性缺陷 | `P0` | 无 | `VERIFIED` | 2026-12-30 总控验收通过（规则白名单与路径修复 + 纯域名 SNI + TCP 流控重传 + NIO UDP + 长连接加固 + 新增 10 项回归测试） |
| `T-20261228-02` | **Android** | 已 Root 设备 Magisk 模块安装系统 CA 证书 + 去除安卓图标白底 | `P1` | 无 | `VERIFIED` | 2026-12-28 总控验收通过（Magisk/KSU/APatch 系统 CA 模块 + 全绿底无白边图标 + 3 项新增单测） |
| `T-20261228-01` | **Android** | 紧急排查并根治开启本地 VPN 防护后全机应用断网（无网络）缺陷 | `P0` | 无 | `VERIFIED` | 2026-12-28 总控验收通过（定位并根治 12 项断网根因 + 新增 6 项包级端到端回归测试，待真机实测） |
| `T-20261227-08` | **Android** | 全面修复 Android 闪退缺陷并按官网 AdGuard for Android v4 风格统一视觉与图标 | `P0` | 无 | `VERIFIED` | 2026-12-27 总控抽查验收通过（10 类闪退根治 + 绿盾白勾图标 + 官网 v4.16 5 Tab 重构） |
| `T-20261227-05` | **Desktop & Extension** | 新增 WebDAV 云端备份与恢复（可选加密、自动定时与跨端恢复） | `P1` | 无 | `VERIFIED` | 2026-12-31 总控验收通过（随 `T-20261231-02` 收尾验证，含 8 项新增 Rust 单测） |
| `T-20261227-06` | **Android** | 新增 WebDAV 云端备份与恢复（可选加密、自动定时与跨端恢复） | `P1` | 无 | `VERIFIED` | 2026-12-27 总控抽查验收通过（含 8 项 WebDAV 专项单测） |
| `T-20261227-07` | **Home** | 新增 WebDAV 云端备份与恢复（`/control/webdav/*`、可选加密、定时与控制台 UI） | `P1` | 无 | `VERIFIED` | 2026-12-31 总控验收通过（22 lib + 2 E2E + 12/12 实机冒烟全绿，`adgod-home.exe` `18,667,520 B` 已重编） |
| `T-20261227-04` | **Android** | 修复 `.adgod-home.json` 空 `clientId` (`null`) 与缺省 `proto` 回退兼容 | `P1` | 无 | `VERIFIED` | 2026-12-27 总控子代理交付抽查验收通过 |
| `T-20261227-01` | **Home** | 增加一键导入 Desktop / Android 客户端（深链、离线二维码、配置包） | `P1` | 无 | `VERIFIED` | 2026-12-27 总控抽查验收通过 |
| `T-20261227-02` | **Desktop & Extension** | 适配 `adgod://home` 深度链接与一键导入 `AdGod Home` | `P1` | 无 | `VERIFIED` | 2026-12-27 总控抽查验收通过 |
| `T-20261227-03` | **Android** | 适配 `adgod://home` 深度链接与一键导入 `AdGod Home` | `P1` | 无 | `VERIFIED` | 2026-12-27 主体验收通过；空字段边界已单列 `T-20261227-04` |

---

## 4. 跨端架构与依赖图

```mermaid
flowchart LR
    MC["总控主对话 (Master Coordinator)"]
    PROT["PROTOCOL.md / ROADMAP.md"]
    TASKS["docs/sync/tasks/*.md"]
    REPORTS["docs/sync/reports/*.md"]

    DESK["Desktop & Extension (src, src-tauri, extension)"]
    AND["Android (android)"]
    HOME["Home (home)"]
    ASSETS["共享只读资产 (src-tauri/assets/*, company_db.rs)"]

    MC --> PROT
    MC --> TASKS
    TASKS --> DESK
    TASKS --> AND
    TASKS --> HOME
    DESK --> REPORTS
    AND --> REPORTS
    HOME --> REPORTS
    REPORTS --> MC

    ASSETS -.->|"只读复用 / 构建同步"| AND
    ASSETS -.->|"只读复用 / 移植"| HOME
    DESK <-->|"桌面联动桥 (127.0.0.1:18081)"| DESK
    DESK -->|"LAN DNS + /api/v1/info"| HOME
    AND -->|"LAN DNS + /api/v1/info"| HOME
    HOME -.->|"adgod://home 一键导入 / 离线二维码"| DESK
    HOME -.->|"adgod://home 一键导入 / 离线二维码"| AND
```

---

## 5. 历史基线归档

v1.0.1 初始构建阶段的早期点对点协作记录保存在以下只读归档文件中：
- [STATUS.md](./STATUS.md) — 初始三端能力与验证详情
- [MESSAGES.md](./MESSAGES.md) — 早期跨端规范确认记录（4 条均已 `DONE`）
