# AdGod Home 回执报告（Reports — Home）

> **独占写入方**：Home（NAS / Docker / OpenWrt，`home/`）
> **派单来源**：总控主对话 → `docs/sync/tasks/home.md`
> **回执规则**：每次完成任务后在本文件**顶部**按 `Task ID` 插入最新回执，不再写入 `MESSAGES.md`。

---

## [2027-01-01 17:12] Task ID: T-20270101-05 (CI 热修复) | 状态: DONE

- **问题根因**：GitHub Actions Run `53077010328` 中 `home/docker/Dockerfile` 全局设置 `ENV RUSTFLAGS="-C target-feature=+crt-static"` 且未传 `--target`，导致 Cargo 对宿主 proc-macro（`asn1-rs-derive v0.5.1`）应用 `+crt-static` 失败。
- **改动文件**：仅修改 `home/docker/Dockerfile`（不改 Rust 源码与版本号 `1.0.2`，未重编 `adgod-home.exe`）：
  - 移除全局 `ENV RUSTFLAGS`，改为目标级 `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS` 与 `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS` 仅对目标二进制启用 `+crt-static`。
  - `RUN` 步骤通过 `TARGET="$(rustc -vV | sed -n 's/^host: //p')"` 显式向 `cargo build` 传递 `--target "$TARGET"`，并复制 `target/${TARGET}/release/adgod-home` 至 `/tmp/adgod-home`。
  - Stage 3 改为 `COPY --from=builder /tmp/adgod-home /usr/local/bin/adgod-home`。
- **校验**：`home/docker/Dockerfile` 确认严格 Unix LF（`CR=0`）。

---

## [2027-01-01 15:01] Task ID: T-20270101-05 | 状态: DONE

- **版本**：已按用户明确指令升级至 **`1.0.2`**（全量对齐 `PROTOCOL.md` v1.0.2 与五端规范；零新增外部 crate，`--offline --locked` 全绿）
- **任务目标**：将 `AdGod Home` 升级至 `1.0.2`，扩展 WebDAV 备份校验正则与来源徽章兼容 `desktop|macos|android|ios|home` 五端，并扩展一键导入支持 `macos`/`ios` 目标与移动端非回环校验提示。

### 改动文件清单（仅限 `home/` 与本回执）
- **版本号升级至 `1.0.2`**：
  - `home/Cargo.toml`：`version = "1.0.2"`。
  - `home/Cargo.lock`：`adgod-home` 包版本同步为 `1.0.2`（`--offline --locked` 严格校验通过）。
  - `home/openwrt/Makefile`：`PKG_VERSION:=1.0.2`（`CR=0`）。
  - `home/docker/docker-compose.yml`：镜像标签更新为 `adgod/adgod-home:1.0.2`（含 Bridge 注释示例，`CR=0`）。
  - `home/docker/README.md`、`home/openwrt/README.md`、`home/README.md`：镜像与 `.ipk` 示例同步更新为 `1.0.2`（全部 `CR=0`）。
- **五端 WebDAV `sourceApp` 兼容（`PROTOCOL.md` §10.2）**：
  - `home/src/storage/webdav.rs`：扩展 `backup_filename_regex()` 为 `^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$`（保留清理仍严格仅筛选 `source_app == "home"`）；补充 `macos` / `ios` 校验与保留清理单测断言（拒绝 `linux` 等未知端）。
- **一键导入 `macos` / `ios` 适配（`PROTOCOL.md` §6.3）**：
  - `home/src/web/client_import.rs`：`validate_target()` 扩展支持 `"desktop" | "macos" | "android" | "ios"`；新增 `default_client_id_for_target()`（`macos` → `macos-mac`、`ios` → `ios-iphone`、`desktop` → `desktop-win`、`android` → `android-phone`）与 `is_mobile_loopback_warning()`（对 `android` / `ios` 检测回环地址）；`registerClient` 支持 `AdGod for macOS` / `AdGod for iOS` 展示名与设备标签；新增单测 `supports_macos_and_ios_targets_defaults_and_mobile_loopback_check` 并更新非法 target 负向断言为 `"linux"`。
- **内嵌 Web 控制台 UI**：
  - `home/web/src/pages/settings.ts`：新增五端来源徽章格式化 `formatSourceAppLabel()` / `formatSourceAppBadgeClass()`（`Windows`/`macOS`/`Android`/`iOS`/`Home`）；一键导入卡片升级为 `Desktop (Windows / macOS)` 与 `Mobile (Android / iOS)` 平台下拉选择器（自动切换默认 `ClientID` 与协议降级提示，回环警告覆盖 `Android` 与 `iOS`，二维码与 `.adgod-home.json` 下载文件名随所选平台联动）。
  - `home/web/src/i18n.ts`、`home/web/src/styles/main.css`：同步中英双语文案（五端 WebDAV 说明、`Windows / macOS`、`Android / iOS` 扫码与回环提醒）及 `.badge-src-macos` / `.badge-src-ios` 徽章配色（严格品牌名 `AdGod Home`、主色 `#67B279`、深浅色、零外部 CDN）。

