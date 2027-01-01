# AdGod Desktop & Extension 回执报告（Reports — Desktop）

> **独占写入方**：Desktop & Extension（`src/`、`src-tauri/`、`extension/`、`package.json`、`README.md`）
> **派单来源**：总控主对话 → `docs/sync/tasks/desktop.md`
> **回执规则**：每次完成任务后在本文件**顶部**按 `Task ID` 插入最新回执。

---

## [T-20270101-03] 升级 Desktop & 扩展至 `1.0.2`，原生扩展 `AdGod for macOS`（Tauri v2）支持并对齐五端 WebDAV 契约

- **状态**：`DONE`
- **版本**：`1.0.2`（按用户指令升级；全端 5 处清单及扩展打包产物均已校验对齐 `1.0.2`；零新增外部 crate / npm 依赖）

### 改动文件清单
- **版本与 Bundle 配置**：
  - `package.json`（`1.0.1` → `1.0.2`）
  - `src-tauri/Cargo.toml`（`version = "1.0.2"`；`tauri` 增加 `"macos-private-api"` 以匹配 `tauri.conf.json` 的 `macOSPrivateApi: true`，零新增 crate）
  - `src-tauri/tauri.conf.json`（`1.0.2`、`app.macOSPrivateApi: true`、`bundle.icon` 追加 `"icons/icon.icns"`、新增 `bundle.macOS`：`minimumSystemVersion: "12.0"`、`frameworks: []`、`signingIdentity: null`）
  - `src-tauri/Info.plist`（新建：注册 `CFBundleURLTypes` `adgod` URL Scheme、`NSHighResolutionCapable`、`LSMinimumSystemVersion: 12.0`）
  - `src-tauri/icons/icon.icns`（新建：基于 `icon.png` 及现有尺寸 PNG 由 Pillow 生成，含 `icp4`/`icp5`/`icp6`/`ic07`/`ic08`/`ic09`/`ic10`/`ic11`/`ic12`/`ic13`/`ic14` 共 11 个标准 PNG chunk 并通过回环解析校验）
  - `extension/manifest.json`、`extension/manifest.firefox.json`（`1.0.1` → `1.0.2`），同步刷新 `extension/dist/manifest.json`、`extension/dist-firefox/manifest.json` 并重打 `extension/adgod-firefox.xpi`
  - `README.md`（新增 `v1.0.2` 全平台支持矩阵：Windows / macOS / Chrome-Edge-Firefox 扩展 / Android / iOS / Home）
- **五端 WebDAV 兼容（对齐 `PROTOCOL.md` §10 & §11）**：
  - `src-tauri/src/system/webdav.rs`：`BACKUP_SOURCE_APP` 按编译目标区分（macOS 为 `"macos"`、其他为 `"desktop"`）；`BACKUP_FILE_RE` 扩展为 `^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$`；新增五端正则解析、`PROPFIND` 与跨端保留策略隔离单测
  - `src-tauri/src/dns/home_import.rs`：`export_portable_config_v1` 改用 `BACKUP_SOURCE_APP`；`apply_desktop_extension_v1` 同时接受 `"desktop"` 与 `"macos"` 来源（仍忽略 `android`/`ios`/`home` 扩展节）
- **macOS 原生系统模块与静态门控（零破坏 Windows 路径）**：
  - `src-tauri/src/system/win_proxy.rs`：新增纯函数 `parse_networksetup_services`、`parse_networksetup_proxy_endpoint`/`output`、`parse_networksetup_bypass_output`、`merge_macos_bypass_domains`、`is_macos_endpoint_pointing_to`；`#[cfg(target_os = "macos")] mod mac_imp` 通过 `/usr/sbin/networksetup` 实现活跃服务枚举、HTTP/HTTPS 代理快照与启停、绕过域合并（含 `localhost`/`*.localhost`/`tauri.localhost`/`127.0.0.1`/`::1`/`10.0.0.0/8`/`172.16.0.0/12`/`192.168.0.0/16`/`*.local`）、`proxy_backup_macos.json` 异常恢复与上游代理防冲突探测；将 Windows 专有常量/辅助函数门控于 `#[cfg(any(target_os = "windows", test))]`
  - `src-tauri/src/system/win_autostart.rs`：新增纯函数 `build_launch_agent_plist`（XML 严格转义、`--minimized`、`RunAtLoad: true`、`KeepAlive: false`）；`#[cfg(target_os = "macos")] mod mac_imp` 读写 `~/Library/LaunchAgents/com.adgod.app.plist`
  - `src-tauri/src/system/win_cert.rs`：新增纯函数 `shell_single_quote`、`escape_applescript_string`、`build_macos_cert_install_script`、`build_macos_cert_uninstall_script`；`#[cfg(target_os = "macos")] mod mac_imp` 使用临时 `.cer` + `/usr/bin/security verify-cert` 与 `/usr/bin/osascript` 提权执行 `security add-trusted-cert` / `remove-trusted-cert`（`Drop` 自动清理临时文件）；macOS 下 Firefox 企业根策略保持安全 no-op
  - `src-tauri/src/system/win_dns.rs`：新增纯函数 `parse_networksetup_dns_servers`；`#[cfg(target_os = "macos")] mod mac_imp` 使用 `extern "C" { fn geteuid() -> u32; }` 判断提权状态，通过 `/usr/sbin/networksetup -setdnsservers` 设置 `127.0.0.1` / `Empty` 并调用 `/usr/bin/dscacheutil -flushcache`
  - `src-tauri/src/system/win_window.rs`：`#[cfg(target_os = "macos")]` 调用 `window_vibrancy::apply_vibrancy(window, NSVisualEffectMaterial::HudWindow, None, Some(12.0))` 与 `clear_vibrancy`
  - `src-tauri/src/lib.rs`：`app.run` 新增 `#[cfg(target_os = "macos")] RunEvent::Opened { urls }`（处理 `adgod://` 与 `.adgod-home.json` `file://` 深链，写入 `pending_home_import`、唤起主窗口并广播 `"adgod-home-import"`）与 `RunEvent::Reopen`（点击 Dock 恢复窗口）
  - `src-tauri/src/commands.rs`：`DashboardSnapshot` 新增 `platform: String`（`"macos"` / `"windows"` / 其他 OS）；`open_local_path` 支持 macOS `/usr/bin/open`（`select_file` 使用 `-R`）；`download_windivert_driver` 与 `CaptureMode::WinDivert` 在非 Windows 目标显式返回不支持提示；门控 Windows 专用 WinDivert 导入
  - `src-tauri/src/proxy/windivert.rs`：`c_char`/`c_void`/`CString` 导入门控至 `#[cfg(target_os = "windows")]`
