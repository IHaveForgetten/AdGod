# AdGod 任务单 — Desktop & Extension

- **归属端**：Desktop & Extension（Windows 11 Tauri v2 + Rust + React 19 + Chrome/Edge/Firefox MV3 扩展）
- **独占可写目录**：`src/`、`src-tauri/`、`extension/`、`package.json`、`README.md`
- **专属回执文件**：[reports/desktop.md](../reports/desktop.md)（已由 Desktop 子对话创建与维护，主对话只读）
- **调度子代理**：`adgod-desktop-worker`（独占 `src/**`, `src-tauri/**`, `extension/**`, `package.json`, `README.md`, `docs/sync/reports/desktop.md`）
- **契约与看板**：[PROTOCOL.md](../PROTOCOL.md) ｜ [ROADMAP.md](../ROADMAP.md)

## 本端红线与构建提醒
1. **品牌与视觉**：严格使用 `AdGod` / `AdGod AdBlocker` / `AdGod for macOS`（`A`、`G` 大写），主色 `#67B279`。
2. **版本号**：本次已获用户明确指令升级至 `1.0.2`（`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 全部对齐 `1.0.2`）。
3. **环境红线**：宿主机为 Windows PowerShell 5.1（严禁 `&&` / `||`）；严禁修改系统代理（`127.0.0.1:7890` / FlClash）；严禁触碰 `e:\WorkSpace\RustGuard`；严禁执行 `git checkout` / `git reset` / `git clean`。
4. **构建与测试提示**：
   - 前端与扩展打包统一复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python（规避 `node.exe` / `npm.cmd` 权限限制）。
   - Rust 单元测试请使用 `cargo test --lib --release`（避开当前 `rustc 1.100.0` debuginfo 堆异常）。

## 回执格式约定
每完成或阻塞一项任务，请在 `docs/sync/reports/desktop.md` **顶部**按同一编号 `[T-YYYYMMDD-NN]` 写入：
- 状态：`DONE` / `BLOCKED` / `NEED_DECISION`
- 改动文件清单
- 测试与构建输出摘要（含产物路径与字节大小）
- 需要主对话裁决或转发给其他端的跨端问题

---

## 任务队列

<!-- 主对话在此行下方顶部追加新任务卡 -->

## [T-20270101-03] 升级 Desktop & 扩展至 `1.0.2`，原生扩展 `AdGod for macOS`（Tauri v2）支持并对齐五端 WebDAV 契约
- **状态**：VERIFIED（2027-01-01 总控验收通过：全部 8 份清单升级 `1.0.2`、63/63 Rust 单测、macOS 原生代理/LaunchAgent/Keychain/DNS/深链/`icon.icns`/`Info.plist` 就绪、`adgod.exe` `28,050,432 B`、`adgod-firefox.xpi` `141,694 B`）
- **优先级**：P0
- **前置依赖**：无（契约已更新至 `PROTOCOL.md` v1.0.2，与 Android / iOS / Home 并行）
- **目标与背景**：用户已明确要求全端升级版本号至 **`1.0.2`**，并在现有 Tauri v2 桌面端（`src/` + `src-tauri/`）上原生扩展 **`AdGod for macOS`** 支持（共享全部 React UI、Rust 过滤/DNS/SQLite/WebDAV 备份与双向智能同步引擎，补全 macOS 系统代理、LaunchAgent 自启、Keychain 根证书、`adgod://home` URL Scheme 与毛玻璃窗口），确保 Windows 本地测试与构建 100% 零回归，同时保证 GitHub Actions `macos-latest` 实机一次编过 `.app`/`.dmg`。
- **明确改动范围**（仅限 `src/`、`src-tauri/`、`extension/`、`package.json`、`README.md` 与 `docs/sync/reports/desktop.md`；零新增外部 crate / npm 依赖）：
  1. **版本号统一升级至 `1.0.2`**：
     - 更新 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 为 `"1.0.2"`；
     - 重新运行扩展打包更新 `extension/dist/` 与 `extension/adgod-firefox.xpi`（校验 `manifest.json` 版本为 `1.0.2`）。
  2. **跨端 WebDAV 枚举升级（对齐 `PROTOCOL.md` §10 & §11）**：
     - `src-tauri/src/system/webdav.rs`：
       - `BACKUP_SOURCE_APP` 按平台编译期区分：`#[cfg(target_os = "macos")] pub const BACKUP_SOURCE_APP: &str = "macos";`、`#[cfg(not(target_os = "macos"))] pub const BACKUP_SOURCE_APP: &str = "desktop";`（防止 Windows 与 macOS 快照互相清理）；
       - `BACKUP_FILE_RE` 扩展为 `^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$`；
     - `src-tauri/src/dns/home_import.rs` & `src-tauri/src/system/webdav_sync.rs`：`sourceApp` 同步识别 `desktop` / `macos` / `ios`，导出 `export_portable_config_v1` 与同步文档使用平台对应 `BACKUP_SOURCE_APP`。
     - 前端 `src/components/WebDavBackupCard.tsx` 与 `src/i18n/{zh-CN,en-US}.ts` 优雅展示 `macos` / `ios` 来源徽章与平台名称（`AdGod for macOS` / `AdGod for iOS`）。
  3. **macOS 原生平台实现（零破坏 Windows 路径，全量 `#[cfg(...)]` 清晰隔离）**：
     - **图标与 Bundle 配置**：
       - 基于 `src-tauri/icons/icon.png` 用 Python 生成标准多分辨率 `src-tauri/icons/icon.icns`（至少包含 `ic07`/`ic08`/`ic09`/`ic10` PNG chunk，兼容 macOS 12+）；
       - 新建 `src-tauri/Info.plist`：注册 `CFBundleURLTypes`（`adgod` URL Scheme，支持 `adgod://home?...`）、`NSHighResolutionCapable`；
       - 更新 `src-tauri/tauri.conf.json`：`bundle.icon` 追加 `"icons/icon.icns"`；添加 `bundle.macOS`（`minimumSystemVersion: "12.0"`、`frameworks: []`、`signingIdentity: null`）与 `app.macOSPrivateApi: true`（确保 `transparent: true` 在 macOS Tauri v2 合法编译运行！）。
     - **全量审计并补齐 `#[cfg(target_os = "macos")]` 系统模块**（审遍 `src-tauri/src/` 中所有 `windows::` / `winreg::` / `win_*` / `windivert` 引用，确保非 Windows 目标无一处未门控的 Windows-only symbol！）：
       - **系统代理（`win_proxy.rs` 或新增 `mac_proxy.rs` 统一门面）**：在 macOS 上通过 `networksetup -listallnetworkservices` 枚举启用中的网络服务（跳过带 `*` 禁用项），实现读取原代理（用于上游代理自动串联探测）、开启/关闭 HTTP & HTTPS 系统代理（`-setwebproxy` / `-setsecurewebproxy` / `-setproxybypassdomains` 含 `localhost` `*.localhost` `127.0.0.1` `::1` `10.0.0.0/8` `172.16.0.0/12` `192.168.0.0/16`）与退出时安全还原。
       - **开机自启（`win_autostart.rs` / `mac_autostart.rs`）**：在 macOS 上读写 `~/Library/LaunchAgents/com.adgod.app.plist`（指向当前可执行路径并带 `--minimized`，XML 转义严格），附纯函数 plist 生成单测（在 Windows 上也能跑单测校验 macOS plist 与 `networksetup` 解析逻辑！）。
       - **根证书管理（`win_cert.rs` / `mac_cert.rs`）**：在 macOS 上通过 `security find-certificate` 检测 Keychain 信任状态，并提供 `osascript` 提权执行 `security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain <cert>`（或用户登录钥匙串）及移除命令。
       - **系统 DNS（`win_dns.rs` / `mac_dns.rs`）**：在 macOS 上通过 `networksetup -getdnsservers` / `-setdnsservers <service> 127.0.0.1` 设置与恢复（`"Empty"`）。
       - **URL Scheme 与深链（`win_protocol.rs` & `lib.rs`）**：macOS 由 `Info.plist` 静态注册（`register_adgod_url_protocol()` 在 macOS 为安全 no-op），同时在 `src-tauri/src/lib.rs` 的 `app.run(|app_handle, event| ...)` 中处理 `#[cfg(target_os = "macos")] tauri::RunEvent::Opened { urls }`，将 `adgod://home?...` 或 `.adgod-home.json` 写入 `pending_home_import`、显示主窗口并广播 `"adgod-home-import"` 事件！
       - **窗口与毛玻璃（`win_window.rs`）**：在 macOS 上调用 `window_vibrancy::apply_vibrancy(&win, NSVisualEffectMaterial::HudWindow, None, Some(12.0))`（不使用 Windows DWM/WebView2 环境变量）。
       - **WinDivert 隔离**：所有 WinDivert 逻辑与命令在 macOS 返回明确不支持提示并默认使用 `SystemProxy` 模式；前端通过后端平台标识（或 `navigator.userAgent` / `get_dashboard_state` 扩展 `platform` 字段）在 macOS 自动隐藏 Windows 专属 WinDivert 驱动安装项、适配标题栏左侧空间/macOS 证书与自启引导文案。
     - **更新根目录 `README.md`**：简明补充 `1.0.2` 全平台列表（Windows / macOS / 浏览器扩展 / Android / iOS / Home）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§2、§4、§6.3、§10、§11。