### 测试与构建输出摘要
- **Web 前端打包**：`python e:\WorkSpace\AdGod\home\web\build.py` → 退出码 **`0`**，总计 **`160,389 B`**（`app.js` `144,311 B`、`app.css` `15,230 B`、`favicon.svg` `406 B`、`index.html` `442 B`）；静态扫描确认**零外部 CDN 引用**。
- **Unix LF 行尾校验**：`.dockerignore`、`README.md`、`web/build.py`、`docker/*`、`openwrt/{Makefile,README.md}` 全部 **`CR=0`（`LF_OK`）**。
- **Rust 单元测试（离线 `--release -j 1`）**：`cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --lib --release -j 1` → **`27 passed; 0 failed`**（`0.90s`，含新增 `supports_macos_and_ios_targets_defaults_and_mobile_loopback_check` 及五端 WebDAV 正则/保留策略用例）。
- **Rust 端到端集成测试（离线 `--locked --release -j 1`）**：`cargo test --offline --locked --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --test integration_e2e --release -j 1` → **`3 passed; 0 failed`**（`1.29s`）。
- **OpenWrt 低闪存裁剪检查（离线 `--locked`）**：`cargo check --offline --locked --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --no-default-features --release -j 1` → 退出码 **`0`**（0 错误，仅既有 `rustls` 弃用提示）。
- **Release 单二进制（离线 `--locked`）**：
  - 路径：`home/target/release/adgod-home.exe`
  - 字节大小：**`19,513,856` bytes**
  - SHA-256：**`866D2C6D8674527A1D96B012918E47EF78161BBCF02C5F016C80AD070EFADE58`**
- **实机单二进制冒烟测试**（临时目录 + 高端口，`ProxyHandler({})` 绕过系统代理 `127.0.0.1:7890`）：**`SMOKE_102_OK 6/6`**（`/api/v1/info` 返回 `version == "1.0.2"`、`/app.js` 含 macOS/iOS UI 且零 CDN、`/app.css` 含 `.badge-src-macos`/`.badge-src-ios` 与 `#67B279`、安装向导初始化、`POST /control/client-import-profile` 支持 `target=macos` 与 `target=ios` 并返回 `version == "1.0.2"`、默认 `macos-mac`/`ios-iphone` 及只读 Token）；测试后临时目录已清理，确认无残留 `adgod-home` 进程。

### 需要主对话裁决或转发给其他端的跨端问题
- **无阻塞与契约冲突**：`AdGod Home` 已全量升级至 `1.0.2` 并完整兼容五端 WebDAV `sourceApp` 及 `desktop`/`macos`/`android`/`ios` 一键导入契约；可供 CI 构建 `linux/amd64` + `linux/arm64` 镜像、OpenWrt `.ipk` 及发布 `1.0.2`。

---

## [2027-01-01 10:33] Task ID: T-20270101-02 | 状态: DONE

- **版本**：`1.0.1`（严格冻结，未修改 `home/Cargo.toml` 版本号；未改动任何 Rust/TS 业务源码，未重编二进制）
- **任务目标**：完善 `home/` 下 Docker / OpenWrt 一体部署配置（锁定 `Cargo.lock` + `--locked`、新增 `.dockerignore`、启用 Compose 本地构建、修正 OpenWrt `Makefile` 仓库 URL、更新 `home/README.md` 中文速查指南，并校验全量部署脚本严格 Unix LF）。

### 改动文件清单（仅限 `home/` 部署配置与本回执）
- 修改 `home/docker/Dockerfile`（`1,663 B`，`CR=0`）：`COPY Cargo.toml Cargo.lock build.rs ./`；两个 `cargo build` 分支均追加 `--locked`；保留三阶段 `alpine:3.21` + `rust:alpine` 静态 musl `amd64`/`arm64` 构建流程。
- 新建 `home/.dockerignore`（`62 B`，`CR=0`）：排除 `target/`、`data/`、`docker/conf/`、`docker/work/`、`*.db*`、`*.log`、`web/dist/`。
- 修改 `home/docker/docker-compose.yml`（`1,617 B`，`CR=0`）：镜像标签设为 `adgod/adgod-home:1.0.1`（含底部 Bridge 注释示例），取消注释启用 `build: { context: .., dockerfile: docker/Dockerfile }`，并补充 `docker load -i` 后 `docker compose up -d --no-build` 提示。
- 修改 `home/openwrt/Makefile`（`2,074 B`，`CR=0`）：`URL` 修正为 `https://github.com/IHaveForgetten/AdGod`；`Build/Prepare` 增加复制 `../Cargo.lock`；`Build/Compile` 增加 `--locked`（recipe 行均保留前导 `\t`）。
- 更新 `home/README.md`（`5,842 B`，`CR=0`）：完善 `AdGod Home` v1.0.1 中文部署速查指南（覆盖 ① OpenWrt Docker 本地构建启动与 `setup-dnsmasq.sh` 串联防 `:53` 冲突；② 预编译镜像 `docker load -i` + `--no-build`；③ 群晖/威联通/飞牛/Unraid NAS Docker Compose；④ OpenWrt 原生 `.ipk` 编译与 `procd` 启停；同步补齐一键导入与 WebDAV 备份/双向智能同步特性说明及 CLI 参数）。

### 校验摘要
- **Unix LF（零 `\r`）全量检查**：`home/.dockerignore`、`home/README.md`、`home/web/build.py`、`home/docker/{Dockerfile,docker-compose.yml,README.md}`、`home/openwrt/{Makefile,README.md,files/adgod-home.config,files/adgod-home.init,scripts/setup-dnsmasq.sh}` 共 **11/11 文件全部 `CR=0`（`ALL_LF_OK`）**。
- **`home/openwrt/Makefile` 制表符检查**：`L40` 与 `L47` 均确认前导 `\t`（`tab=True`）。
- **版本检查**：`home/Cargo.toml` 确认 `version = "1.0.1"`。
- **构建**：按任务要求无需重编 `adgod-home.exe`（既有 `19,509,248 B` 产物保持有效）。