- **前端平台感知与五端徽章**：
  - `src/types/ipc.ts`：`DashboardSnapshot.platform`；`WebDavBackupEntry.sourceApp` 联合类型扩展 `"macos"` 与 `"ios"`
  - `src/components/WebDavBackupCard.tsx`、`src/i18n/{zh-CN,en-US}.ts`：新增 `macos`（`AdGod for macOS`）与 `ios`（`AdGod for iOS`）徽章与双语词条；恢复弹窗将 `"macos"` 与 `"desktop"` 视为同系桌面扩展配置
  - `src/pages/SettingsPage.tsx`、`src/components/OnboardingWizard.tsx`、`src/pages/HomePage.tsx`：按 `isMac = snapshot.platform === "macos"` 在 macOS 隐藏 Windows 专属 WinDivert 卡片/向导项/状态提示及 Firefox Windows 注册表策略开关，自启/根证书/系统代理文案适配 macOS（`LaunchAgent` / `System Keychain` / `networksetup`）

### 静态审计与编译校验
- 全仓扫描 `src-tauri/src/**/*.rs` 确认 `windows::`、`winreg::`、`std::os::windows`、`CREATE_NO_WINDOW`、`explorer.exe`、`powershell` 均严格位于 `#[cfg(target_os = "windows")]` 门控内。
- 核对 macOS 专属 API 签名：`tauri 2.13.1` `RunEvent::Opened { urls }` / `RunEvent::Reopen { .. }`、`window-vibrancy 0.8.1` `apply_vibrancy` / `clear_vibrancy`。
- 提前静态修复 macOS `rustc` 类型推断隐患：`win_dns.rs` 与 `win_cert.rs` 中 `Command::args([...])` 混用 `&'static str` 与 `&String` 改为显式 `.as_str()`。
- **Rust 单元测试**（`$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1`）：**`63 passed; 0 failed; 1 ignored`**（`0.68s`，含 7 项新增测试：`five_platform_backup_regex_and_cross_end_retention_isolation`、`builds_valid_escaped_macos_launch_agent_plist`、`builds_safe_macos_keychain_applescript_commands`、`parses_networksetup_dns_servers_output`、`parses_networksetup_services_and_skips_disabled`、`parses_networksetup_proxy_and_bypass_outputs`、`win_override_and_normalize_helpers_still_work`；仅保留原有 12 条 `rustls` deprecation 警告，零新增警告）。
- **前端与扩展打包**：`esbuild.exe` + Python 构建 `dist/`（退出码 `0`，`1072ms`）；`pack_xpi.py` 重打 `adgod-firefox.xpi`（33 文件）；校验 5 处清单及 `extension/dist`、`extension/dist-firefox`、`.xpi` 内 `manifest.json` 均为 **`1.0.2`**。
- **Release 构建**（`$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1`）：退出码 `0`（仅原有 5 条 `rustls` deprecation 警告；首次构建遇已知 `rustc 1.100.0` `0xc0000005` 瞬态崩溃，重试一次即通过；按任务要求暂未重打 NSIS 安装包）。

### 产物路径与字节大小
| 产物 | 路径 | 字节大小 | 修改时间 |
| :--- | :--- | ---: | :--- |
| Windows 主程序 | `E:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe` | `28,050,432 B` | `2027-01-01 15:19:26` |
| macOS 应用图标 | `E:\WorkSpace\AdGod\src-tauri\icons\icon.icns` | `262,555 B` | `2027-01-01 14:48:17` |
| macOS Info.plist | `E:\WorkSpace\AdGod\src-tauri\Info.plist` | `599 B` | `2027-01-01 14:48:07` |
| Firefox 扩展包 | `E:\WorkSpace\AdGod\extension\adgod-firefox.xpi` | `141,694 B` | `2027-01-01 14:48:18` |
| 前端 HTML | `E:\WorkSpace\AdGod\dist\index.html` | `2,513 B` | `2027-01-01 14:50:17` |
| 前端 JS | `E:\WorkSpace\AdGod\dist\assets\index.js` | `531,661 B` | `2027-01-01 14:50:17` |
| 前端 CSS | `E:\WorkSpace\AdGod\dist\assets\index.css` | `30,252 B` | `2027-01-01 14:50:17` |

### 红线核验
- 宿主机 Windows 系统代理未改：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
- `e:\WorkSpace\RustGuard` 保持空目录（`0` items）
- 用户正在运行的 `C:\Users\VOS-User\AppData\Local\AdGod\adgod.exe`（PID `12908`）未触碰
- 未执行任何 `git checkout` / `git reset` / `git clean` / `git rm`

### 跨端问题与后续建议
- macOS 分支代码在 Windows 上已完成全量静态审查与纯函数单测，建议推送后由 GitHub Actions `macos-latest` 云端实机验证 `.app` / `.dmg` 构建与首次运行体验。
- 如后续需要在 macOS 下支持针对浏览器的 HTTPS 解密（非 Windows 下 `process_lookup` 暂返回 `"Unknown App"`），可在独立任务中补充基于 `libproc`/`lsof` 的进程识别与 macOS 浏览器名称匹配。
- **补充**：`src-tauri/src/system/webdav_sync.rs` 已复用 `BACKUP_SOURCE_APP`，无需额外改动即可在 macOS 上以 `"macos"` 标识参与五端同步。

---

## [T-20270101-01] 重新打包包含 WebDAV 双向智能同步的 Windows NSIS 安装包（`AdGod_1.0.1_x64-setup.exe`）

- **状态**：`DONE`
- **版本**：`1.0.1`（全端冻结，未修改任何版本号）
- **包含变更**：`[T-20261231-07]`（WebDAV 双向智能同步）、`[T-20261231-02]`（引导完成与开机自启白屏修复）、`[T-20261227-05]`（WebDAV 历史快照备份与恢复）、`[T-20261227-02]`（`adgod://home` 深度链接与一键导入 AdGod Home）

### 改动文件清单
- 仅更新安装包产物与本回执（无任何业务源码或 `extension/` 变更）：
  - `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`
  - `src-tauri/target/release/adgod.exe`（由 Tauri bundler 原地写入 `nsis` bundle 类型标记，字节大小不变）
  - `docs/sync/reports/desktop.md`

### 构建与校验摘要
- **前置产物核验**：
  - `dist/`：`2027-01-01 00:04:40`（`index.html` `2,513 B`、`assets/index.js` `530,480 B`、`assets/index.css` `30,252 B`）
  - `src-tauri/target/release/adgod.exe`：`28,119,040 B`（`[T-20261231-07]` 最新编译产物）
- **打包命令**：
  - `$env:CARGO_INCREMENTAL="0"; & "e:\WorkSpace\AdGod\node_modules\.bin\tauri.cmd" bundle --bundles nsis --features custom-protocol --no-sign`（退出码 `0`，耗时 `32s`）
- **新安装包信息**：
  - **路径**：`E:\WorkSpace\AdGod\src-tauri\target\release\bundle\nsis\AdGod_1.0.1_x64-setup.exe`
  - **字节大小**：`7,136,529 B`（`6.81 MiB`，上一版 `2026-12-31 21:03:53` 为 `6,960,848 B`）
  - **修改时间**：`2027-01-01 09:54:46`
  - **SHA-256**：`B5EB271351DEE6EEBF289B9EC1C9DD640C0EB95FC21446375350D6F008BD0BBF`