- **验收标准**：
  1. 新增纯函数 Rust 单测（在 Windows 上运行验证）：macOS LaunchAgent plist 生成与转义、`networksetup` 活跃网络服务与代理/绕过列表解析、WebDAV 5 端文件名正则（含 `macos`/`ios`）与跨端备份隔离。
  2. 静态审计确认 `src-tauri/src/` 中所有 `winreg::`、`windows::`、`windivert` 均被 `#[cfg(target_os = "windows")]` 严格门控，且 `#[cfg(target_os = "macos")]` 分支无明显类型/导入错误。
  3. 重新打包 `dist/`、`extension/dist/`、`extension/adgod-firefox.xpi`（校验 1.0.2）；运行 `$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1` 全绿；构建最新 `src-tauri/target/release/adgod.exe`（暂不打 NSIS）。
  4. 在 `docs/sync/reports/desktop.md` 顶部写入 `[T-20270101-03]` 回执并回报总控。
- **构建与版本要求**：版本统一升级至 **`1.0.2`**；更新 `dist/`、`extension/dist/`、`extension/adgod-firefox.xpi`、`src-tauri/icons/icon.icns` 与 `src-tauri/target/release/adgod.exe`。

## [T-20270101-01] 重新打包包含 WebDAV 双向智能同步的 Windows NSIS 安装包（`AdGod_1.0.1_x64-setup.exe`）
- **状态**：VERIFIED（2027-01-01 总控核验通过：`7,136,529 B`，SHA-256 `B5EB2713...`，版本冻结 `1.0.1`）
- **优先级**：P1
- **前置依赖**：`T-20261231-07`（已 `VERIFIED`）
- **目标与背景**：用户指示删除旧 GitHub Release `1.0.1` 并重发新版 `1.0.1`（包含三端最新 WebDAV 双向智能同步）。当前 `dist/` 与 `src-tauri/target/release/adgod.exe`（`28,119,040 B`）已包含 `[T-20261231-07]`，但 `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe` 仍是 `2026-12-31 21:03` 旧包，需立即重新执行 NSIS 打包以便发布最新安装包。
- **明确改动范围**（仅打包 `AdGod_1.0.1_x64-setup.exe` 并写 `docs/sync/reports/desktop.md` 顶部回执，不改任何业务源码、不改版本号、不改 `extension/`）：
  1. 确认 `dist/` 与 `src-tauri/target/release/adgod.exe` 为 `[T-20261231-07]` 最新产物且全部 manifest 版本为 `1.0.1`。
  2. 执行 `$env:CARGO_INCREMENTAL="0"; & "e:\WorkSpace\AdGod\node_modules\.bin\tauri.cmd" bundle --bundles nsis --features custom-protocol --no-sign` 重新生成 `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`。
  3. 计算并回报新安装包的准确路径、修改时间、字节大小与 SHA-256；在 `docs/sync/reports/desktop.md` 顶部写入 `[T-20270101-01]` 回执。