### 需要主对话裁决或转发给其他端的跨端问题
- 无阻塞与契约变更；已满足 `adgod-home_1.0.1_openwrt-docker.tar.gz` 打包及 GitHub Actions 多架构构建条件。

---

## [2027-01-01 00:51] Task ID: T-20261231-09 | 状态: DONE（含验收复核返修）

- **版本**：`1.0.1`（严格冻结，未修改 `home/Cargo.toml` 版本号；零新增外部 crate，`--offline` 全程通过）
- **复核返修说明**：修复 `home/src/storage/webdav_sync.rs` 中未勾选分区被透传写入本地基线导致的先关后开误删隐患（双重防护）：
  1. `SyncBaselineFile` 新增 `#[serde(default)] pub synced_scope: Option<WebDavSyncScope>`；`save_baseline()` 持久化 `synced_scope` 的同时清空 `!scope.dns_filters` / `!scope.dns_user_rules` / `!scope.dns_upstreams` 对应基线条目。
  2. `compute_sync_merge()` 新增 `baseline_scope: Option<&WebDavSyncScope>`，仅当上次基线中对应分区已启用时才信任其基线（`false` 或旧基线 `None` 一律视作首次同步防复活合并，绝不误生墓碑）。
  3. 新增回归单测 `enabling_previously_disabled_section_pulls_without_tombstoning_remote`（覆盖 `save_baseline`/`load_baseline` 磁盘落盘校验 + 即使传入未清理基线结构仍不误生墓碑的双重断言）。
- **任务目标**：在 §10 WebDAV 历史快照备份/恢复基础上，为 `AdGod Home` 新增完整 **WebDAV 双向智能同步**（严格对齐 `PROTOCOL.md` §11）：独立共享同步文件 `adgod-sync-state[.adgod.enc].json`、三方基线 + LWW-Element-Set 墓碑合并、白名单只读落地与 HTTP 分区原样透传、`/control/webdav/sync` 与 `/control/webdav/sync/reset` 接口、`ETag`/`If-Match` `412` 乐观并发重试、周期 + `12s` 变更防抖后台调度及内嵌 Web 控制台 UI。

### 改动文件清单（仅限 `home/` 与本回执）
- **配置模型与过滤编译**：
  - 修改 `home/src/config/models.rs`：向后兼容新增 `WebDavSyncScope`（`dnsUpstreams` 默认 `false`）及 `WebDavConfig` 的 `syncEnabled`/`syncIntervalMinutes`（默认 `15`，范围 `5..=1440`）/`syncDeviceId`/`syncScope`/`lastSyncAt`/`lastSyncStatus`/`lastSyncError`/`lastSyncRevision`/`lastSyncEtag`（`#[serde(default, rename_all = "camelCase")]`）；在 `FilteringConfig` 新增 `#[serde(default)] pub synced_allowlist: Vec<String>`。
  - 修改 `home/src/storage/filter_store.rs`：暴露 `work_dir()`，新增 `normalize_allowlist_domain()`，在 `compile_into()` 中将 `filtering.synced_allowlist` 编译为 `@@||<domain>^`（list ID `"synced-allowlist"`），不污染 `user_rules` 且优先覆盖普通拦截规则。
- **WebDAV 智能同步引擎与共享辅助复用**：
  - 修改 `home/src/storage/webdav.rs`：开放 `pub(crate)` 共享 HTTP/URL/鉴权/目录创建/错误处理函数，新增 `join_named_file_url()`（不放宽 §10 `BACKUP_FILE_REGEX`），扩展 `WebDavConfigView`/`WebDavConfigUpdate`/`merge_config_update()` 纳入全部 `sync*` 字段与 `5..=1440` 区间校验。
  - 新建 `home/src/storage/webdav_sync.rs`（导出于 `home/src/storage/mod.rs`）：
    - 共享同步文件 `adgod-sync-state.json` / `adgod-sync-state.adgod.enc.json`（与 §10 快照列表和保留清理完全隔离，复用 `ring` `PBKDF2-HMAC-SHA256` + `AES-256-GCM` 信封、16 MB 下载上限、局域网 `no_proxy()` 与公网 `dns.upstream_proxy`）。
    - 本地私有基线 `<work_dir>/webdav_sync_baseline.json`（原子写入，含 `remoteFingerprint` 切换检测）。
    - 完整实现 §11.3–§11.5：定宽毫秒 UTC 时间戳、三端一致 `canonicalKey`、首次同步防复活（`1970-01-01T00:00:01.000Z` 哨兵）、LWW 墓碑合并与 90 天 GC（仅对本端可写且勾选分区做 GC）、内置过滤器墓碑降级保护（`enabled = false` 且下次不复活）、`dnsFilters`/`dnsUserRules`/`dnsUpstreams` 双向合并、`allowlist`（勾选且 `!inverted`）只读落地至 `synced_allowlist` 且上传原样透传云端、`subscriptions`/`userRules`/`stealth` 原样透传云端、无差异跳过 `PUT`、热重载过滤与 DNS 引擎。
    - 加密探测与防分叉（无密码遇远端加密文件返回 `needsPassword: true` 严禁明文分叉；明文迁加密仅在加密 `PUT` 成功后删旧明文）；`ETag`/`If-Match` 遇 `412` 自动重拉重并重试 1 次（`501` 降级无条件 `PUT` 一次）；严禁覆盖 `webdav`/`auth`/`tls`/`http`/`initialized`/`clients`/`rewrites`/`blocked_services`。
    - 含 4 组新单测（首次防复活与 HTTP 透传/白名单隔离、墓碑删除/重加/90 天 GC/无差异跳过 `PUT`/内置过滤器降级防复活、反选白名单不落地与 `dnsUpstreams` 作用域开关、先关后开分区安全拉取不误生墓碑回归）。