- **随包主程序信息**：
  - `E:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe`：`28,119,040 B`（`2027-01-01 09:54:46`）
- **红线核验**：
  - 版本冻结：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 均为 `1.0.1`
  - 宿主机系统代理未改：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）
  - 用户运行实例未触碰：`C:\Users\VOS-User\AppData\Local\AdGod\AdGod.exe`（PID `5800`）保持正常运行

### 跨端问题与后续建议
- **无阻塞项**：最新版 `AdGod_1.0.1_x64-setup.exe` 已就绪，可直接用于重发 GitHub Release `1.0.1`。

---

## [T-20261231-07] Desktop 端新增 WebDAV 双向智能同步（含墓碑合并、可选同步范围与自动防抖）

- **状态**：`DONE`
- **版本**：`1.0.1`（全端冻结，零新增外部 crate / npm 依赖）
- **构建范围**：`dist/` 与 `src-tauri/target/release/adgod.exe`（未改动 `extension/`，未重打 NSIS 安装包）

### 改动文件清单

**新建文件**：
- `src-tauri/src/system/webdav_sync.rs`：完整实现 `PROTOCOL.md` §11 双向智能同步引擎：
  - 共享文件 `adgod-sync-state.json` / `adgod-sync-state.adgod.enc.json`（与 §10 历史快照命名互不干扰，复用 §10.3 `ring` `PBKDF2-HMAC-SHA256` `200000` 迭代 + `AES-256-GCM` AAD `"adgod-backup-v1"` 加密信封与 `MKCOL`/代理/自签 TLS 请求链路）。
  - 加密防分叉红线：有密码优先 `GET` 加密文件（不存在则迁移明文，**加密 `PUT` 成功后**才 `DELETE` 旧明文）；无密码先探测加密文件，若远端存在则立即返回 `ENCRYPTED_PASSWORD_REQUIRED:` 前缀，严禁静默另建明文分叉。
  - 三方基线 `webdav_sync_baseline.json`（存放在私有数据目录，含 `remoteFingerprint = <normalizedServerUrl>|<normalizedRemoteDir>`，切换服务器/目录自动重置基线）；未勾选分区不写入基线，防止后续首次勾选时误生墓碑。
  - 规范键与定宽 UTC 毫秒时间戳（`YYYY-MM-DDTHH:MM:SS.sssZ`）；**首次同步防复活规则**（`baseline == null && remote != null` 时对远端已有 key 与标量盖戳 `1970-01-01T00:00:01.000Z`，独有项盖戳 `(now, deviceId)` 并入云端）；LWW-Element-Set 合并（同 `(updatedAt, updatedBy)` 时 `deleted == true` 胜出）；90 天墓碑 GC；无差异跳过 `PUT`。
  - **内置过滤器墓碑保护（含单测捕获并修复的二次同步防复活 bug）**：内置订阅/内置 DNS 过滤器遇远端墓碑仅降级 `enabled = false` 保留定义；通过 `build_local_items_with_guard` 在后续增量同步时保持 `baseline` 墓碑不误判为重新添加。
  - **`doq` 上游保留**：`dnsUpstreams` 同步落地仅应用 `doh`/`dot`/`udp` 并保留 `remaining_servers > 1` 保护，云端与基线原样保留 `doq` 且绝不产生删除墓碑。
  - **乐观并发与隔离红线**：`GET` 记录 `ETag`、`PUT` 附带 `If-Match`，`412 Precondition Failed` 自动重拉重并重试 1 次，`501` 降级无条件 `PUT` 一次；落地时严格保留 `webdav` / `network` / `outbound_proxy` / `general.autostart` / `apps` / Root CA。

**修改文件**：
- `src-tauri/src/config/models.rs`：新增 `WebDavSyncScope`（7 项开关，`dnsUpstreams` 默认 `false`）并向后兼容扩展 `WebDavSettings`（`syncEnabled`、`syncIntervalMinutes` 默认 `15`、`syncDeviceId`、`syncScope`、`lastSyncAt`、`lastSyncStatus`、`lastSyncError`、`lastSyncRevision`、`lastSyncEtag`），新增 `legacy_webdav_v10_defaults_sync_fields` 单测并扩展 `legacy_app_settings_defaults_webdav_fields`。
- `src-tauri/src/system/mod.rs`：导出 `webdav_sync`。
- `src-tauri/src/system/webdav.rs`：暴露 `send_webdav_request` / `auth_or_status_error` 为 `pub(crate)`；校验 `sync_interval_minutes` ∈ `5..=1440`；修复测试结构体字面量 `..Default::default()`。
- `src-tauri/src/state.rs`：新增 `webdav_sync_dirty_at` 与 `mark/clear/take_due_webdav_sync_debounce`；`save_and_sync` 在受同步分区变化且开启自动同步时标记脏时间戳；新增 `save_and_sync_without_dirty` 防止远端拉取回环触发上传。
- `src-tauri/src/bridge.rs`：补齐测试 `AppState` 的 `webdav_sync_dirty_at` 初始化。
- `src-tauri/src/commands.rs`：扩展 `update_webdav_settings`（保留 `sync_device_id` 与同步遥测，切换服务器/目录时清空旧 `last_sync_*` 与 `ETag`）；新增 `run_webdav_sync_shared`（与自动备份共用 `webdav_backing_up` 防重入锁，拉取变更后立即热重载过滤与 DNS 并广播 `"settings-synced"` / `"settings-updated"`）、`webdav_sync_now`、`webdav_reset_sync_baseline`。
- `src-tauri/src/lib.rs`：注册 `webdav_sync_now` 与 `webdav_reset_sync_baseline`；新增后台调度循环 `5.7`（启动 15s 后每 3s 检测 `12s` 变更防抖或 `sync_interval_minutes` 周期同步，普通错误退避 `5 min`，缺密退避 `15 min`，锁忙重标脏位重试）。
- `src/types/ipc.ts`：新增 `WebDavSyncScope`、`WebDavSyncResult` 并扩展 `WebDavSettings`。
- `src/hooks/useAdGod.ts`：监听 `"settings-updated"` 事件刷新；新增 `webDavSyncNow`、`webDavResetSyncBaseline`。
- `src/components/WebDavBackupCard.tsx`：卡片内新增独立 **WebDAV 双向云同步** 区块（`#67B279` 强调边框、上次同步状态与修订 `#N`、自动同步开关与间隔 `5–1440` 分钟、7 项范围勾选及 DNS 上游防环路提示、「立即同步」与「重置本地基线」按钮），并新增原生 `<dialog>` 同步解密密码输入弹窗与重置基线二次确认弹窗（遵循 Modern Web Guidance `closedby="any"` / light-dismiss / `returnValue` 重置规范）。
- `src/pages/SettingsPage.tsx`、`src/App.tsx`：透传 `onWebDavSyncNow`、`onWebDavResetSyncBaseline`。
- `src/i18n/zh-CN.ts`、`src/i18n/en-US.ts`：补齐 `webdav.sync*` 与 `webdav.scope*` 中英双语文案。