- **跨端契约对齐**：无契约变更。
- **验收标准**：NSIS 打包退出码 `0`，新安装包字节大小与 SHA-256 核验通过，版本冻结 `1.0.1`，宿主机代理 `127.0.0.1:7890` 与运行中的 `AppData\Local\AdGod\AdGod.exe` 不受干扰。
- **构建与版本要求**：仅重打 `AdGod_1.0.1_x64-setup.exe`；**严禁修改版本号**（保持 `1.0.1`）。

## [T-20261231-07] Desktop 端新增 WebDAV 双向智能同步（含墓碑合并、可选同步范围与自动防抖）
- **状态**：VERIFIED（2026-12-31 总控代码抽查与产物验收通过：56/56 Rust 单测、前端打包与 `adgod.exe` `28,119,040 B` 全绿，版本冻结 `1.0.1`）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §11，与 Android / Home 并行开发）
- **目标与背景**：在现有 §10 WebDAV 历史快照备份/恢复基础上，为 `AdGod` Windows 桌面端新增**双向智能同步**能力：与 Android / Home 共享同一 WebDAV 目录中的 `adgod-sync-state[.adgod.enc].json`，采用三方基线 + LWW-Element-Set 墓碑合并、按项可勾选同步范围、乐观并发（`ETag`/`If-Match` + `412` 重试）与后台自动周期 + 本地变更防抖同步，且与历史快照备份 100% 互不干扰。
- **明确改动范围**（仅限 `src/`、`src-tauri/` 与 `docs/sync/reports/desktop.md`；零新增外部 crate / npm 依赖）：
  1. **`src-tauri/src/config/models.rs`**：向后兼容扩展 `WebDavSettings`，新增 `WebDavSyncScope`（`subscriptions: true`, `user_rules: true`, `allowlist: true`, `dns_filters: true`, `dns_user_rules: true`, `dns_upstreams: false`, `stealth: true`）以及 `sync_enabled`, `sync_interval_minutes`（默认 `15`，范围 `5..=1440`）, `sync_device_id`, `sync_scope`, `last_sync_at`, `last_sync_status`, `last_sync_error`, `last_sync_revision`, `last_sync_etag`（全部 `#[serde(default)]` + `camelCase`）。严禁将 `sync_device_id` 或凭据写入任何导出备份。
  2. **`src-tauri/src/system/webdav.rs`（或拆分 `src-tauri/src/system/webdav_sync.rs`）**：
     - 实现 §11.2–§11.6 完整同步引擎：
       - 远程文件 `adgod-sync-state.json` / `adgod-sync-state.adgod.enc.json`（复用现有 §10.3 `ring` 加密信封与 `MKCOL`/代理/自签 TLS 逻辑），严格遵循加密探测与防分叉规则（远端加密但本地缺密返回 `ENCRYPTED_PASSWORD_REQUIRED:` 前缀，明文迁移加密成功后再删旧明文）。
       - 本地基线文件 `webdav_sync_baseline.json`（存放在应用私有数据目录，含 `remoteFingerprint` 切换检测）。
       - 三方基线 + LWW-Element-Set 确定性合并与 90 天墓碑 GC；严格执行**首次同步防复活规则**（`baseline == null && remote != null` 时对远端已有 key 与标量盖戳 `1970-01-01T00:00:01.000Z`）；未勾选分区原样透传远端；内置过滤条目受墓碑保护仅降级 `enabled = false` 不删除定义；`dnsUpstreams` 落地仅应用 `doh`/`dot`/`udp` 并在云端同步文档与基线中**原样保留 `doq`**；无差异跳过 `PUT`。
       - `ETag` / `If-Match` 乐观并发（`412` 自动重拉重并重试 1 次，`501` 降级无条件 `PUT` 一次）。
       - 严禁覆盖 `webdav` / `network` / `outbound_proxy` / `general.autostart` / `apps` / Root CA；拉取到变更时持久化设置并立即触发过滤与 DNS 引擎热重载。
  3. **`src-tauri/src/state.rs`、`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`**：
     - 共用 WebDAV 防重入锁（与自动备份互斥）；新增 Tauri 命令 `webdav_sync_now(encryption_password: Option<String>) -> Result<WebDavSyncResult, String>` 与 `webdav_reset_sync_baseline() -> Result<(), String>`；扩展 `update_webdav_settings`（规范化 `sync_interval_minutes` 与保留未修改的 `sync_device_id`/`last_sync_*`）。
     - 后台同步循环（周期 `sync_interval_minutes` + 本地受同步配置修改后 `10–15s` 防抖自动同步，错误退避 `5min` / 缺密退避 `15min`），并在远端拉取应用后发送 `"settings-updated"` 事件刷新前端。
  4. **前端 UI 与双语**（`src/types/ipc.ts`、`src/hooks/useAdGod.ts`、`src/components/WebDavBackupCard.tsx`、`src/pages/SettingsPage.tsx`、`src/App.tsx`、`src/i18n/{zh-CN,en-US}.ts`）：
     - 在设置页现有 WebDAV 卡片内新增清晰的 **WebDAV 双向云同步** 区块（与「历史快照备份」上下分明、主色 `#67B279`、深浅色、中英双语）：
       - 同步状态摘要（上次同步时间、状态徽章、云端修订号 `#N`、最近结果/错误）；
       - 「启用自动双向同步」开关、同步间隔（分钟 `5–1440`）输入；
       - 7 项「同步内容范围」复选开关（其中「DNS 上游服务器」默认关并附防回环提示文案）；
       - 「立即同步」主按钮（支持未保存草稿或自动先校验，遇远端加密缺密时弹原生 `<dialog>` 输入解密密码重试）与「重置本地同步基线」次要按钮（带二次确认）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4、§10 与 §11（含规范键、定宽 UTC 毫秒时间戳、防复活规则、加密信封与 `WebDavSyncResult` 字段）。
