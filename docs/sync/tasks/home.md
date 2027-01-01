# AdGod 任务单 — Home

- **归属端**：Home（`AdGod Home` — NAS / Docker / OpenWrt，Rust 静态单二进制 + 内嵌 Web 管理控制台）
- **独占可写目录**：`home/`
- **共享只读参考**：`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src-tauri/src/dns/*`、`src-tauri/src/telemetry/sqlite.rs`、`src/styles/*`、`src/i18n/*`（严禁修改）
- **专属回执文件**：[reports/home.md](../reports/home.md)（已由 Home 子对话创建与维护，主对话只读）
- **调度子代理**：`adgod-home-worker`（独占 `home/**`, `docs/sync/reports/home.md`）
- **契约与看板**：[PROTOCOL.md](../PROTOCOL.md) ｜ [ROADMAP.md](../ROADMAP.md)

## 本端红线与构建提醒
1. **品牌与视觉**：严格使用 `AdGod` / `AdGod Home`（`A`、`G` 大写），主色 `#67B279`。
2. **版本号**：本次已获用户明确指令升级至 `1.0.2`（`home/Cargo.toml`、`home/openwrt/Makefile`、`home/docker/docker-compose.yml`、`home/README.md`、`home/docker/README.md`、`home/openwrt/README.md` 同步升级）。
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

## [T-20270101-05] Home 端升级至 `1.0.2` 并扩展 WebDAV 五端 `sourceApp` 与一键导入 `macos`/`ios` 适配
- **状态**：VERIFIED（2027-01-01 总控验收通过：27 lib + 3 E2E + OpenWrt `--no-default-features --locked` + `6/6` `1.0.2` 冒烟全绿、`adgod-home.exe` `19,513,856 B`）
- **优先级**：P1
- **前置依赖**：无（契约已更新至 `PROTOCOL.md` v1.0.2，与 Desktop / Android / iOS 并行）
- **目标与背景**：用户明确要求全端升级版本号为 **`1.0.2`** 并新增 macOS 与 iOS 端。需将 `AdGod Home` 全量升级至 `1.0.2`，扩展 WebDAV 列表/保留策略兼容 `macos` / `ios` 来源备份，并让「一键导入到 AdGod 客户端」兼容 `macos` / `ios` 目标提示与二维码说明。
- **明确改动范围**（仅限 `home/` 与 `docs/sync/reports/home.md`；零新增外部 crate，离线 `--offline` 编译）：
  1. **版本号升级至 `1.0.2`**：
     - `home/Cargo.toml`：`version = "1.0.2"`（同步刷新 `home/Cargo.lock` 中 `adgod-home` 包版本）；
     - `home/openwrt/Makefile`：`PKG_VERSION:=1.0.2`（保持 Unix LF 与 TAB）；
     - `home/docker/docker-compose.yml`、`home/docker/README.md`、`home/openwrt/README.md`、`home/README.md`：更新镜像/包示例版本号为 `1.0.2`（保持 Unix LF）。
  2. **五端 WebDAV `sourceApp` 兼容（对齐 `PROTOCOL.md` §10.2）**：
     - `home/src/storage/webdav.rs`：扩展备份文件名校验正则支持 `desktop|macos|android|ios|home`，保留清理仍严格仅删 `"home"` 旧备份，绝不误删 `desktop`/`macos`/`android`/`ios`；新增单测验证。
     - `home/web/src/pages/settings.ts` & `home/web/src/i18n.ts`：云端备份列表来源徽章优雅支持 `macos` / `ios`。
  3. **一键导入 `macos`/`ios` 适配（对齐 `PROTOCOL.md` §6.3）**：
     - `home/src/web/client_import.rs`：`target` 白名单扩展支持 `"desktop" | "macos" | "android" | "ios"`（如 `macos` 默认建议 `clientId = "macos-mac"`、`ios` 默认建议 `clientId = "ios-iphone"`，与 `android` 一样对 `ios` 校验局域网非回环地址提示）；新增单测验证。
     - `home/web/src/pages/settings.ts` & `home/web/src/i18n.ts`：一键导入卡片标题/说明同步涵盖 `Desktop (Windows / macOS)` 与 `Mobile (Android / iOS)` 扫码导入。
  4. **测试与重编**：
     - 重跑 `python e:\WorkSpace\AdGod\home\web\build.py`（零外部 CDN）；
     - 运行 `cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --lib --release -j 1`、`--test integration_e2e --release -j 1`、`cargo check --offline --no-default-features --release -j 1`、`cargo build --offline --release -j 1`；
     - 验证实机单二进制 `/api/v1/info` 返回 `version == "1.0.2"`（绕过 `127.0.0.1:7890` 系统代理并清理临时目录/进程）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§6.3、§10.2、§11。