### 测试与构建输出摘要
- **前端打包**（`esbuild.exe` + Python，退出码 `0`，`1429ms`）：
  - `e:\WorkSpace\AdGod\dist\index.html`：`2,513 B`
  - `e:\WorkSpace\AdGod\dist\assets\index.js`：`530,480 B`
  - `e:\WorkSpace\AdGod\dist\assets\index.css`：`30,252 B`
- **Rust 单元测试**（`$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1`）：
  - **`56 passed; 0 failed; 1 ignored`**（`0.70s`，含 12 条既有 `rustls` deprecation warning，无错误）
  - 新增 §11 专项单测全过：
    - `config::models::tests::legacy_webdav_v10_defaults_sync_fields`
    - `system::webdav_sync::tests::first_sync_anti_resurrection_preserves_remote_tombstones_and_adds_unique_local_rule`
    - `system::webdav_sync::tests::incremental_add_modify_tombstone_readd_gc_and_tie_breaker`
    - `system::webdav_sync::tests::preserves_unchecked_sections_doq_upstreams_and_builtin_filters`（含首轮捕获并修复的内置墓碑防复活验证）
    - `system::webdav_sync::tests::mock_webdav_sync_anti_fork_skip_put_412_retry_501_fallback_and_isolation`
- **Release 二进制构建**（`$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1`）：
  - 退出码 `0`（`12m 26s`，仅 5 条既有 `rustls` deprecation warning）
  - `e:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe`：**`28,119,040 B`**（`2027/01/01 00:34:38`）
- **环境与红线核验**：
  - 版本冻结：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 均为 `1.0.1`
  - 宿主机系统代理未改：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）

### 跨端问题与后续建议
- **无阻塞项**：契约 `PROTOCOL.md` §11 已完整实现，待 Android 与 Home 同步任务完成后可开展三端真机 WebDAV 双向同步（含明文→加密迁移、`doq` 透传与 `412` 并发冲突）联调，并视发版计划再统一重打 NSIS 安装包。

---

## [T-20261231-06] 完善全仓 `.gitignore`，防止上传构建产物、缓存与敏感/临时文件

- **状态**：`DONE`
- **版本**：`1.0.1`（全端冻结，未修改任何版本号）
- **安全约束**：未执行任何 `git rm` / `git checkout` / `git reset` / `git clean` 或磁盘文件删除；仅修改仓库根 `.gitignore` 与本回执。

### 改动文件清单
- `.gitignore`（重构为 6 大分组、覆盖四端产物与敏感文件）
- `docs/sync/reports/desktop.md`

### 新 `.gitignore` 覆盖分类
1. **操作系统与编辑器 / IDE**：`.DS_Store`、`Thumbs.db`、`ehthumbs.db`、`desktop.ini`、`$RECYCLE.BIN/`、`.idea/`、`*.iml`、`.vscode/`、`.vs/`、`*.suo`、`*.user`、`*.swp`、`*.swo`、`*~`
2. **Node / 前端 / 浏览器扩展产物**：`node_modules/`、`dist/`、`.vite/`、`*.tsbuildinfo`、`npm-debug.log*`、`yarn-debug.log*`、`yarn-error.log*`、`pnpm-debug.log*`、`extension/dist/`、`extension/dist-firefox/`、`extension/*.xpi`、`extension/*.zip`
3. **Rust / Tauri / AdGod Home 构建产物与运行态数据**：`target/`、`src-tauri/target/`、`src-tauri/bin/`、`home/target/`、`home/data/`、`home/web/dist/`、`**/*.rs.bk`、`*.pdb`、`*.msi`、`*.exe`、`*.db`、`*.db-wal`、`*.db-shm`、`*.sqlite`、`*.sqlite3`、`*.sqlite-wal`、`*.sqlite-shm`
   - **`home/web/dist/` 依赖核查**：`home/.gitignore` 原本已忽略 `web/dist/`；只读核查 `home/build.rs:55-64` 确认干净 clone 缺失 `home/web/dist/` 时会自动回退生成提示页面（`Run python home/web/build.py.`），不会中断 Cargo 编译，因此在根 `.gitignore` 一并忽略完全安全。
   - **未全局忽略 `*.jar`**：确保 `android/gradle/wrapper/gradle-wrapper.jar` 继续被追踪；未忽略 `src-tauri/gen/`（`capabilities/default.json` 依赖 `src-tauri/gen/schemas/desktop-schema.json`）。
4. **Android / Gradle / Kotlin / JDK / JVM 崩溃转储**：`android/.gradle/`、`android/.kotlin/`、`android/.cxx/`、`android/build/`、`android/*/build/`、`android/captures/`、`android/local.properties`、`*.apk`、`*.aab`、`*.ap_`、`*.dex`、`*.jks`、`*.keystore`、`hs_err_pid*.log`、`replay_pid*.log`、`*.hprof`（已现场存在 `android/replay_pid13552.log` 与 `android/replay_pid6108.log`）
5. **Python / 临时文件 / 日志**：`__pycache__/`、`*.py[cod]`、`*.tmp`、`*.bak`、`*.log`
6. **敏感凭据、证书与导出备份文件**：`.env`、`.env.*.local`、`!.env.example`、`*.key`、`*.pem`、`*.crt`、`*.p12`、`*.pfx`、`*.adgod.json`、`*.adgod.enc.json`、`*.adgod-home.json`、`adgod-config*.json`、`adgod-backup-*.json`、`adgod-diagnostics-*.json`、`AdGod-RootCA-Magisk.zip`

### 核验结果
- **`git status --short`**：仅显示 `M .gitignore`（以及总控原本改动中的 `M docs/sync/ROADMAP.md`、`M docs/sync/tasks/desktop.md`），无异常新增或误删文件。
- **`git check-ignore --no-index -v`**：
  - 应忽略样本：**`55/55` 全部命中忽略**（含 `android/replay_pid13552.log`、`android/app/build/outputs/apk/debug/app-debug.apk`、`src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`、`home/web/dist/app.js`、`home/data/adgod.db`、`hs_err_pid9999.log`、`*.adgod.enc.json`、`AdGod-RootCA-Magisk.zip`、`*.key`/`*.pem`/`*.crt`/`*.jks` 等）。
  - 应保留样本：**`31/31` 全部未误忽略**（含 `src/`、`src-tauri/src/`、`src-tauri/assets/`、`src-tauri/icons/`、`src-tauri/Cargo.{toml,lock}`、`src-tauri/tauri.conf.json`、`src-tauri/gen/schemas/desktop-schema.json`、`src-tauri/capabilities/default.json`、`extension/src/`、`extension/manifest*.json`、`extension/scripts/pack_xpi.py`、`android/gradle/wrapper/gradle-wrapper.jar`、`android/gradle/wrapper/gradle-wrapper.properties`、`android/gradle/libs.versions.toml`、`android/gradle.properties`、`home/src/`、`home/Cargo.{toml,lock}`、`home/web/src/`、`home/web/build.py`、`home/docker/`、`home/openwrt/`、`docs/sync/`、`AGENTS.md`、`README.md`、`package.json`、`package-lock.json`、`.env.example`；其中 `.env.example` 命中否定规则 `!.env.example`）。
