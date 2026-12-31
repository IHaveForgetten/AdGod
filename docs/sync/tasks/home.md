# AdGod 任务单 — Home

- **归属端**：Home（`AdGod Home` — NAS / Docker / OpenWrt，Rust 静态单二进制 + 内嵌 Web 管理控制台）
- **独占可写目录**：`home/`
- **共享只读参考**：`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src-tauri/src/dns/*`、`src-tauri/src/telemetry/sqlite.rs`、`src/styles/*`、`src/i18n/*`（严禁修改）
- **专属回执文件**：[reports/home.md](../reports/home.md)（已由 Home 子对话创建与维护，主对话只读）
- **调度子代理**：`adgod-home-worker`（独占 `home/**`, `docs/sync/reports/home.md`）
- **契约与看板**：[PROTOCOL.md](../PROTOCOL.md) ｜ [ROADMAP.md](../ROADMAP.md)

## 本端红线与构建提醒
1. **品牌与视觉**：严格使用 `AdGod` / `AdGod Home`（`A`、`G` 大写），主色 `#67B279`。
2. **版本号冻结**：当前为 `1.0.1`；未经用户明确要求，严禁修改 `home/Cargo.toml` 中的版本号。
3. **环境红线**：宿主机为 Windows PowerShell 5.1（严禁 `&&` / `||`）；严禁修改系统代理（`127.0.0.1:7890` / FlClash）；严禁触碰 `e:\WorkSpace\RustGuard`；严禁执行 `git checkout` / `git reset` / `git clean`。
4. **构建与测试提示**：
   - Web 前端打包使用 `python home/web/build.py`（底层复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe`）。
   - Rust 构建/测试使用 `--release -j 1`，并按需校验 `--no-default-features`（OpenWrt 低闪存裁剪）；本地冒烟测试需绕过宿主机 `127.0.0.1:7890` 系统代理。

## 回执格式约定
每完成或阻塞一项任务，请在 `docs/sync/reports/home.md` **顶部**按同一编号 `[T-YYYYMMDD-NN]` 写入：
- 状态：`DONE` / `BLOCKED` / `NEED_DECISION`
- 改动文件清单
- 测试与构建输出摘要（含产物路径与字节大小）
- 需要主对话裁决或转发给其他端的跨端问题

---

## 任务队列

<!-- 主对话在此行下方顶部追加新任务卡 -->

## [T-20261227-07] Home 端新增 WebDAV 云端备份与恢复
- **状态**：VERIFIED（2026-12-31 总控抽查验收通过：`adgod-home.exe` `18,667,520 B`、22 lib + 2 E2E + 12/12 实机冒烟全绿、版本冻结 `1.0.1`）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §10，与 Desktop / Android 并行开发）
- **目标与背景**：为 `AdGod Home` 增加完整的 WebDAV 云端备份与恢复能力，提供管理端 `/control/webdav/*` 接口、可选端到端 `PBKDF2-HMAC-SHA256 + AES-256-GCM` 加密信封、后台定时自动备份、同端保留策略清理、局域网自签 TLS 及内嵌 Web 控制台 UI，并与 Desktop / Android 共享云端目录互通。
- **明确改动范围**（仅限 `home/`）：
  1. **`home/Cargo.toml`**：直接声明锁文件已缓存的 `ring = "0.17"`（不拉新外部 crate）。
  2. **`home/src/config/models.rs`**：向后兼容新增 `WebDavConfig`（字段对齐 `PROTOCOL.md` §10.1），挂载于 `HomeConfig.webdav`（`#[serde(default)]`）。
  3. **新建 `home/src/storage/webdav.rs`**（在 `storage/mod.rs` 导出）：
     - 实现 WebDAV HTTP 客户端：`PROPFIND`（Depth 1）、递归 `MKCOL`、`PUT`、`GET`、`DELETE`、Basic Auth、局域网/回环 `no_proxy()`、公网按需走 `dns.upstream_proxy`、`allowInsecureTls`。
     - 命名空间无关的多前缀 XML 解析器，严格解码并校验纯文件名（防 `/`、`\`、`..` 穿越）。
     - 基于 `ring` 实现 `PBKDF2-HMAC-SHA256`（16B salt、`200000` 迭代）+ `AES-256-GCM`（12B nonce、AAD `"adgod-backup-v1"`、密文+16B tag 标准 Base64）加密/解密信封。
     - 严格对齐 §10.2 文件命名与保留清理（仅删旧 `home` 备份，不误删 `desktop`/`android`）；备份载荷复用 `export_portable_v1`（绝不含 `webdav`/`auth`/`tls` 私钥）；恢复时严格保留本端 `webdav`、`auth`、`tls`、`http`、`initialized` 并立即重载过滤与 DNS 引擎。
  4. **`home/src/web/api_control.rs`、`home/src/web/mod.rs`、`home/src/lib.rs`**：
     - 按 `PROTOCOL.md` §10.5 注册 7 个管理员鉴权接口：`GET/POST /control/webdav/config`（脱敏返回 `hasPassword`/`hasEncryptionPassword`，留空保留原密码，支持 `clearPassword`/`clearEncryptionPassword`）、`POST /control/webdav/test`、`POST /control/webdav/backup`、`GET /control/webdav/list`、`POST /control/webdav/restore`、`POST /control/webdav/delete`。
     - 在 `spawn_background_tasks` 增加防重入定时自动备份任务。
  5. **内嵌 Web 控制台**（`home/web/src/pages/settings.ts`、`home/web/src/i18n.ts`、`home/web/src/styles/main.css`）：
     - 在设置页备份区域新增完整 **WebDAV 云端备份与恢复** 卡片（严格品牌名 `AdGod Home`、主色 `#67B279`、中英双语、深浅色、零外部 CDN）：配置表单（含已保存密码占位与显式清除开关）、测试连接、立即备份、刷新列表、云端备份表格（来源端与加密徽章、大小、时间）、恢复/删除二次确认及加密密码输入弹窗。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4 与 §10（含 §10.3 位级互通加密信封、§10.1 凭据隔离红线与 §10.5 接口定义）。
- **验收标准**：
  1. 新增 Rust 单测（加密信封往返/错密码/篡改、XML 多前缀解析、文件名穿越拒绝、保留清理仅清 `home`）及 `home/tests/integration_e2e.rs` 本地回环 mock WebDAV 全链路测试（鉴权 `401`、配置脱敏、测试连接、明文/加密备份、列表、恢复不覆盖管理员密码与 WebDAV 凭据、删除）。
  2. `python home/web/build.py` 零外部 CDN 打包成功。
  3. `cargo test --manifest-path home/Cargo.toml --lib --release -j 1` 与 `--test integration_e2e --release -j 1` 全部通过；`cargo check --manifest-path home/Cargo.toml --no-default-features --release -j 1` 零错误。
  4. 重编 `home/target/release/adgod-home.exe` 并绕过宿主机系统代理做单二进制冒烟测试验证新路由与内嵌 UI；在 `docs/sync/reports/home.md` 顶部按 `[T-20261227-07]` 写入回执并直接向总控主对话回报摘要。
- **构建与版本要求**：构建更新 `home/web/dist/*` 与 `home/target/release/adgod-home.exe`；**严禁修改版本号**（保持 `1.0.1`）。

## [T-20261227-01] 增加一键导入 Desktop / Android 客户端（深链、离线二维码与配置包）
- **状态**：VERIFIED（2026-12-27 总控抽查验收通过）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §6.3，与 Desktop / Android 并行开发）
- **目标与背景**：当前 `AdGod Home` 控制台「设备接入指引」仅展示纯文本地址，用户需手动输入主机、端口、协议、Token、ClientID 才能接入桌面端与安卓端。本次在 `AdGod Home` 后端与内嵌 Web 控制台增加「一键导入到 AdGod Desktop / AdGod for Android」能力，支持自定义协议深链 `adgod://home?...`、零外部依赖离线 SVG 二维码与 `.adgod-home.json` 离线配置包。
- **明确改动范围**（仅限 `home/`）：
  1. **后端接口**（`home/src/web/api_control.rs`、`home/src/web/mod.rs`）：新增管理员鉴权接口 `POST /control/client-import-profile`，按 `PROTOCOL.md` §6.3 生成规范的 `deepLink` 与 `profile` JSON；自动优先选取非回环局域网 IPv4 或 `tls.serverName`；支持按需自动创建 `readOnly: true` API Token（`includeReadOnlyToken`）及自动登记 `PersistentClient`（`registerClient`，避免重复条目）；保留 `/api/v1/info` 现有字段兼容。
  2. **离线二维码模块**（新建 `home/web/src/qr.ts`）：纯 TypeScript 实现零外部 CDN 依赖的 QR Code SVG 生成器（Byte 模式，至少支持 Version 1–16、ECC-L/M，可稳定编码 300+ 字节的 `adgod://home?...` 链接）。
  3. **内嵌 Web 控制台 UI**（`home/web/src/pages/settings.ts`、`home/web/src/i18n.ts`、`home/web/src/styles/main.css`，并可在 `dashboard.ts` / `clients.ts` 加快捷跳转按钮到设置页的一键导入区）：
     - 升级「设备接入指引」为「一键导入到 AdGod 客户端」面板（中英双语、深浅色、主色 `#67B279`、严格品牌名 `AdGod Home` / `AdGod` / `AdGod for Android`）：
     - 提供主机选择器（自动枚举 `localIps` 与 `tls.serverName` 且可手动编辑；为 Android 选择 `127.0.0.1` 时显示局域网地址提醒）、协议选择器（`DoH` / `DoT` / `DoQ` / `UDP`，依据 `/api/v1/info` 显示可用项并标注 Desktop 支持 DoH/DoT/UDP、Android 全支持）、ClientID 输入框（预置 `desktop-win` / `android-phone`）、可选开关「同时在客户端策略登记该 ClientID」「附带只读 API Token（带敏感凭据提示，默认关闭）」「默认勾选同步过滤规则（`sync=1`）」「允许局域网自签 TLS 证书（启用自签 TLS 时默认勾选）」。
     - **AdGod Desktop (Windows)** 操作区：「一键导入到 AdGod Desktop」（触发 `adgod://home?...`）、「复制导入链接」、「下载 `.adgod-home.json`」。
     - **AdGod for Android** 操作区：实时渲染离线 SVG 二维码（扫码直达 `adgod://home?...`）、「一键导入到 AdGod for Android」（手机浏览器直点触发 `adgod://home?...`）、「复制导入链接」、「下载 `.adgod-home.json`」。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §6.2 与 §6.3（全部参数命名、DoH 基地址不预拼 `clientId`、Token 最小只读权限与安全提示）。
- **验收标准**：
  1. 新增 Rust 单测校验 `POST /control/client-import-profile` 的 `deepLink` 参数编码、`.adgod-home.json` 字段完整性、`includeReadOnlyToken` 生成只读 Token、`registerClient` 幂等登记及非法参数校验。
  2. 更新 `home/tests/integration_e2e.rs` 覆盖一键导入接口闭环。
  3. 前端打包 `python home/web/build.py` 成功，无外部 CDN 引用。
  4. `cargo test --manifest-path home/Cargo.toml --lib --release -j 1` 与 `--test integration_e2e --release -j 1` 全部通过；`cargo check --manifest-path home/Cargo.toml --no-default-features --release -j 1` 零错误。
  5. 重编 `home/target/release/adgod-home.exe` 并验证单二进制启动后新接口与内嵌页面可用（测试时绕过宿主机 `127.0.0.1:7890` 系统代理）。
- **构建与版本要求**：构建更新 `home/web/dist/*` 与 `home/target/release/adgod-home.exe`；**严禁修改版本号**（保持 `1.0.1`）。