- **验收标准**：全部单测、E2E、OpenWrt 裁剪与 `1.0.2` 冒烟校验全绿，在 `docs/sync/reports/home.md` 顶部写入 `[T-20270101-05]` 回执（含新 `adgod-home.exe` 路径/字节数/SHA-256）并回报总控。
- **构建与版本要求**：版本升级至 **`1.0.2`**；更新 `home/web/dist/*` 与 `home/target/release/adgod-home.exe`。

## [T-20270101-02] 完善 Home 端 Docker / OpenWrt 一体部署配置（Dockerfile、Compose、Makefile 与 README）
- **状态**：VERIFIED（2027-01-01 总控验收通过：11/11 文件严格 LF 零 CR、Makefile TAB 保留、版本冻结 `1.0.1`）
- **优先级**：P1
- **前置依赖**：无
- **目标与背景**：为便于打包 `adgod-home_1.0.1_openwrt-docker.tar.gz` 一体部署包及后续 GitHub Actions 自动构建 `linux/amd64` + `linux/arm64` Docker 镜像与 OpenWrt 二进制，需修复 `home/docker/` 与 `home/openwrt/` 中的几处小缺口，使解压后可直接 `docker compose up -d --build` 并锁死 `Cargo.lock` 依赖。
- **明确改动范围**（仅限 `home/` 部署配置与 `docs/sync/reports/home.md`，不改任何 Rust/TS 业务源码，不改版本号 `1.0.1`，无需重编 `adgod-home.exe`）：
  1. `home/docker/Dockerfile`：`COPY Cargo.toml Cargo.lock build.rs ./`，构建命令追加 `--locked` 确保严格复现锁文件依赖；其余多阶段逻辑（Stage 1 `alpine` + `python3` + `esbuild` → Stage 2 `rust:alpine` 静态 musl → Stage 3 `alpine:3.21` 极简镜像）保持兼容 `amd64`/`arm64`。
  2. 新建 `home/.dockerignore`：排除 `target/`、`data/`、`docker/conf/`、`docker/work/`、`*.db*`、`*.log`、`web/dist/`（容器内 Stage 1 自动干净构建，避免 Windows 宿主缓存污染上下文）。
  3. `home/docker/docker-compose.yml`：将镜像标签设为 `adgod/adgod-home:1.0.1`，取消注释并启用 `build: { context: .., dockerfile: docker/Dockerfile }`，确保解压即支持 `docker compose up -d --build`（同时保留 Bridge 端口映射注释示例与预编译镜像 `docker load` 后直接 `docker compose up -d --no-build` 提示）。
  4. `home/openwrt/Makefile`：`URL` 修正为 `https://github.com/IHaveForgetten/AdGod`；`Build/Prepare` 增加复制 `../Cargo.lock` 并对 `cargo build` 增加 `--locked`。
  5. 新建 `home/README.md`（中文速查指南，严格品牌名 `AdGod Home`）：涵盖 ① OpenWrt Docker 一键本地构建启动与 `setup-dnsmasq.sh` 串联防 `:53` 冲突；② 使用预编译 `docker-image-*.tar.gz` 执行 `docker load -i` 快速启动（免路由器编译）；③ NAS（群晖/威联通/飞牛/Unraid）Docker Compose 部署；④ OpenWrt 原生 `.ipk` 编译与 `procd` 启停。
  6. 校验 `home/docker/*`、`home/.dockerignore`、`home/openwrt/**`、`home/web/build.py` 全部为 **Unix LF (`\n`)、零 `\r`**。