- **环境与红线核验**：
  - 版本冻结：5 处 manifest 均为 `1.0.1`
  - 宿主机系统代理未受影响：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）

### 历史已追踪但命中新 `.gitignore` 的产物清单（未擅自 `git rm --cached`，供用户裁决）
`git ls-files -ci --exclude-standard` 共检出 **`4,072`** 个历史已追踪产物（占当前总追踪数 `4,427` 的 92%）：

| 路径 / 类别 | 已追踪文件数 | 说明 |
| :--- | ---: | :--- |
| `android/**/build/` | `4,021` | Gradle/Kotlin 构建输出（含 `android/app/build/outputs/apk/debug/app-debug.apk`、`.class`、`.dex`、测试报告与临时目录） |
| `extension/dist-firefox/` | `33` | Firefox 扩展构建输出目录 |
| `android/.gradle/` | `15` | Gradle 本地缓存与锁文件 |
| `android/local.properties` | `1` | 含本机 Android SDK 绝对路径 |
| `extension/adgod-firefox.xpi` | `1` | Firefox 扩展打包产物 |
| `extension/adgod-firefox-source.zip` | `1` | AMO 提审源码压缩包 |

**用户可选清理命令（仅移出 Git 追踪，不删除本地磁盘文件，需用户自行确认执行）**：
```powershell
git rm -r --cached android/app/build android/core-data/build android/core-engine/build android/core-model/build android/core-net/build android/.gradle android/local.properties extension/dist-firefox extension/adgod-firefox.xpi extension/adgod-firefox-source.zip
```
*(若执行上述操作，后续建议重新提交一次清理 commit；若希望保留 Firefox `.xpi` 作为发布附件追踪，可按需从命令中剔除对应路径。)*

---

## [T-20261231-03] 重新打包 Windows 桌面端 NSIS 安装包（`AdGod_1.0.1_x64-setup.exe`）

- **状态**：`DONE`
- **版本**：`1.0.1`（全端冻结，未修改任何版本号）
- **包含变更**：`[T-20261231-02]`（引导完成白屏与开机自启整屏白屏修复）、`[T-20261227-05]`（WebDAV 云端加密备份与恢复）、`[T-20261227-02]`（`adgod://home` 深度链接与一键导入 AdGod Home）

### 改动文件清单
- 仅更新安装包构建产物与本回执报告（无业务源码变更）：
  - `src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`（重新打包生成）
  - `src-tauri/target/release/adgod.exe`（经 Tauri bundler 原地写入 `nsis` bundle 类型标记，字节大小不变）
  - `docs/sync/reports/desktop.md`

### 构建与校验摘要
- **前置产物核验**：
  - `dist/` 为 `[T-20261231-02]` 刚通过 `esbuild.exe` + Python 构建的最新产物（`2026-12-31 20:34:01`：`index.html` `2,513 B`、`assets/index.js` `517,040 B`、`assets/index.css` `30,252 B`）。
  - `extension/` 产物均晚于源码最后修改时间，无需重编（最新 `extension/src`：`2026-12-25 23:42:25`；`extension/dist/manifest.json`：`2026-12-26 17:42:24`；`extension/adgod-firefox.xpi`：`2026-12-26 23:58:33`，`141,694 B`）。
- **NSIS 打包命令**：
  - `$env:CARGO_INCREMENTAL="0"; & "e:\WorkSpace\AdGod\node_modules\.bin\tauri.cmd" bundle --bundles nsis --features custom-protocol --no-sign`（`tauri-cli 2.13.1`，退出码 `0`，耗时 `52s`；直接打包已编译的 `--release --features custom-protocol` 可执行文件，未触发 `npm run build`）
- **安装包产物信息**：
  - **路径**：`E:\WorkSpace\AdGod\src-tauri\target\release\bundle\nsis\AdGod_1.0.1_x64-setup.exe`
  - **字节大小**：`6,960,848 B`（`6.64 MiB`，旧版 `2026/12/26 23:38:32` 为 `6,897,419 B`）
  - **修改时间**：`2026-12-31 21:03:53`
  - **SHA-256**：`3F5F7659566E516186834C6DCD5353C7E3A1D2027916511D7D73E19C2C43BB3B`
- **随包主程序信息**：
  - `E:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe`：`27,173,888 B`（`2026-12-31 21:03:53`）
- **环境与红线核验**：
  - 版本冻结：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 均为 `1.0.1`
  - 宿主机系统代理未受影响：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）
  - 用户运行实例未触碰：`C:\Users\VOS-User\AppData\Local\AdGod\AdGod.exe`（PID `5860`）保持正常运行

### 跨端问题与后续建议
- **无阻塞项**：新安装包已就绪，可交付用户覆盖安装测试；如需实机验证请先由用户手动退出旧实例后再运行 `AdGod_1.0.1_x64-setup.exe`。

---

## [T-20261231-02] 修复 Windows 桌面端引导完成白屏与开机自启整屏白屏（GitHub Issue）

- **状态**：`DONE`
- **同步收尾**：`[T-20261227-05]` WebDAV 云端备份与恢复（详见下方 `[T-20261227-05]` 条目，状态 `DONE`）
- **版本**：`1.0.1`（全端冻结，未修改任何版本号）
- **构建范围**：`dist/` 与 `src-tauri/target/release/adgod.exe`（未改动 `extension/`，未重打 NSIS 安装包）

### 根因定位（精确到文件与行号）

#### 问题 1：「安装启动后，完成引导会白屏，点左上角返回可显示本该显示的界面」
- **确切根因**：`src/App.tsx:23-41`（修复前）与 `src/App.tsx:126-130`（修复前）存在 React 导航状态分裂 bug：
  - 初始状态 `history = ["home"]`、`historyIdx = 0`。
  - 完成或跳过引导触发 `onClose()` 调用 `navigate("home")`；`setHistory` 内检测到 `prev[historyIdx] === page`（`"home" === "home"`）返回原数组（长度仍为 `1`），但紧接着**无条件执行** `setHistoryIdx((prev) => prev + 1)`，导致 `historyIdx` 变为 `1`。
  - 随后 `activePage = history[1]` 变为 `undefined`，`<main>` 中没有任何分支匹配，呈现整块白屏；同时 `TitleBar` 的 `canGoBack = historyIdx > 0` 变为 `true`，露出左上角返回箭头。点击返回后 `historyIdx` 从 `1` 退回 `0`，重新渲染出 `history[0] = "home"`。
  - 该缺陷在任意页面重复导航当前页（如侧栏点击当前页或托盘事件跳转当前页）时也会触发。