- **API 路由、变更防抖与后台调度**：
  - 修改 `home/src/web/mod.rs`：`AppState` 新增 `sync_dirty_ms` 与 `mark_sync_dirty()`，注册 `POST /control/webdav/sync` 与 `POST /control/webdav/sync/reset`。
  - 修改 `home/src/web/api_control.rs`：新增管理员鉴权处理器 `webdav_sync_now`（缺密/错密返回 `needsPassword: true`）与 `webdav_sync_reset`（仅清本地基线与游标）；在 `export_full_backup` 额外抹除 `sync_device_id` 与 `last_sync_etag`；在过滤列表、用户规则与上游 DNS 修改后触发 `state.mark_sync_dirty()`。
  - 修改 `home/src/web/api_v1.rs`：在 `import_config` 成功后触发 `state.mark_sync_dirty()`。
  - 修改 `home/src/lib.rs`：初始化 `sync_dirty_ms`，在 `spawn_background_tasks` 新增 2s 轮询周期 + `12s` 尾沿防抖自动同步循环（与快照备份共用 `state.webdav_lock`；普通错误退避 5 分钟，缺密/错密退避 15 分钟）。
- **内嵌 Web 控制台 UI**：
  - 修改 `home/web/src/pages/settings.ts`、`home/web/src/i18n.ts`、`home/web/src/styles/main.css`：在设置页 WebDAV 卡片内新增 **WebDAV 双向云同步** 区块（`AdGod Home`、`#67B279`、中英双语、深浅色、零外部 CDN），含同步状态条（上次时间、状态、修订号 `#N`、错误详情）、自动同步开关与间隔输入、`dnsFilters`/`dnsUserRules`/`allowlist`（只读生效）/`dnsUpstreams`（默认关闭）范围勾选、HTTP 透传与隔离说明、「立即同步」（缺密弹原生 `<dialog>` 输密重试）与「重置本地基线」（原生 `<dialog>` 二次确认）。
- **端到端测试**：
  - 修改 `home/tests/integration_e2e.rs`：升级 mock WebDAV 支持 `ETag`/`If-Match` 与一次性 `412` 注入，新增 `webdav_smart_sync_end_to_end` 全链路测试（鉴权 `401`/`403`、间隔校验、首次同步防复活/白名单只读覆写实时 `check_host`/HTTP 分区透传/快照列表隔离/YAML 脱敏 `syncDeviceId`、无差异跳过 `PUT`、`412` 并发重试双方规则合并、明文迁加密删旧明文、防分叉 `needsPassword: true` 与一次性密码重试、`sync/reset` 保留远端文件）。

### 测试与构建输出摘要
- **Web 前端打包**：`python e:\WorkSpace\AdGod\home\web\build.py` → 退出码 **`0`**，总计 **`158,170 B`**（`app.js` `142,274 B`、`app.css` `15,048 B`、`favicon.svg` `406 B`、`index.html` `442 B`）；静态扫描确认**零外部 CDN 引用**。
- **Rust 单元测试（离线 `--release -j 1`）**：`cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --lib --release -j 1` → **`26 passed; 0 failed`**（`0.94s`，含新增 4 项 `storage::webdav_sync::tests::*`）。
- **Rust 端到端集成测试（离线 `--release -j 1`）**：`cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --test integration_e2e --release -j 1` → **`3 passed; 0 failed`**（`1.30s`，含 `end_to_end_wizard_login_dns_doh_dot_and_v1_api`、`webdav_backup_restore_end_to_end`、`webdav_smart_sync_end_to_end`）。
- **OpenWrt 低闪存裁剪检查**：`cargo check --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --no-default-features --release -j 1` → 退出码 **`0`**（0 错误，仅既有 `rustls` 弃用提示）。
- **Release 单二进制**：
  - 路径：`home/target/release/adgod-home.exe`
  - 字节大小：**`19,509,248` bytes**
  - SHA-256：**`ED18B62976482D61D9051BA1FD9DF2425D8643CF097AC3B1E4A2CCFA3697767F`**
- **实机单二进制冒烟测试**（临时目录 + 高端口 + 内嵌 mock WebDAV，`ProxyHandler({})` 绕过系统代理 `127.0.0.1:7890`；返修仅涉及 `webdav_sync.rs` 基线作用域防护且无 API/UI 变更）：**`SYNC_SMOKE_OK 11/11`**（前端 UI 路由与零 CDN、CSS `#67B279`、安装向导与 `/api/v1/info` `1.0.1`、两新端点 `401`、`dnsUpstreams` 默认 `false`、首同步合并 rev `#3`、实时 `check_host` 验证 `synced-allowlist` 覆盖与同步规则生效、快照列表隔离与无差异跳过 `PUT`、明文迁加密删旧明文、防分叉 `needsPassword: true` 与一次性密码重试、`sync/reset` 清本地基线保留远端）；测试后临时目录已清理，确认无残留 `adgod-home` 进程。

### 需要主对话裁决或转发给其他端的跨端问题
- **无阻塞与契约冲突**：`adgod-sync-state[.adgod.enc].json`、规范键、`EPOCH_SENTINEL`、LWW 墓碑 GC、`ETag`/`If-Match` `412` 重试与 Home 能力矩阵已严格对齐 `PROTOCOL.md` §11，可与 Desktop / Android 并行进行三端同目录互通联调。
- **实现说明**：为避免 Home 端把自身仅存 `endpoint` 字符串的 `dns.upstream_dns` 覆写掉 Desktop/Android 的上游 `id`/`name`/`bootstrapIp` 元数据，未变化的上游条目在增量生成时沿用基线值；若远端对 `builtin://` 过滤器生成墓碑，Home 降级为 `enabled = false` 并在后续同步保持墓碑状态直到用户手动重新启用。