- **验收标准**：
  1. 新增覆盖 §11 的 Rust 单元测试：旧配置反序列化向后兼容、首次同步防复活（新设备默认项不复活远端墓碑，但保留新设备独有规则）、常规三方差分新增/修改/墓碑删除/重新加入、90 天墓碑 GC、未勾选分区原样透传、`doq` 上游在 Desktop 同步中不被抹除、内置过滤器墓碑保护、本地 mock WebDAV 全链路（明文/加密防分叉、无变化跳过 `PUT`、`ETag`/`If-Match` `412` 重试合并、本地隔离项不覆盖）。
  2. 前端打包（`esbuild.exe` + Python）成功产出 `dist/`。
  3. `$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1` 全绿；`cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1` 编出最新 `adgod.exe`。
  4. 在 `docs/sync/reports/desktop.md` 顶部写入 `[T-20261231-07]` 回执并回报总控。
- **构建与版本要求**：构建更新 `dist/` 与 `src-tauri/target/release/adgod.exe`（暂不重打 NSIS 安装包，不改动 `extension/`）；**严禁修改版本号**（冻结 `1.0.1`）。

## [T-20261231-06] 完善全仓 `.gitignore`，防止上传构建产物、缓存与敏感/临时文件
- **状态**：VERIFIED（2026-12-31 总控抽查验收通过）
- **优先级**：P1
- **前置依赖**：无
- **目标与背景**：当前仓库根 `.gitignore` 仅有极少条目（5 行），已覆盖不了 Windows Tauri/Rust + React/Node + 浏览器扩展 + Android Gradle/Kotlin + Home Rust/Docker/OpenWrt 四端产物、JVM 崩溃日志（如 `replay_pid*.log` / `hs_err_pid*.log`）、APK/EXE/NSIS 安装包、本地证书/备份文件与 IDE 临时文件。需全面梳理仓库现状，撰写一份结构清晰、分组注释完整的全仓 `.gitignore`。
- **明确改动范围**（仅修改仓库根 `.gitignore` 与 `docs/sync/reports/desktop.md`；**严禁**执行 `git rm` / `git reset` / `git checkout` / `git clean` 或删除磁盘上的构建产物与源码）：
  1. 先只读检查现有 `.gitignore`、`git status -uall --short` 与各子目录（根目录、`src/`、`src-tauri/`、`extension/`、`android/`、`home/`、`docs/`），识别所有实际存在的无用/临时/构建/敏感文件。
  2. 编写分组清晰的仓库根 `.gitignore`，完整覆盖：
     - **操作系统与编辑器 / IDE**：`.DS_Store`、`Thumbs.db`、`desktop.ini`、`.idea/`、`*.iml`、`.vscode/`（视现有追踪情况谨慎处理）、`*.swp`、`*~`、`.vs/` 等；
     - **Node / 前端 / 扩展产物**：`node_modules/`、`dist/`、`.vite/`、`*.tsbuildinfo`、`npm-debug.log*`、`extension/dist/`、`extension/dist-firefox/`、`extension/*.xpi`、`extension/*.zip` 等；
     - **Rust / Tauri / Home 构建产物与运行态数据**：`target/`、`src-tauri/target/`、`home/target/`、`**/*.rs.bk`、`*.pdb`、`*.msi`、`*.exe`（注意别误伤必须保留的工具或追踪文件）、`home/data/`、`home/web/dist/`（核查 `home/web/dist/` 是否被 `include_dir!` 或源码依赖，若构建需要可留给构建脚本生成或核对追踪状态！）、`*.db`、`*.db-wal`、`*.db-shm`、`*.sqlite*`；
     - **Android / Gradle / JDK / JVM 崩溃转储**：`android/.gradle/`、`android/build/`、`android/*/build/`、`android/local.properties`、`android/.cxx/`、`android/captures/`、`*.apk`、`*.aab`、`*.ap_`、`*.dex`、`*.jks`、`*.keystore`、`hs_err_pid*.log`、`replay_pid*.log`、`*.hprof`；
     - **Python / 临时文件 / 凭据与导出配置**：`__pycache__/`、`*.py[cod]`、`*.tmp`、`*.bak`、`*.log`、`.env`、`.env.*.local`、`*.key`、`*.pem`、`*.crt`、`*.p12`、`*.pfx`、`*.adgod.json`、`*.adgod.enc.json`、`*.adgod-home.json`、`adgod-config*.json`、`AdGod-RootCA-Magisk.zip`；
  3. **严防误伤关键源码与资产**：
     - 确认以下目录/文件**绝对不被忽略**：`src/`、`src-tauri/src/`、`src-tauri/assets/`、`src-tauri/icons/`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/tauri.conf.json`、`extension/src/`、`extension/assets/`、`extension/manifest*.json`、`android/*/src/`、`android/gradle/`（含 `gradle-wrapper.properties` / `libs.versions.toml` / `gradle-wrapper.jar` 如需保留）、`android/gradle.properties`、`home/src/`、`home/Cargo.toml`、`home/Cargo.lock`、`home/web/src/`、`home/docker/`、`home/openwrt/`、`docs/sync/`、`AGENTS.md`、`README.md`、`package.json`、`package-lock.json`。
     - 检查 `home/src/web/mod.rs` 对 `home/web/dist/` 的嵌入方式（如 `include_bytes!` 在干净 clone 时是否依赖 `home/web/dist/` 或构建前需运行 `build.py`），在报告中明确注明。
     - 检查 `git ls-files` 中**已被早期 commit 追踪但命中新 `.gitignore` 的历史产物**（例如 `extension/dist-firefox/`、`extension/adgod-firefox.xpi` 等），**不要擅自执行 `git rm --cached`**，而是在回执中列出清单及清理建议供用户决定。
- **验收标准**：
  1. 用 `git status --short` 与 `git check-ignore -v` 核验所有无用构建/日志/APK/EXE/临时文件已被准确忽略，且所有源码、配置、资产、文档均未被误忽略。
  2. 版本号冻结 `1.0.1` 未改；宿主机系统代理未改；未执行任何破坏性 git 命令。
  3. 在 `docs/sync/reports/desktop.md` 顶部按 `[T-20261231-06]` 写入回执（含新 `.gitignore` 覆盖分类、核验结果、以及历史已追踪产物清单）并向总控回报。

## [T-20261231-03] 重新打包 Windows 桌面端 NSIS 安装包（AdGod_1.0.1_x64-setup.exe）
- **状态**：VERIFIED（2026-12-31 总控验收通过）
- **优先级**：P1
- **前置依赖**：依赖 `[T-20261231-02]` 与 `[T-20261227-05]`（均已 `VERIFIED`）
- **目标与背景**：将最新验收的桌面端代码（含 `AdGod Home` 一键导入、WebDAV 云端加密备份与恢复、以及引导完成白屏/开机自启整屏白屏修复）重新打包生成 Windows NSIS 安装包 `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`（并核查扩展打包产物是否需同步保持一致，如有过期可一并重编验证）。
- **明确改动范围**（仅限 `src/`、`src-tauri/`、`extension/` 与 `docs/sync/reports/desktop.md`）：
  1. 确认 `dist/` 为最新构建（基于 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python）。
  2. 使用 Tauri CLI / Cargo Release 构建生成最新 `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`（注意避开 `node.exe`/`npm.cmd` 权限限制，采用宿主机可用的 `cargo tauri build --bundles nsis` 或项目既有打包链路；设置 `$env:CARGO_INCREMENTAL="0"` 与 `-j 1`）。
  3. 严禁触碰宿主机正在运行的用户安装实例（如 `AppData\Local\AdGod\AdGod.exe`），严禁修改 Windows 系统代理（`127.0.0.1:7890`），严禁修改版本号（保持 `1.0.1`），严禁触碰 `e:\WorkSpace\RustGuard`。
- **验收标准**：
  1. 成功产出最新时间戳的 `e:\WorkSpace\AdGod\src-tauri\target\release\bundle\nsis\AdGod_1.0.1_x64-setup.exe`，记录完整路径、字节大小与 SHA-256。
  2. 核验版本号冻结 `1.0.1` 及宿主机系统代理未改动。
  3. 在 `docs/sync/reports/desktop.md` 顶部按 `[T-20261231-03]` 写入回执并向总控回报。
- **构建与版本要求**：产出 `AdGod_1.0.1_x64-setup.exe`；**严禁修改版本号**（保持 `1.0.1`）。

## [T-20261231-02] 修复 Windows 桌面端引导完成白屏与开机自启整屏白屏（GitHub Issue）
- **状态**：VERIFIED（2026-12-31 总控验收通过）
- **优先级**：P0
- **前置依赖**：无（需同时检查并收尾工作区内此前因 429 中断的 `[T-20261227-05]` WebDAV 改动，确保全工程无残留半成品且测试与构建全绿）
- **用户反馈原文（GitHub Issue，VwEI）**：
  1. **「安装启动后，完成引导会白屏，点左上角放回（返回）可显示本该显示的界面」**
  2. **「自启启动后整个白屏，需要重启程序」**
- **排查与修复要求**（仅限 `src/`、`src-tauri/`、`docs/sync/reports/desktop.md`；严禁修改宿主机系统代理 `127.0.0.1:7890` 与版本号 `1.0.1`）：
  1. **根治问题 1（安装首次启动 → 完成引导后白屏，点左上角返回才显示主界面）**：
     - 逐行审计首次安装与 5 步引导全流程（`src/App.tsx`、`src/pages/Onboarding*`、`src/hooks/useAdGod.ts`、`src/components/Sidebar.tsx`、`src/components/TitleBar*`、`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`、`src-tauri/tauri.conf.json`）。
     - 重点定位：完成引导时 `onboardingCompleted` 切换、`activePage` 状态、React 渲染异常/白屏、`window.history` / 表单默认提交 / 链接跳转导致 WebView2 离开主文档（解释为何“点左上角返回”能回到正常界面！）、`finish_onboarding` 与 `snapshot` 刷新竞态、以及缺少 React `ErrorBoundary` 兜底等全部可能根因。
     - 修复后必须确保：完成引导（含最后一步点击完成、跳过引导、以及安装证书/选模式后完成）**100% 立即稳定进入主页**，不会发生 WebView2 意外导航或空视图白屏，同时增加全局 React `ErrorBoundary` 与禁用意外导航保护。
  2. **根治问题 2（开机自启启动后整个白屏，需要重启程序）**：
     - 逐行审计自启注册、计划任务参数、隐藏/托盘启动、WebView2 初始化与恢复显示全流程（`src-tauri/src/system/autostart.rs` / 计划任务脚本、`src-tauri/src/lib.rs`、`src-tauri/src/tray*`、`src-tauri/tauri.conf.json`、`index.html`、`src/main.tsx`、`src/hooks/useAdGod.ts`）。
     - 重点排查并根治 Windows 11 Tauri v2 + WebView2 开机自启白屏的常见真凶：
       - **Task Scheduler / 管理员提权自启工作目录与 WebView2 `UserDataFolder` 隔离/锁冲突**：检查计划任务启动参数（工作目录、会话时机、`--autostart` / `--minimized`），确保 WebView2 使用稳定可写的专属数据目录，不因管理员/普通权限切换或早期登录态失败而挂死白屏。
       - **隐藏/最小化托盘自启时 WebView2 合成器/渲染器挂起或首次初始化失败**：在 `--autostart` / `--minimized` 场景下，验证是否应延迟创建主窗口（或在前台显式 `show_main_window` 时做前端就绪心跳 `frontend_ready` 检测：若窗口显示后短时间内前端未完成挂载/首帧渲染，自动重载或重建主 WebView 窗口！），同时处理 Windows 刚登录时 DWM/WebView2 延迟就绪问题。
       - **自启拉起本地代理（`127.0.0.1:<port>`）或 WinDivert 与 WebView2 加载 `http://tauri.localhost` 竞态**：确保 WebView2 加载本地资源绝不经过外部/自身代理死锁（`tauri.localhost`、`localhost`、`127.0.0.1` 绕过代理），且前端启动期 IPC `get_dashboard_snapshot` 带重试与降级界面，绝不在异常时停留在纯白空页。
       - **视觉与容错兜底**：`index.html` 初始背景适配深/浅色防纯白闪烁；提供自启/托盘唤醒时的强制重绘与健康检查。
  3. **同步收尾 `[T-20261227-05]` WebDAV 备份工作区改动**：
     - 检查此前在 `src/`、`src-tauri/` 写了一半的 WebDAV 备份代码，补齐剩余接入与测试（`Cargo.toml` / `useAdGod.ts` / `SettingsPage.tsx` / `webdav.rs` 单测），保证工作区 100% 干净完整通过全部测试与打包（严禁留半成品导致编译失败）。
- **跨端契约对齐**：遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§2、§4、§10；品牌名严格 `AdGod`，版本号冻结 `1.0.1`。
- **验收标准**：
  1. 在回执中明确写出**问题 1 与问题 2 各自定位到的确切根因**（精确到文件与行号）及对应修复方案。
  2. 补齐 Rust 单元测试（覆盖自启参数/WebView 就绪或窗口恢复逻辑、以及 `[T-20261227-05]` WebDAV 全链路测试）。
  3. `$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1` 全部通过（0 failed）。
  4. 复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python 重新构建 `dist/`（验证零报错），并执行 `$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1` 生成最新 `src-tauri/target/release/adgod.exe`（0 错误）。
  5. 在 `docs/sync/reports/desktop.md` 顶部按 `[T-20261231-02]` 写入完整回执（如同步完成 `[T-20261227-05]` 也一并明确汇报 `[T-20261227-05]` 状态与测试明细），并直接向总控回报摘要。
- **构建与版本要求**：构建更新 `dist/` 与 `src-tauri/target/release/adgod.exe`；**严禁修改版本号**（保持 `1.0.1`）；严禁修改 Windows 系统代理。

## [T-20261227-05] 桌面端新增 WebDAV 云端备份与恢复
- **状态**：VERIFIED（2026-12-31 总控验收通过，随 T-20261231-02 一并收尾验证）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §10，与 Android / Home 并行开发）
- **目标与背景**：为 `AdGod` Windows 桌面端增加完整的 WebDAV 云端备份与恢复能力，支持与 `AdGod for Android` / `AdGod Home` 共享 Schema v1 备份目录、可选端到端 `PBKDF2-HMAC-SHA256 + AES-256-GCM` 加密信封、自动定时备份、同端保留策略清理与局域网自签 TLS 证书。
- **明确改动范围**（仅限 `src/`、`src-tauri/`；不改动 `extension/`）：
  1. **`src-tauri/Cargo.toml`**：直接声明锁文件已缓存的 `ring = "0.17"`（不拉新外部 crate）。
  2. **`src-tauri/src/config/models.rs`**：向后兼容新增 `WebDavSettings`（字段对齐 `PROTOCOL.md` §10.1），挂载于 `AppSettings.webdav`（`#[serde(default)]`）。
  3. **新建 `src-tauri/src/system/webdav.rs`**（在 `system/mod.rs` 导出）：
     - 实现 WebDAV HTTP 客户端：`PROPFIND`（Depth 1）、递归 `MKCOL`、`PUT`、`GET`、`DELETE`、Basic Auth、局域网/回环 `no_proxy()`、公网走 `active_internal_proxy_url`（可回退直连）、按需 `allowInsecureTls`。
     - 命名空间无关的多前缀 XML 解析器，严格解码并校验纯文件名（防 `/`、`\`、`..` 穿越）。
     - 基于 `ring` 实现 `PBKDF2-HMAC-SHA256`（16B salt、`200000` 迭代）+ `AES-256-GCM`（12B nonce、AAD `"adgod-backup-v1"`、密文+16B tag 标准 Base64）加密/解密信封。
     - 严格对齐 §10.2 文件命名与保留清理（仅删旧 `desktop` 备份，不误删 `android`/`home`）；确保备份载荷不含 `webdav` 凭据，恢复时严格保留本端 `webdav` / 代理 / WinDivert / 网络 / Root CA 设置（同端与跨端均复用并按需扩展 `home_import::apply_portable_config_v1`）。
  4. **`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`、`src-tauri/src/state.rs`**：
     - 注册 6 个 Tauri 命令：`update_webdav_settings`、`test_webdav_connection`、`webdav_backup_now`、`webdav_list_backups`、`webdav_restore_backup`、`webdav_delete_backup`（`state.rs` 增加 `webdav_backing_up: Arc<AtomicBool>` 防重入）。
     - 在 `lib.rs` 后台周期任务增加 WebDAV 自动定时备份检查。
  5. **前端 UI**（`src/types/ipc.ts`、`src/hooks/useAdGod.ts`、`src/pages/SettingsPage.tsx`、新建 `src/components/WebDavBackupCard.tsx`、`src/i18n/{zh-CN,en-US}.ts`）：
     - 在设置页新增 **WebDAV 云端备份与恢复** 卡片（严格品牌名 `AdGod`、主色 `#67B279`、中英双语、深浅色）：服务器 URL、账号、密码遮罩、远程目录、允许自签 TLS、可选加密密码、自动定时备份开关+间隔小时+保留份数、上次备份状态与错误展示。
     - 操作按钮：保存配置、测试连接、立即备份、刷新云端列表；云端备份列表显示来源端徽章、加密徽章、文件大小、更新时间；恢复与删除必须弹出原生 `<dialog>` 二次确认弹窗，恢复加密备份且本地无加密密码时弹出密码输入框。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4 与 §10（含 §10.3 位级互通加密信封与 §10.1 凭据隔离红线）。
- **验收标准**：
  1. 新增 Rust 单测与本地回环 mock WebDAV HTTP 集成测试：覆盖 `PROPFIND` 多命名空间 XML、递归 `MKCOL`、`PUT`/`GET`/`DELETE`、保留策略仅清 `desktop`、AES-256-GCM 往返/错密码/篡改拒绝、文件名穿越拒绝、恢复不覆盖 `webdav` 凭据与网络设置。
  2. `$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1` 全部通过（0 failed）。
  3. 复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python 重新构建 `dist/`，并执行 `$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1` 生成最新 `adgod.exe`（0 错误）。
  4. 在 `docs/sync/reports/desktop.md` 顶部按 `[T-20261227-05]` 写入回执，并直接向总控主对话回报摘要。
- **构建与版本要求**：构建 `dist/` 与 `src-tauri/target/release/adgod.exe`（暂不重打 NSIS 安装包）；**严禁修改版本号**（保持 `1.0.1`）。

## [T-20261227-02] 桌面端适配 adgod://home 深度链接与一键导入 AdGod Home
- **状态**：VERIFIED（2026-12-27 总控抽查验收通过）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §6.1 / §6.3，与 Home / Android 并行开发）
- **目标与背景**：配合 `AdGod Home` 新增的「一键导入到 AdGod Desktop」功能，使 Windows 桌面端支持点击 `adgod://home?...` 链接直接唤起（冷启动与单实例热唤起）、粘贴导入链接或选择 `.adgod-home.json` 离线文件，并在可视化确认弹窗中一键应用局域网 DNS 配置与可选同步 Home 过滤规则（Schema v1）。
- **明确改动范围**（仅限 `src/`、`src-tauri/`，无需改动 `extension/`）：
  1. **Windows 协议注册**（新建 `src-tauri/src/system/win_protocol.rs`，并在 `system/mod.rs` 导出、`lib.rs` 启动时自动调用）：在当前用户注册表 `HKCU\Software\Classes\adgod` 注册 `URL Protocol` 与 `shell\open\command = "\"<current_exe>\" \"%1\""`（无需管理员权限，严禁触碰系统代理注册表与 `e:\WorkSpace\RustGuard`）。
  2. **导入解析与 Schema v1 同步**（新建 `src-tauri/src/dns/home_import.rs`，并在 `dns/mod.rs` 导出）：
     - 实现 `parse_home_import_payload(raw: &str)`，严格按 `PROTOCOL.md` §6.3 同时解析 `adgod://home?...` URI 与 `.adgod-home.json`（`"type": "adgod-home-connect"`），校验协议白名单（拒绝 `javascript:` / `file:` 等、校验 `v <= 1` 与 `cid` 字符集），并实现 Desktop 协议回退辅助（`doq` 自动降级为可用的 `doh -> dot -> udp` 并返回回退原因标记）。
     - 实现 DoH 端点拼接逻辑（当 `cid` 非空且 `doh` 以 `/dns-query` 结尾时自动拼接 `/<urlEncode(cid)>`，不重复拼接）。
     - 实现 `fetch_home_portable_config_v1`（局域网直连 `no_proxy()` + 可选 `Bearer Token` + 可选 `allow_insecure_tls` 调用 `GET <apiUrl>/api/v1/config/export`）及 `export_portable_config_v1` / `apply_portable_config_v1`（对齐 `PROTOCOL.md` §4，支持合并 DNS 过滤器、DNS 用户规则、非元素隐藏用户规则与白名单）。
  3. **单实例深链转发与桌面桥**（`src-tauri/src/lib.rs`、`src-tauri/src/bridge.rs`、`src-tauri/src/state.rs`）：
     - `AppState` 增加 `pending_home_import: Arc<Mutex<Option<String>>>`。
     - `lib.rs` 启动最早阶段检查 `std::env::args()` 中的 `adgod://...` 参数或 `.adgod-home.json` 路径：若检测到已运行实例监听本机 `bridge_port`（从配置文件读取或默认 `18081`），发送 `POST http://127.0.0.1:<port>/api/v1/import-link`（携带 `X-AdGod-Client: adgod-cli:1.0.1`，无 `Origin`），成功则直接退出新进程；否则存入 `pending_home_import` 正常启动。
     - `bridge.rs` 允许 `adgod-cli:` 前缀的 `X-AdGod-Client` **仅在 `Origin` 头缺失时** 访问 `POST /api/v1/import-link`（任何携带 `Origin` 的浏览器网页或扩展均返回 `403 Forbidden`）；收到有效 payload 后校验解析、写入 `pending_home_import`、调用 `show_main_window` 置前窗口并广播 Tauri 事件 `"adgod-home-import"`。
  4. **Tauri 命令与前端适配**（`src-tauri/src/commands.rs`、`src/types/ipc.ts`、`src/hooks/useAdGod.ts`、`src/App.tsx`、新建 `src/components/HomeImportDialog.tsx`、`src/pages/DnsProtectionPage.tsx`、`src/pages/SettingsPage.tsx`、`src/i18n/{zh-CN,en-US}.ts`）：
     - 新增命令 `get_pending_home_import`、`clear_pending_home_import`、`parse_home_import_payload`、`apply_home_import_profile`、`export_portable_config_v1`、`import_portable_config_v1`。
     - 全局挂载 `HomeImportDialog.tsx`：监听 `"adgod-home-import"` 与启动期 pending payload，**严禁静默生效**；展示服务端名称、API 地址、协议切换按钮（`DoH` / `DoT` / `UDP`，若原链接请求 `DoQ` 显示已自动降级提示）、最终 DNS 端点预览、可编辑 ClientID、Token 脱敏状态、自签 TLS 提示标签、「先探测连通性」按钮、可选勾选「同时同步 Home 过滤规则（Schema v1）」及「确认一键导入并启用」按钮（保存/更新 `id = "adgod-home-lan"` 预设、选中并开启 `dns.enabled = true`）。
     - 在 `DnsProtectionPage.tsx` 增加「粘贴导入链接 / 导入配置文件」入口（支持粘贴 `adgod://home?...` 或选择 `.adgod-home.json`）；在 `SettingsPage.tsx` 补齐「导出 / 导入跨端配置（Schema v1 JSON）」按钮（选 `.adgod-home.json` 时自动跳转 Home 确认导入弹窗）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4、§6.1、§6.2、§6.3（含确认弹窗与桌面桥 Origin 安全隔离红线）。
- **验收标准**：
  1. 新增 Rust 单元测试覆盖：`adgod://home?...` 完整/精简/异常参数解析、`.adgod-home.json` 解析、`doq` 回退降级、非法协议拒绝、DoH `clientId` 防重复拼接、Schema v1 往返与合并、`bridge.rs` `/api/v1/import-link` 拒绝带 `Origin` 请求而接受本机 `adgod-cli:` 请求。
  2. `cargo test --manifest-path src-tauri/Cargo.toml --lib --release` 全部通过（0 failed）。
  3. 使用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python（或可用打包方式）更新 `dist/`，并执行 `cargo build --manifest-path src-tauri/Cargo.toml --release` 生成最新 `adgod.exe`（0 错误）。
  4. 在回执 `docs/sync/reports/desktop.md`（若尚未创建请本次自建）顶部按 `[T-20261227-02]` 汇报改动清单、单测结果与产物大小。
- **构建与版本要求**：构建 `dist/` 与 `src-tauri/target/release/adgod.exe`（本次暂不重打 NSIS 安装包）；**严禁修改版本号**（保持 `1.0.1`）。