- **修复方案**：
  - 将 `history` / `historyIdx` 合并为原子状态 `nav = { history: PageId[]; idx: number }`，钳制 `safeIdx` 并兜底 `activePage = nav.history[safeIdx] ?? "home"`；重复导航当前页不再推进索引。
  - 引导关闭回调改为 `resetToHome()`（重置为 `{ history: ["home"], idx: 0 }`）。
  - 新增 `src/components/ErrorBoundary.tsx` 包裹 `<App />`（`src/main.tsx`）与 `<main>`（`src/App.tsx`），并提供「返回主页 / 重新加载」恢复按钮；`src/main.tsx` 拦截无效/空/`javascript:` `<a>` 点击防止 WebView2 意外跳转。
  - `src/components/OnboardingWizard.tsx` 的完成逻辑改为优先调用 `onConfigureAutostart(enabled, captureMode === "winDivert")`（包裹 `try/catch` 防止 dev 模式或取消 UAC 阻塞引导完成），保证 WinDivert 模式下自启配置与设置页一致。

#### 问题 2：「自启启动后整个白屏，需要重启程序」
- **确切根因**：
  1. **隐藏窗口过早创建 WebView2 与透明 Mica 合成挂起**：`src-tauri/tauri.conf.json:21-26` 配置 `"decorations": false, "transparent": true, "visible": false`，且 `src-tauri/src/lib.rs:150-169`（修复前）在 `--minimized` / `start_minimized` 开机自启时仍预先创建隐藏的 WebView2 窗口并调用 `apply_mica`，在 Windows 登录早期 DWM / WebView2 合成器未稳态时容易卡在未绘制的纯白帧；后续从托盘唤醒（`show_main_window`）仅执行 `show/unminimize/set_focus`，无前端就绪检查与自动恢复。
  2. **管理员提权自启与普通启动共用 WebView2 数据目录且无登录延迟**：`src-tauri/src/lib.rs` 未设置隔离的 `WEBVIEW2_USER_DATA_FOLDER`，提权计划任务与普通启动共享 `%LOCALAPPDATA%\com.adgod.app\EBWebView` 易发生权限/锁冲突；`src-tauri/src/system/win_autostart.rs:33-36`（修复前）的 `<LogonTrigger>` 缺少 `<Delay>`，登录瞬间即抢跑启动。
  3. **本地代理绕过列表缺失 `tauri.localhost`**：`src-tauri/src/system/win_proxy.rs:13-14` 的 `DEFAULT_OVERRIDE` 未包含 `*.localhost;tauri.localhost;`，`src-tauri/src/proxy/outbound.rs:108` 的 `is_lan_or_loopback` 也未匹配 `*.localhost`。
  4. **启动期 IPC 失败停死与无首屏防白底**：`src/hooks/useAdGod.ts:56-65`（修复前）首次 `get_dashboard_state` 无重试，失败后停在 `loading = false && dashboard = null` 死循环转圈且未渲染 `ToastHost`；`index.html` 缺乏跟随深/浅色的初始背景与启动占位盾牌 SVG。
- **修复方案**：
  - `src-tauri/tauri.conf.json`：为 `main` 窗口新增 `"create": false`。
  - `src-tauri/src/system/win_window.rs`：新增 `resolve_webview_data_dir` / `configure_webview2_user_data_folder`（按普通/提权隔离至 `webview2` 与 `webview2-elevated`）、`should_start_hidden` 与 `refresh_window_attributes_on_show`。
  - `src-tauri/src/lib.rs` & `src-tauri/src/state.rs` & `src-tauri/src/commands.rs`：在 Tauri Builder 初始化前设置 `WEBVIEW2_USER_DATA_FOLDER`；`--minimized` / `start_minimized` 且无待处理深链时延迟创建主 WebView2 窗口；`show_main_window` 通过 `run_on_main_thread` 调度 `show_main_window_sync` 懒创建或置前窗口、刷新 DWM 属性、广播 `"window-shown"` 并启动 `spawn_frontend_watchdog`（可见且 `frontend_ready == false` 时最多每 5 秒触发 2 次 `win.reload()` 自愈）。
  - `src-tauri/src/system/win_autostart.rs`：`<LogonTrigger>` 增加 `<Delay>PT10S</Delay>`，并在 `sync_autostart_if_elevated` 中同步检测 `<delay>`。
  - `src-tauri/src/system/win_proxy.rs` & `src-tauri/src/proxy/outbound.rs`：补齐 `*.localhost;tauri.localhost` 绕过规则。
  - `index.html`、`src/hooks/useTheme.ts`、`src/main.tsx`、`src/hooks/useAdGod.ts`、`src/App.tsx`：添加深/浅色防白底内联样式与 `#67B279` 盾牌启动占位；挂载即调用 `mark_frontend_ready`；首屏 `get_dashboard_state` 增加 6 档指数退避重试（`0/300/600/1200/2000/3000ms`）与可见错误恢复界面（重试 / 重载 + `ToastHost`）；监听 `"window-shown"` 自动刷新。

### 改动文件清单（`[T-20261231-02]`）
- `src-tauri/tauri.conf.json`
- `src-tauri/src/system/win_window.rs`
- `src-tauri/src/system/win_autostart.rs`
- `src-tauri/src/system/win_proxy.rs`
- `src-tauri/src/proxy/outbound.rs`
- `src-tauri/src/state.rs`
- `src-tauri/src/commands.rs`
- `src-tauri/src/lib.rs`
- `src-tauri/src/bridge.rs`（补齐测试 `AppState` 初始化字段）
- `index.html`
- `src/main.tsx`
- `src/hooks/useTheme.ts`
- `src/hooks/useAdGod.ts`
- `src/components/ErrorBoundary.tsx`（新建）
- `src/components/OnboardingWizard.tsx`
- `src/App.tsx`

### 测试与构建输出摘要
- **前端构建**（`esbuild.exe` + Python，见 `dist/`）：退出码 `0`（`1366ms`）
  - `e:\WorkSpace\AdGod\dist\index.html`：`2,513 B`
  - `e:\WorkSpace\AdGod\dist\assets\index.js`：`517,040 B`
  - `e:\WorkSpace\AdGod\dist\assets\index.css`：`30,252 B`
- **Rust 单元测试**（`$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release -j 1`）：
  - **`51 passed; 0 failed; 1 ignored`**（`0.73s`，含 12 条既有 `rustls` deprecation warning，无错误）
  - 新增自启/窗口单测：`system::win_window::tests::evaluates_start_hidden_rules_correctly`、`system::win_window::tests::isolates_webview_data_dir_by_elevation`，并更新 `system::win_autostart::tests::builds_valid_escaped_elevated_task_xml`（断言 `<Delay>PT10S</Delay>`）
- **Release 二进制构建**（`$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol -j 1`）：
  - 退出码 `0`（`12m 28s`，5 条既有 `rustls` deprecation warning）
  - `e:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe`：**`27,173,888 B`**（`2026/12/31 20:53:16`）