---

## [2026-12-31 22:47] Task ID: T-20261227-07 | 状态: DONE

- **版本**：`1.0.1`（严格冻结，未修改 `home/Cargo.toml` 版本号）
- **任务目标**：为 `AdGod Home` 新增完整 WebDAV 云端备份与恢复能力（`/control/webdav/*` 7 个管理员鉴权接口、`ring` 端到端加密信封、后台定时自动备份、同端保留清理、局域网直连/公网上游代理、自签 TLS 与内嵌 Web 控制台 UI），严格对齐 `PROTOCOL.md` §4 与 §10。

### 改动文件清单（仅限 `home/` 与本回执）
- **依赖与配置模型**：
  - 修改 `home/Cargo.toml`：直接声明锁文件已缓存的 `ring = "0.17"`（`--offline` 校验通过，零新拉 crate；版本保持 `1.0.1`）。
  - 修改 `home/src/config/models.rs`：向后兼容新增 `WebDavConfig`（`#[serde(default, rename_all = "camelCase")]`，对齐 `PROTOCOL.md` §10.1），挂载于 `HomeConfig.webdav`。
- **WebDAV 存储、加解密与 XML 解析引擎**：
  - 新建 `home/src/storage/webdav.rs`（导出于 `home/src/storage/mod.rs`）：
    - WebDAV 客户端：`PROPFIND`（`Depth: 1`）、递归 `MKCOL`、`PUT`、`GET`、`DELETE`、Basic Auth；局域网/回环地址强制 `no_proxy()` 直连，公网地址按需走 `dns.upstream_proxy`；仅在 `allowInsecureTls == true` 时启用 `danger_accept_invalid_certs(true)`。
    - 多命名空间/大小写无关 XML 解析器（忽略 `404` `propstat`、跳过集合目录与自身 `href`、支持完整 URL `href` 与 CDATA/实体解转义），对末段路径执行百分号解码后经严格正则与路径穿越检查（拒绝 `/`、`\`、`..`、`\0` 及 `%2f`/`%5c`/`%2e%2e`）。
    - 基于 `ring` 实现 `PBKDF2-HMAC-SHA256`（UTF-8 密码、16B 随机 `salt`、`200000` 迭代，解密校验 `10_000..=2_000_000`）+ `AES-256-GCM`（12B 随机 `nonce`、AAD `"adgod-backup-v1"`、密文+16B tag 标准 Base64）信封加解密（`spawn_blocking` 执行，密钥用后清零）。
    - 严格对齐 §10.2 文件命名（`adgod-backup-home-<YYYYMMDD-HHMMSS>[.adgod.enc].json`）与跨端倒序排列；`maxRemoteBackups > 0` 时仅清理旧的 `home` 备份并保护刚上传文件（绝不误删 `desktop`/`android`）。
    - 凭据与配置隔离：载荷复用 `export_portable_v1`（绝不含 `webdav`/`auth`/`tls` 私钥）；恢复时严格保留本端 `webdav`、`auth`、`tls`、`http`、`initialized`，并立即调用 `filter_store.compile_into` 与 `pipeline.reload_from_config()` 热重载过滤与 DNS 引擎；下载限制上限 `16 MB`。
    - 含 5 组单元测试（加密往返/缺密码/错密码/篡改/迭代越界、XML 多前缀/大小写/`404 propstat`/穿越拒绝、路径/URL/文件名校验、仅清 `home` 保留策略、局域网 `no_proxy` 识别）。
- **管理端路由、鉴权、凭据隔离与后台调度**：
  - 修改 `home/src/web/api_control.rs`：新增 7 个管理员鉴权接口（`GET/POST /control/webdav/config` 脱敏返回 `hasPassword`/`hasEncryptionPassword`，留空保留原密码，支持 `clearPassword`/`clearEncryptionPassword`；`POST /control/webdav/test` 支持未保存表单草稿且兼容空体；`POST /control/webdav/backup`；`GET /control/webdav/list`；`POST /control/webdav/restore` 缺密码/解密失败返回 `needsPassword: true`；`POST /control/webdav/delete`）；同步在 `export_full_backup` 抹除 `webdav.password` / `webdav.encryption_password`，在 `restore_full_backup` 保留本端 `webdav`。
  - 修改 `home/src/web/mod.rs`：在 `AppState` 新增 `webdav_lock` 并注册 `/control/webdav/*` 全部路由。
  - 修改 `home/src/lib.rs`：初始化 `webdav_lock`，在 `spawn_background_tasks` 新增 60s 周期的防重入 WebDAV 定时自动备份循环（失败后 15 分钟退避重试，回写 `lastBackupAt`/`lastBackupStatus`/`lastBackupError`）。
- **内嵌 Web 控制台 UI**：
  - 修改 `home/web/src/pages/settings.ts`、`home/web/src/i18n.ts`、`home/web/src/styles/main.css`：在设置页备份区域新增完整 **WebDAV 云端备份与恢复** 卡片（严格品牌名 `AdGod Home`、主强调色 `#67B279`、中英双语、深浅色、零外部 CDN）：状态条、密码占位保留与显式清除开关、测试连接（直接测当前表单）、立即备份、刷新列表、多端备份表（来源端徽章 `home`/`desktop`/`android`、加密徽章、大小、时间）、恢复/删除原生 `<dialog>` 二次确认弹窗与加密密码输入/错密重试提示。
- **端到端测试**：
  - 修改 `home/tests/integration_e2e.rs`：新增 `webdav_backup_restore_end_to_end` 本地回环 mock WebDAV 全链路测试（7 端点未鉴权 `401`、只读 Token `403`、`remoteDir`/文件名穿越拒绝、配置脱敏与留空保留、YAML 导出脱敏、连接测试错密失败与草稿成功、递归 `MKCOL` 明文/加密备份、保留清理仅删旧 `home` 不误删 `desktop`/`android`、多端列表、恢复加密文件缺密/错密/正密与保留管理员密码/WebDAV 凭据/`http`/`initialized` 并立即热重载过滤引擎、删除验证）。

### 测试与构建输出摘要
- **Web 前端打包**：`python e:\WorkSpace\AdGod\home\web\build.py` → 退出码 `0`，总计 **`145,640 B`**（`app.js` `130,217 B`、`app.css` `14,575 B`、`favicon.svg` `406 B`、`index.html` `442 B`）；静态扫描确认**零外部 CDN 引用**（`cdn.`/`googleapis`/`unpkg`/`jsdelivr`/`cdnjs` 零命中）。
- **Rust 单元测试（离线 `--release -j 1`）**：`cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --lib --release -j 1` → **`22 passed; 0 failed`**（`0.93s`，含新增 5 项 `storage::webdav::tests::*`）。
- **Rust 端到端集成测试（离线 `--release -j 1`）**：`cargo test --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --test integration_e2e --release -j 1` → **`2 passed; 0 failed`**（`1.72s`，含 `end_to_end_wizard_login_dns_doh_dot_and_v1_api` 与 `webdav_backup_restore_end_to_end`）。
- **OpenWrt 低闪存裁剪检查**：`cargo check --offline --manifest-path e:\WorkSpace\AdGod\home\Cargo.toml --no-default-features --release -j 1` → 退出码 **`0`**（0 错误，仅既有 `rustls` `ring` 弃用提示）。
- **Release 单二进制**：
  - 路径：`home/target/release/adgod-home.exe`
  - 字节大小：**`18,667,520` bytes**
  - SHA-256：**`D6AD27D7B41837B60129D97C99662FA2239738A3800D50AD83952AA52693D308`**
- **实机单二进制冒烟测试**（临时目录 + 随机高端口 + 内嵌 mock WebDAV，`ProxyHandler({})` 绕过系统代理 `127.0.0.1:7890`）：**`12/12` 项全通过**（`/` 品牌 HTML、`/app.js` WebDAV UI 与零 CDN、`/app.css` 样式与 `#67B279`、安装向导初始化、`/api/v1/info` `version=1.0.1`、`/control/webdav/config` `401` 拦截、配置保存脱敏、`test` 草稿探测、`backup` 加密信封与仅清 `home`、`list` 多端条目、`restore` 缺密 `needsPassword` 与正密恢复保留 WebDAV 凭据、`delete` 清理）；测试后已删除临时目录并确认无残留 `adgod-home` 进程。

### 需要主对话裁决或转发给其他端的跨端问题
- **无阻塞与契约冲突**：`/control/webdav/*` 接口、`WebDavConfig` 字段、`PBKDF2-HMAC-SHA256 + AES-256-GCM` 加密信封参数、命名规则与保留策略均严格对齐 `PROTOCOL.md` §4 & §10；三端可共享同一远程目录并做位级互通联调验证。

---

## [2026-12-27 13:05] Task ID: T-20261227-01 | 状态: DONE

- **版本**：`1.0.1`（未修改 `home/Cargo.toml` 版本号）
- **任务目标**：为 `AdGod Home` 增加一键导入 `AdGod` Desktop 与 `AdGod for Android` 能力（`adgod://home?...` 深度链接、零外部依赖离线 SVG 二维码与 `.adgod-home.json` 离线配置包），严格对齐 `PROTOCOL.md` §6.2 与 §6.3。

### 改动文件清单（仅限 `home/`）
- **后端**：
  - 新增 `home/src/web/client_import.rs`：实现 `POST /control/client-import-profile` 核心逻辑（严格输入校验、`adgod://home?v=1&...` 规范编码且 `doh` 不预拼 `clientId`、`udp` 规范为 `<host>:<port>`、`default host` 优先非回环 `tls.serverName` → 私网 IPv4 → 其他非回环 IPv4、`includeReadOnlyToken` 强制签发 `readOnly: true` Token、`registerClient` 幂等登记 `PersistentClient`、`is_tls_self_signed` 自签检测）及 4 组单元测试。
  - 修改 `home/src/web/mod.rs`：导出 `client_import` 模块并注册 `POST /control/client-import-profile`。
  - 修改 `home/src/web/api_control.rs`：新增管理员鉴权处理器 `client_import_profile`；在 `GET /control/status` 中增量追加 `tlsServerName` 与 `tlsSelfSigned`（保留全部既有字段兼容）。
  - 修改 `home/src/web/api_v1.rs`：为 `DnsAddressesInfo` 补充 `Clone` 与 `Deserialize`（`/api/v1/info` 响应 Schema 完全不变）。
- **离线二维码与内嵌 Web 控制台**：
  - 新建 `home/web/src/qr.ts`：纯 TypeScript ISO/IEC 18004 QR Code SVG 编码器（零外部 CDN/npm 依赖，Byte 模式，支持 Version 1–16、ECC L/M，可稳定编码 345B–543B `adgod://home?...` URI；采用紧凑 `<path>` 与 4 模块白边确保深/浅色主题均可扫）。
  - 修改 `home/web/src/pages/settings.ts`：将「设备接入指引」升级为 `#one-click-import`「一键导入到 AdGod 客户端」面板（主机下拉+手动输入、Android 回环地址警告、按 `/api/v1/info` 实时禁用未启用加密协议、Desktop/Android `ClientID` 校验、`registerClient`/`includeReadOnlyToken` 敏感警示与防重复签发/`syncConfig`/`allowInsecureTls` 开关、Desktop 与 Android 独立操作卡含实时离线 SVG 二维码、一键拉起、复制链接与下载 `.adgod-home.json`；保留 OpenWrt `setup-dnsmasq.sh` 命令行参考卡片）。
  - 修改 `home/web/src/pages/dashboard.ts`、`home/web/src/pages/clients.ts`、`home/web/src/main.ts`：增加「一键导入客户端 / Connect Clients」快捷按钮直达设置页一键导入区。
  - 修改 `home/web/src/i18n.ts`、`home/web/src/types.ts`、`home/web/src/styles/main.css`：补齐中英双语词条（严格品牌名 `AdGod Home` / `AdGod` / `AdGod for Android`）、`ServerStatus` 可选字段及面板/QR/警告样式。
- **测试**：
  - 修改 `home/tests/integration_e2e.rs`：补充 `POST /control/client-import-profile` 未鉴权 `401`、Desktop 无 Token 生成、Android 只读 Token 签发与权限校验（`GET /api/v1/stats` `200` / `POST /api/v1/config/import` `403`）、`registerClient` 幂等登记闭环。

### 测试与构建输出摘要
- **QR 编码数学校验**（`esbuild` + `node`）：覆盖 V1–V16（含 251B / 345B `adgod://home?...` 与 543B ECC-L），定位图形、时序图形、暗模块、双份 BCH(15,5) 格式信息零伴随式、V>=7 双份 BCH(18,6) 版本信息零伴随式全部通过。
- **Web 前端打包**：`python home/web/build.py` → 退出码 `0`，总计 **`124,289 B`**（`app.js` `109,603 B`、`app.css` `13,838 B`、`favicon.svg` `406 B`、`index.html` `442 B`）；静态扫描确认**零外部 CDN 引用**。
- **Rust 单元测试**：`cargo test --manifest-path home/Cargo.toml --lib --release -j 1` → **`17 passed; 0 failed`**（`1.45s`，含 `web::client_import::tests` 4 项新增用例）。
- **Rust 端到端集成测试**：`cargo test --manifest-path home/Cargo.toml --test integration_e2e --release -j 1` → **`1 passed; 0 failed`**（`0.70s`）。
- **OpenWrt 低闪存裁剪检查**：`cargo check --manifest-path home/Cargo.toml --no-default-features --release -j 1` → 通过（0 错误，仅 `rustls` `ring` 弃用提示）。
- **Release 单二进制**：`home/target/release/adgod-home.exe`（**`18,003,456 B`**，Windows x64）。
- **实机单二进制冒烟测试**（临时目录 + 高端口 `13098`/`15398`，`ProxyHandler({})` 绕过系统代理 `127.0.0.1:7890`）：**`9/9` 项全通过**（内嵌 `/app.js` 含新接口与深链、安装向导配置、`/api/v1/info` 向后兼容、`/control/status` 新增字段、`401` 鉴权拦截、Desktop `deepLink` 与 `.adgod-home.json`、Android 只读 Token 与客户端登记、Token 读写隔离 `200`/`403`、重复登记幂等仅 1 条）。

### 需要主对话裁决或转发给其他端的跨端问题
- **无阻塞与契约冲突**：`POST /control/client-import-profile`、`adgod://home?...`、`.adgod-home.json`、`GET /api/v1/info` 已与 `PROTOCOL.md` §6.2 & §6.3 完全对齐。
- **联调备忘（供 Desktop / Android 参考）**：
  - `POST /control/client-import-profile` 中 `clientRegistered` 表示请求完成后该 `clientId` 已在 `clients.persistent` 中登记（重复调用保持幂等、不创建重复条目，且返回 `true`）。
  - 当前 `home` 未变更 `/api/v1/info` 现有字段；若后续 Desktop / Android 希望免登录探测自签 TLS 状态，可由总控评估是否在 `/api/v1/info` 增加可选字段 `tlsSelfSigned`。

---

## [2026-12-27 00:10] Task ID: HOME-INIT | 状态: DONE

- **版本**：`1.0.1`（对齐主品牌与桌面端，未经要求不变更）
- **独占目录**：`home/`（Rust 独立 crate `adgod-home`，默认启用 `doq`，支持 `--no-default-features` 与 `openwrt` profile 低闪存裁剪）
- **协作文件现状**：已核对 `docs/sync/PROTOCOL.md`；`docs/sync/tasks/home.md` 暂未创建，当前已完成首版全量基线初始化并处于待派单状态。

### 已完成能力（阶段 0–4 基线）
1. **高性能多协议 DNS 内核**：UDP / TCP（默认 `53` 或 OpenWrt 共存 `5353`）、DoH（RFC 8484 GET/POST，支持 `/dns-query/{client_id}`）、DoT（TLS `853`）、可选 DoQ（QUIC `853`）。
2. **智能上游与缓存**：负载均衡（EWMA RTT）/ 并行竞速 / 最快 IP、`[/cn/]223.5.5.5` 域名分流、Bootstrap DNS、Fallback DNS、HTTP/SOCKS5 上游代理、乐观缓存 + ECS 分桶、每客户端速率限制与白名单豁免、拒绝 `ANY` 与禁用 IPv6。
3. **过滤、重写与家长控制**：完整 AdGuard DNS 规则语法（`||domain^`、`@@||domain^`、hosts、`/regex/`、`$important`/`$client`/`$dnstype`/`$dnsrewrite`/`$denyallow`）、精确与泛域名（`*.lan`）重写、浏览安全（内置 `starter_threats.txt`）、家长控制、安全搜索强制、33 个常见服务一键禁用、按 ClientID / IP / MAC（`/proc/net/arp`）/ CIDR 独立策略与 ACL。
4. **闪存友好存储与跨端契约**：SQLite WAL 内存聚合定时批量刷盘（5s 周期）+ 环形缓冲查询日志；统计接口严格对齐 `PROTOCOL.md` 第 5 节（`24h`/`7d`/`30d`/`all` 连续零填充时间线与硬性对账不变量）；完整移植 `company_db.rs` 与跨端配置互导 Schema v1（含可选 `home` 扩展节）。
5. **TLS、鉴权与跨端接口**：Argon2id 密码哈希、HttpOnly Cookie 会话、Basic Auth、Bearer API Token（只读/管理员作用域）、防爆破限流、一键生成局域网自签证书。
6. **内嵌 Web 管理控制台**：零外部 CDN 依赖（`esbuild.exe + Python` 打包嵌入单二进制），`#67B279` 强调色、`system`/`light`/`dark` 深浅色、`zh-CN`/`en-US` 双语；覆盖 5 步首次安装向导、登录、仪表盘（连续 SVG 时间线图与 KPI 趋势）、实时查询日志（一键屏蔽/放行）、过滤器/重写/禁用服务/规则测试器、DNS 设置（含 OpenWrt 分流模板与上游测速）、客户端、加密 (DoH/DoT/DoQ)、设置与设备接入指引。
7. **多平台部署工程**：`home/docker/` 多架构 `Dockerfile`（`linux/amd64` & `linux/arm64`）与 `docker-compose.yml`（Host 网络 + Bridge 映射示例）；`home/openwrt/` 标准 `.ipk` `Makefile`（`--no-default-features --profile openwrt`，已收紧拷贝范围排除 `target/`）、`procd` init.d 脚本、UCI 配置与 `setup-dnsmasq.sh` 一键串联/主接管/回滚脚本。

### 对外暴露的跨端契约（`PROTOCOL.md` §6.2）
- DNS：`udp://<host>:<dnsPort>`、`tcp://<host>:<dnsPort>`、`https://<host>:<httpsPort>/dns-query`（含 `/dns-query/{client_id}`）、`tls://<host>:<dotPort>`、`quic://<host>:<doqPort>`（可选）。
- `GET /api/v1/info`：默认对局域网私网 IP 免密只读（可通过 `lanInfoPublic` 关闭），返回 `{ name: "AdGod Home", version, initialized, protectionEnabled, dnsAddresses, authRequiredForStats, doqSupported }`。
- `GET /api/v1/stats?range=24h|7d|30d|all`：对齐 `StatisticsBundle`（含 `avgProcessingMs`、`clients`、`topQueriedDomains`、`topBlockedDomains`）；默认需 Cookie / Basic Auth / `Authorization: Bearer <apiToken>` 鉴权，可选 `lanStatsPublic` 放开局域网只读免密。
- `GET /api/v1/config/export` & `POST /api/v1/config/import`：兼容跨端 Schema v1（含可选 `home` 扩展节），需管理员或具备写权限的 Token。

### 已验证测试与构建产物
- **Web 前端打包**：`python home/web/build.py` → **`100,669 B`**（`app.js` `87,077 B`、`app.css` `12,744 B`、`favicon.svg` `406 B`、`index.html` `442 B`）。
- **Rust 单元测试**：`cargo test --manifest-path home/Cargo.toml --lib --release -j 1` → **`13 passed; 0 failed`**。
- **Rust 端到端集成测试**：`cargo test --manifest-path home/Cargo.toml --test integration_e2e --release -j 1` → **`1 passed; 0 failed`**（安装向导 → 配置 → 登录 → UDP/TCP/DoH/查询日志/`/api/v1/*`/自签 TLS）。
- **OpenWrt 低闪存裁剪检查**：`cargo check --manifest-path home/Cargo.toml --no-default-features --release -j 1` → 通过（0 错误）。
- **Release 单二进制**：`home/target/release/adgod-home.exe`（**`17,829,888 B`**，Windows x64）。
- **实机单二进制冒烟测试**（临时目录 + 高端口 `13099`/`15399`，`ProxyHandler({})` 绕过系统代理）：**`10/10` 项全通过**（内嵌 UI、`get_addresses`、`configure`、重写规则、UDP DNS、DoH `/dns-query/smoke-client`、查询日志、`/api/v1/info`、`/api/v1/stats` 鉴权与 24 桶对账、`/api/v1/config/export` Schema v1）。

### 环境备注与阻塞项
- **宿主机编译约束**：当前 Windows 主机剩余物理内存偏紧且 `rustc 1.100.0` 在 debug 模式下偶发 `0xc0000374` 堆异常，`home/Cargo.toml` 已为 `adgod-home` crate 设置 `[profile.release.package.adgod-home] opt-level = 2`，建议后续验证保持 `--release -j 1`。
- **宿主机缺失工具**：本机未安装 Docker / OpenWrt SDK，多架构 Docker 镜像与 `.ipk` 需在 Linux / NAS / CI 环境按 `home/docker/README.md` 与 `home/openwrt/README.md` 构建。
- **当前阻塞**：无（等待总控主对话在 `docs/sync/tasks/home.md` 派发下一步任务）。