- **跨端契约对齐**：无契约变更；版本号冻结 `1.0.1`。
- **验收标准**：上述 5 处配置修改完成，LF 校验零 `\r`，`home/Cargo.toml` 版本保持 `1.0.1`，在 `docs/sync/reports/home.md` 顶部写入 `[T-20270101-02]` 回执并回报总控。
- **构建与版本要求**：无需重编二进制；**严禁修改版本号**（保持 `1.0.1`）。

## [T-20261231-09] Home 端新增 WebDAV 双向智能同步（`/control/webdav/sync`、墓碑合并、白名单只读落地与控制台 UI）
- **状态**：VERIFIED（2027-01-01 总控复核与返修终验通过：26 lib + 3 E2E + 11/11 实机冒烟 + OpenWrt `--no-default-features` 全绿、未勾选基线隔离补全、`adgod-home.exe` `19,509,248 B`，版本冻结 `1.0.1`）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §11，与 Desktop / Android 并行开发）
- **目标与背景**：在现有 §10 WebDAV 历史快照备份/恢复基础上，为 `AdGod Home` 新增**双向智能同步**能力：与 Desktop / Android 共享同一 WebDAV 目录中的 `adgod-sync-state[.adgod.enc].json`，对 DNS 过滤器/DNS 用户规则/可选 DNS 上游实现三方基线 + LWW-Element-Set 墓碑合并，对 `allowlist` 实现安全只读拉取落地（不污染 `user_rules` 且不篡改云端），对 HTTP 专有分区原样透传，并补齐 `/control/webdav/sync` 接口、定时与变更防抖后台调度及内嵌 Web 控制台 UI。
- **明确改动范围**（仅限 `home/` 与 `docs/sync/reports/home.md`；零新增外部 crate，离线 `--offline` 可编译）：
  1. **`home/src/config/models.rs`**：
     - 向后兼容扩展 `WebDavConfig`，新增 `WebDavSyncScope`（`subscriptions: true`, `user_rules: true`, `allowlist: true`, `dns_filters: true`, `dns_user_rules: true`, `dns_upstreams: false`, `stealth: true`）与 `sync_enabled`, `sync_interval_minutes`（默认 `15`，范围 `5..=1440`）, `sync_device_id`, `sync_scope`, `last_sync_at`, `last_sync_status`, `last_sync_error`, `last_sync_revision`, `last_sync_etag`（全部 `#[serde(default)]` + `camelCase`）。
     - 在 `FilteringConfig` 新增 `#[serde(default)] pub synced_allowlist: Vec<String>`（专用于存放从云端 `allowlist` 只读拉取的放行域名，不混入 `user_rules`）；在过滤引擎编译时（`home/src/filter/` 或 `filter_store.compile_into`）将 `synced_allowlist` 中有效域名编译为 `@@||<domain>^` 放行规则。
  2. **`home/src/storage/webdav.rs`（或拆分 `home/src/storage/webdav_sync.rs`）**：
     - 实现 §11.2–§11.6 完整同步引擎（复用现有 `ring` 加密信封、`MKCOL`/局域网 `no_proxy()`/公网 `dns.upstream_proxy`/自签 TLS 与 16 MB 下载上限）：
       - 远程文件 `adgod-sync-state.json` / `adgod-sync-state.adgod.enc.json`（严格执行加密防分叉、缺密返回 `needsPassword: true`、明文迁加密成功后再删旧明文）。
       - 本地私有基线文件 `<data_dir>/webdav_sync_baseline.json`（含 `remoteFingerprint` 切换检测，不写入备份/YAML 导出）。
       - 严格遵循 §11.5 Home 能力矩阵：`dnsFilters`（`filtering.filters`）、`dnsUserRules`（`filtering.user_rules`）、`dnsUpstreams`（`dns.upstream_dns`，默认关）双向三方差分 + LWW 墓碑合并与 90 天墓碑 GC；`allowlist`（勾选且 `!inverted` 时）只读拉取更新 `filtering.synced_allowlist` 且**上传时原样透传云端 `sections.allowlist` 不修改/不生墓碑**；`subscriptions`、`userRules`、`stealth` **原样透传云端不修改**；首次同步防复活规则、内置过滤器墓碑降级保护、无差异跳过 `PUT`、`ETag`/`If-Match` `412` 重拉重并重试 1 次（`501` 降级无条件 `PUT` 一次）。
       - 严禁覆盖 `webdav`/`auth`/`tls`/`http`/`initialized`/`clients`/`rewrites`/`blocked_services`；远端拉取变更落地后立即持久化并调用 `filter_store.compile_into` 与 `pipeline.reload_from_config()` 热重载过滤与 DNS 引擎。
  3. **`home/src/web/api_control.rs`、`home/src/web/mod.rs`、`home/src/lib.rs`**：
     - 扩展 `GET/POST /control/webdav/config`（脱敏视图 `WebDavConfigView` 与更新结构 `WebDavConfigUpdate` 纳入全部 `sync*` 字段；`export_full_backup` 继续抹除密码与 `sync_device_id`）。
     - 新增管理员鉴权接口：`POST /control/webdav/sync`（请求 `{ encryptionPassword?: string }`，返回 `WebDavSyncResult`，缺密/错密返回 `needsPassword: true`）与 `POST /control/webdav/sync/reset`（清空本地基线与同步游标，不动远端）。
     - 在 `AppState` 新增轻量 `sync_dirty_at` 变更标记：当管理接口修改 `filtering.filters` / `filtering.user_rules` / `dns.upstream_dns` 且 `webdav.enabled && webdav.sync_enabled` 时打标；在 `spawn_background_tasks` 复用 `state.webdav_lock` 同时驱动周期同步（`sync_interval_minutes`，普通错误退避 5min / 缺密 15min）与本地变更 `10–15s` 防抖自动同步。
  4. **内嵌 Web 控制台**（`home/web/src/pages/settings.ts`、`home/web/src/i18n.ts`、`home/web/src/styles/main.css`）：
     - 在设置页现有 WebDAV 卡片内新增 **WebDAV 双向云同步** 区块（严格品牌名 `AdGod Home`、主色 `#67B279`、中英双语、深浅色、零外部 CDN）：
       - 同步状态条（上次同步时间、状态、修订号 `#N`、错误提示）；
       - 「启用自动双向同步」开关与「同步间隔（分钟 `5–1440`）」；
       - 「同步内容范围」复选区：清晰可勾选 `DNS 过滤列表`、`DNS 自定义规则`、`站点白名单（只读生效）`、`DNS 上游服务器（默认关闭，防与客户端形成环路）`，并以浅色提示说明 `HTTP 订阅 / 页面规则 / 隐身模式` 将在云端原样保留供 Desktop / Android 使用；
       - 「立即同步」按钮（缺密时弹原生 `<dialog>` 输密码重试）与「重置本地基线」按钮（原生 `<dialog>` 二次确认）。
  5. **测试**：新增单测（§11 合并、首次防复活、墓碑删除/重加/GC、Home 透传不损 Desktop/Android HTTP 分区、`allowlist` 只读编译放行不混 `user_rules`、`ETag` `412` 重试）及 `home/tests/integration_e2e.rs` 本地回环 mock WebDAV 双向同步端到端测试。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4、§10 与 §11。
- **验收标准**：
  1. `python e:\WorkSpace\AdGod\home\web\build.py` 成功且零外部 CDN 引用。
  2. `cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --lib --release -j 1` 与 `--test integration_e2e --release -j 1` 全绿；`cargo check --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --no-default-features --release -j 1` 零错误。
  3. 重编 `home/target/release/adgod-home.exe` 并绕过系统代理 `127.0.0.1:7890` 做单二进制冒烟测试（验证 `/control/webdav/sync`、`sync/reset`、热重载与内嵌 UI），清理临时目录与进程。
  4. 在 `docs/sync/reports/home.md` 顶部写入 `[T-20261231-09]` 回执并回报总控。
- **构建与版本要求**：构建更新 `home/web/dist/*` 与 `home/target/release/adgod-home.exe`；**严禁修改版本号**（冻结 `1.0.1`）。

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