- **环境与红线核验**：
  - 版本冻结：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 均为 `1.0.1`
  - 宿主机系统代理未受影响：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）

### 跨端问题与后续建议
- **无阻塞项**：如需面向终端用户发布修复，可待总控验收后统一重打 `AdGod_1.0.1_x64-setup.exe`（注意当前宿主机 `C:\Users\VOS-User\AppData\Local\AdGod\AdGod.exe` PID `5860` 正在运行，本次未触碰用户运行实例）。
- **验证建议**：安装新版本后可实机复测 ① 全新数据目录首次启动完成/跳过引导直接进主页、② 开启开机自启并带 `--minimized` 启动后点击托盘图标正常显示主界面且无白屏。

---

## [T-20261227-05] 桌面端新增 WebDAV 云端备份与恢复

- **状态**：`DONE`（随 `[T-20261231-02]` 一并完成收尾与全量验证）
- **版本**：`1.0.1`（冻结，未修改）
- **构建范围**：`dist/` 与 `src-tauri/target/release/adgod.exe`（未改动 `extension/`，未重打 NSIS 安装包）

### 改动文件清单
- `src-tauri/Cargo.toml`：直接声明锁文件已缓存的 `ring = "0.17"`（`0.17.14`，零拉新 crate）
- `src-tauri/src/config/models.rs`：向后兼容新增 `WebDavSettings`（对齐 `PROTOCOL.md` §10.1）并挂载于 `AppSettings.webdav`（`#[serde(default)]`），附旧配置反序列化单测
- `src-tauri/src/system/webdav.rs`（新建，导出于 `src-tauri/src/system/mod.rs`）：
  - WebDAV HTTP 客户端：`PROPFIND` Depth 1、递归 `MKCOL`、`PUT`、`GET`、`DELETE`、Basic Auth、局域网/回环 `no_proxy()`、公网走 `active_internal_proxy_url` 可回退直连、按需 `allowInsecureTls`
  - 多命名空间/大小写无关 XML 解析器，严格百分号解码与纯文件名正则校验（拒绝 `/`、`\`、`..` 穿越）
  - 基于 `ring` 的 `PBKDF2-HMAC-SHA256`（16B 随机 salt、`200000` 迭代、解密校验 `10_000..=2_000_000`）+ `AES-256-GCM`（12B 随机 nonce、AAD `"adgod-backup-v1"`、密文+16B tag 标准 Base64）信封加解密
  - 文件命名（`adgod-backup-desktop-<YYYYMMDD-HHMMSS>[.adgod.enc].json`）与保留清理（`maxRemoteBackups > 0` 仅清理旧 `desktop` 备份，绝不误删 `android` / `home`）
  - 凭据与本机配置隔离：导出载荷绝不含 `webdav` 凭据；恢复严格保留本端 `webdav` / `network` / `outbound_proxy` / `general.autostart` / `apps` / Root CA
  - 修复 `mock_webdav_end_to_end_...` 中 2 处 `E0502` 借用冲突（提取 `let target_dav = target.webdav.clone();`）
- `src-tauri/src/dns/home_import.rs`：在 `export_portable_config_v1` 补齐非敏感 `desktop` 扩展节，新增 `apply_desktop_extension_v1`（仅同端 `sourceApp == "desktop"` 时应用非敏感项，严禁触碰 `webdav` / `network` / `outbound_proxy` / `autostart` / `apps` / Root CA）
- `src-tauri/src/state.rs`、`src-tauri/src/bridge.rs`、`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`：新增防重入锁 `webdav_backing_up: Arc<AtomicBool>`（及 RAII `AtomicFlagGuard`）、6 个 Tauri 命令（`update_webdav_settings`、`test_webdav_connection`、`webdav_backup_now`、`webdav_list_backups`、`webdav_restore_backup`、`webdav_delete_backup`）、后台自动定时备份调度（启动 90s 后每 5 min 检查，失败退避 15 min）
- `src/types/ipc.ts`、`src/hooks/useAdGod.ts`、`src/components/WebDavBackupCard.tsx`（新建）、`src/pages/SettingsPage.tsx`、`src/App.tsx`、`src/i18n/{zh-CN,en-US}.ts`：设置页「应用设置」新增 **WebDAV 云端备份与恢复** 卡片（`AdGod` 品牌、`#67B279`、中英双语、深浅色、保存后 `justSavedRef` 同步归一化目录、原生 `<dialog>` 恢复/删除二次确认及加密密码输入弹窗）

### 测试与构建输出摘要
- 随 `[T-20261231-02]` 同批次完成验证：**`51 passed; 0 failed; 1 ignored`**（`0.73s`）
- WebDAV 专项测试全过：
  - `config::models::tests::legacy_app_settings_defaults_webdav_fields`
  - `system::webdav::tests::validates_remote_dir_server_url_and_backup_filenames`
  - `system::webdav::tests::parses_multi_namespace_case_insensitive_propfind_xml`
  - `system::webdav::tests::retention_prunes_only_own_source_app_backups`
  - `system::webdav::tests::encryption_envelope_round_trips_and_rejects_bad_password_tamper_and_iterations`
  - `system::webdav::tests::mock_webdav_end_to_end_mkcol_put_list_restore_retention_delete_and_isolation`
- 产物路径与大小：`dist/assets/index.js`（`517,040 B`）、`dist/assets/index.css`（`30,252 B`）、`dist/index.html`（`2,513 B`）、`src-tauri/target/release/adgod.exe`（`27,173,888 B`）

### 需要主对话裁决或转发给其他端的跨端问题
- **无阻塞项**：WebDAV 契约 `PROTOCOL.md` §10 已完整落地，待 Android / Home 完成后可进行三端共享目录及 `PBKDF2-HMAC-SHA256 + AES-256-GCM` 密文二进制互通联调。

---

## [T-20261227-02] 桌面端适配 `adgod://home` 深度链接与一键导入 AdGod Home

- **状态**：`DONE`
- **版本**：`1.0.1`（按要求冻结，未修改任何端版本号）
- **构建范围**：`dist/` 与 `src-tauri/target/release/adgod.exe`（本次未重打 NSIS 安装包，未改动 `extension/`）

### 改动文件清单

**新建文件**：
- `src-tauri/src/system/win_protocol.rs`：Windows 当前用户注册表 `HKCU\Software\Classes\adgod` URL Protocol 注册（`URL Protocol`、`DefaultIcon`、`shell\open\command = "\"<current_exe>\" \"%1\""`，免管理员权限，附纯函数单测）
- `src-tauri/src/dns/home_import.rs`：
  - `parse_home_import_payload`：按 `PROTOCOL.md` §6.3 解析 `adgod://home?...` URI 与 `.adgod-home.json`（含 UTF-8 BOM/引号剥离、`v <= 1` / `profileVersion <= 1` 校验、协议白名单拒绝 `javascript:` / `file:` / `data:` 等、`cid` 字符集与长度 `<= 64` 校验、最小参数回退）
  - Desktop 协议降级辅助（`proto=doq` 自动按 `doh -> dot -> udp` 回退并携带 `protocolFallbackReason`；不可用协议亦自动回退并提示）
  - `build_doh_endpoint_with_client_id`（仅在路径以 `/dns-query` 结尾时拼接 `/<urlEncode(cid)>`，防重复拼接）
  - `build_adgod_home_preset`（生成/更新 `id = "adgod-home-lan"` 预设并提取 `bootstrapIp`）
  - `fetch_home_portable_config_v1`（`no_proxy()` 直连 + 可选 `Bearer Token` + 可选 `allow_insecure_tls` 调用 `GET <apiUrl>/api/v1/config/export`）
  - `export_portable_config_v1` / `parse_portable_config_v1` / `apply_portable_config_v1`（对齐 `PROTOCOL.md` §4，忽略未知 `android`/`home` 扩展节、跳过不兼容 `doq` 上游；`for_home_sync()` 合并 DNS 过滤器、DNS 用户规则、非元素隐藏用户规则与白名单；`full_merge()` 全量合并）
- `src/components/HomeImportDialog.tsx`：全局挂载的原生 `<dialog>` 确认弹窗（严禁静默生效；展示来源徽章、安全提示、服务端名称/主机/API 地址、协议切换 `DoH`/`DoT`/`UDP`、DoQ 降级告警、实时端点预览、可编辑 `ClientID` 校验、Token 脱敏状态、自签 TLS 勾选与徽章、「先探测连通性」、可选「同时同步 Home 过滤规则（Schema v1）」与「确认一键导入并启用」）

**修改文件**：
- `src-tauri/src/system/mod.rs`：导出 `win_protocol`
- `src-tauri/src/dns/mod.rs`：导出 `home_import`
- `src-tauri/src/state.rs`：`AppState` 新增 `pending_home_import: Arc<Mutex<Option<String>>>` 及 `set/get/clear_pending_home_import` 方法
- `src-tauri/src/bridge.rs`：
  - `POST /api/v1/import-link` 严格安全隔离：仅允许**无 `Origin` 头**且携带 `X-AdGod-Client: adgod-cli:<ver>` 的本机 CLI 进程调用；拒绝一切带 `Origin` 的浏览器网页与扩展请求（返回 `403`，不附带 CORS 头），不污染 `connected_extensions`；校验 payload 后写入 `pending_home_import`、置前窗口并广播 `"adgod-home-import"`
  - 新增 `forward_import_link_to_bridge(port, raw)` 本机回环同步转发辅助函数
- `src-tauri/src/lib.rs`：
  - `extract_home_import_arg` 与 `read_configured_bridge_port`：启动最早阶段检查 `adgod://...` 参数或 `.adgod-home.json` 路径；检测到已运行实例时通过 `/api/v1/import-link` 热唤起并退出新进程，否则写入 `pending_home_import` 冷启动并自动显示主窗口
  - 启动后台任务调用 `system::win_protocol::register_adgod_url_protocol()`
  - 注册 6 个新 Tauri 命令
- `src-tauri/src/commands.rs`：新增 `get_pending_home_import`、`clear_pending_home_import`、`parse_home_import_payload`、`apply_home_import_profile`、`export_portable_config_v1`、`import_portable_config_v1`
- `src/types/ipc.ts`：新增 `HomeImportProfile`、`ApplyHomeImportRequest`、`PortableConfigImportSummary`、`ApplyHomeImportResult`、`PortableConfigImportResult`
- `src/hooks/useAdGod.ts`：启动期拉取 `get_pending_home_import`、监听 `"adgod-home-import"` 事件，暴露 `openHomeImportFromRaw`、`dismissHomeImport`、`applyHomeImport`、`exportPortableConfigV1`、`importPortableConfigV1`
- `src/App.tsx`：在主界面与首次配置引导分支均全局挂载 `<HomeImportDialog />` 并透传回调
- `src/pages/DnsProtectionPage.tsx`：新增「导入链接 / 配置」入口弹窗（支持粘贴 `adgod://home?...` / JSON 或选择 `.adgod-home.json` 文件）
- `src/pages/SettingsPage.tsx`：在「应用设置」页新增「跨端配置同步（Schema v1 JSON）」导出/导入卡片（导入时自动识别 `"type": "adgod-home-connect"` 并拉起 `HomeImportDialog`）
- `src/i18n/zh-CN.ts`、`src/i18n/en-US.ts`：补齐 `homeImport`、`dns.importLink*`、`settings.portable*` 中英文文案

### 测试与构建输出摘要

- **桌面前端打包（仅更新 `dist/`，未改动 `extension/`）**：
  - `build_desktop_frontend()`（复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python）→ 退出码 `0`（`1393ms`）
  - `e:\WorkSpace\AdGod\dist\assets\index.js`：`483,897 B`
  - `e:\WorkSpace\AdGod\dist\assets\index.css`：`30,252 B`
- **Rust 单元测试**：
  - `$env:CARGO_INCREMENTAL="0"; cargo test --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --lib --release` → **`43 passed; 0 failed; 1 ignored`**（`0.69s`，含 12 条既有 `rustls` deprecation warning，无错误）
  - 新增 9 项单测全部通过：`dns::home_import::tests`（7 项：完整 URI、精简 URI 与 UDP 变体、DoQ 按 `doh -> dot -> udp` 回退、非法协议/版本/ClientID 拒绝、含 BOM 的 `.adgod-home.json` 解析、DoH `clientId` 防重复拼接、Schema v1 往返与合并忽略未知字段）、`system::win_protocol::tests::formats_open_command_and_default_icon`、`bridge::tests::bridge_import_link_enforces_cli_only_and_forwards_cleanly`
- **Release 二进制构建**：
  - `$env:CARGO_INCREMENTAL="0"; cargo build --manifest-path e:\WorkSpace\AdGod\src-tauri\Cargo.toml --release --features custom-protocol` → 退出码 `0`（`3m 11s`，5 条既有 `rustls` deprecation warning）
  - `e:\WorkSpace\AdGod\src-tauri\target\release\adgod.exe`：**`26,676,736 B`**
- **环境与版本红线核验**：
  - 版本冻结：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`extension/manifest.json`、`extension/manifest.firefox.json` 均为 `1.0.1`
  - 宿主机系统代理未受影响：`ProxyEnable=1 ProxyServer=127.0.0.1:7890`
  - `e:\WorkSpace\RustGuard` 保持空目录（`0` items）

### 需要主对话裁决或转发给其他端的跨端问题

- **无阻塞项**：契约 `PROTOCOL.md` §4 / §6.1 / §6.2 / §6.3 对齐完整，可待 `Home` 完成 `[T-20261227-01]` 后进行真实局域网 `adgod://home?...`、`.adgod-home.json` 与 `GET /api/v1/config/export` 联调。
- **后续可选提醒**：本次按要求未重打 NSIS 安装包，且 `extension/` 未改动；待三端联调验收并决定发版时再统一重编 `AdGod_1.0.1_x64-setup.exe`。
