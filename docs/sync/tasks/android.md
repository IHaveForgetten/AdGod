# AdGod 任务单 — Android

- **归属端**：Android（`AdGod for Android` — Kotlin + Jetpack Compose Material 3 + 本地 `VpnService`）
- **独占可写目录**：`android/`
- **共享只读参考**：`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`、`src-tauri/src/telemetry/sqlite.rs`（严禁修改）
- **专属回执文件**：[reports/android.md](../reports/android.md)（已由 Android 子对话创建与维护，主对话只读）
- **调度子代理**：`adgod-android-worker`（独占 `android/**`, `docs/sync/reports/android.md`）
- **契约与看板**：[PROTOCOL.md](../PROTOCOL.md) ｜ [ROADMAP.md](../ROADMAP.md)

## 本端红线与构建提醒
1. **品牌与视觉**：严格使用 `AdGod` / `AdGod for Android`（`A`、`G` 大写），主色 `#67B279`。
2. **版本号**：本次已获用户明确指令升级至 `1.0.2`（`versionCode = 10002`，含 `MagiskCaModuleBuilder` 模块版本 `v1.0.2` / `10002`）。
3. **环境红线**：宿主机为 Windows PowerShell 5.1（严禁 `&&` / `||`）；严禁修改系统代理（`127.0.0.1:7890` / FlClash）；严禁触碰 `e:\WorkSpace\RustGuard`；严禁执行 `git checkout` / `git reset` / `git clean`。
4. **构建与测试提示**：保留 `android/gradle.properties` 中 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false` 配置，以规避当前 ZHAOXIN CPU 上 JDK 17 C2 JIT 崩溃。

## 回执格式约定
每完成或阻塞一项任务，请在 `docs/sync/reports/android.md` **顶部**按同一编号 `[T-YYYYMMDD-NN]` 写入：
- 状态：`DONE` / `BLOCKED` / `NEED_DECISION`
- 改动文件清单
- 测试与构建输出摘要（含产物路径与字节大小）
- 需要主对话裁决或转发给其他端的跨端问题

---

## 任务队列

<!-- 主对话在此行下方顶部追加新任务卡 -->

## [T-20270101-04] Android 端升级至 `1.0.2`（`versionCode = 10002`）并扩展 WebDAV 五端 `sourceApp` 兼容
- **状态**：VERIFIED（2027-01-01 总控验收通过：76/76 JVM 单测、APK `23,304,963 B`、`aapt2` `versionCode='10002' versionName='1.0.2'`、`HS_ERR_COUNT=0`）
- **优先级**：P1
- **前置依赖**：无（契约已更新至 `PROTOCOL.md` v1.0.2，与 Desktop / iOS / Home 并行）
- **目标与背景**：用户明确要求全端升级版本号为 **`1.0.2`** 并新增 macOS 与 iOS 端。需将 Android 端版本号升级为 `1.0.2`（`versionCode = 10002`），并同步扩展 WebDAV 备份/列表/UI 以识别 `macos` 与 `ios` 来源备份，确保五端同目录零冲突互通。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增外部依赖，保留 `android/gradle.properties`）：
  1. **版本号升级**：
     - `android/app/build.gradle.kts`：`versionCode = 10002`、`versionName = "1.0.2"`；
     - `android/core-net/src/main/kotlin/com/adgod/core/net/cert/MagiskCaModuleBuilder.kt`：`module.prop` 默认 `version=v1.0.2`、`versionCode=10002`（同步更新 `MagiskCaModuleBuilderTest.kt` 断言与 UI 中硬编码的 `1.0.1` 如关于页等，检索全 `android/` 确认无遗漏旧版本号）。
  2. **五端 WebDAV `sourceApp` 兼容（对齐 `PROTOCOL.md` §10.2）**：
     - `android/core-model/src/main/kotlin/com/adgod/core/model/WebDavModels.kt`：`ALLOWED_SOURCE_APPS` 扩展为 `setOf("desktop", "macos", "android", "ios", "home")`；`BACKUP_FILE_REGEX` 扩展为 `^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$`；保留清理仍严格仅清理 `"android"` 旧备份，绝不误删 `desktop`/`macos`/`ios`/`home`。
     - `android/app/src/main/java/com/adgod/android/ui/settings/WebDavBackupSection.kt`：补充 `macos` / `ios` 来源端展示徽章；`AdGodHomeImport.kt` 若校验 `target` 也兼容 `macos`/`ios`。
  3. **单测与构建**：补充单测验证 `macos`/`ios` 备份文件解析与保留清理隔离；全量运行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`（不主动 `adb install`），确认 `aapt2 dump badging` 显示 `versionCode='10002' versionName='1.0.2'`。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§4、§10.2、§11。
- **验收标准**：全部 JVM 单测通过、`HS_ERR_COUNT=0`、Debug APK `aapt2` 版本核验为 `1.0.2` / `10002`，在 `docs/sync/reports/android.md` 顶部写入 `[T-20270101-04]` 回执并回报总控。
- **构建与版本要求**：升级至 **`1.0.2`**（`versionCode = 10002`），产出最新 `app-debug.apk`。

## [T-20261231-08] Android 端新增 WebDAV 双向智能同步（含墓碑合并、可选同步范围与自动防抖）
- **状态**：VERIFIED（2027-01-01 总控复核与返修终验通过：76/76 JVM 单测全绿、内置墓碑防复活与未勾选基线隔离补全、APK `23,965,170 B`，版本冻结 `1.0.1` / `10001`）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §11，与 Desktop / Home 并行开发）
- **目标与背景**：在现有 §10 WebDAV 历史快照备份/恢复基础上，为 `AdGod for Android` 新增**双向智能同步**能力：与 Desktop / Home 共享同一 WebDAV 目录中的 `adgod-sync-state[.adgod.enc].json`，采用三方基线 + LWW-Element-Set 墓碑合并、按项可勾选同步范围、乐观并发（`ETag`/`If-Match` + `412` 重试）与后台周期 + 本地变更防抖同步，且与历史快照备份 100% 互不干扰。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增外部 Gradle 依赖，保留 `android/gradle.properties`）：
  1. **`:core-model`（`WebDavModels.kt` 及新建 `WebDavSyncEngine.kt`）**：
     - 向后兼容扩展 `WebDavSettings`，新增 `WebDavSyncScope`（`subscriptions = true`, `userRules = true`, `allowlist = true`, `dnsFilters = true`, `dnsUserRules = true`, `dnsUpstreams = false`, `stealth = true`）与 `syncEnabled`, `syncIntervalMinutes`（默认 `15`，范围 `5..1440`）, `syncDeviceId`, `syncScope`, `lastSyncAt`, `lastSyncStatus`, `lastSyncError`, `lastSyncRevision`, `lastSyncEtag`。
     - 新增 `WebDavPaths` 同步文件常量（`adgod-sync-state.json` / `adgod-sync-state.adgod.enc.json`）与 `buildRemoteSyncFileUrl`，确保不污染 `BACKUP_FILE_REGEX`。
     - 实现完整纯 Kotlin `SyncStateDocument`、`SyncBaselineStore` 模型与 `WebDavSyncEngine`（§11.3–§11.4 规范键、UTC 定宽毫秒时间戳 `YYYY-MM-DDTHH:MM:SS.sssZ`、首次同步防复活、常规三方差分与墓碑删除/重新加入、90 天墓碑 GC、未勾选分区原样透传、内置过滤器降级保护、全协议 `doh`/`dot`/`doq`/`udp` 上游同步、规范等价判定跳过冗余上传），并严格隔离 `webdav`/`appPolicies`/`outboundProxy`/`https`/Root CA/`adGodHome`。
  2. **`:core-net`（`WebDavClient.kt` / 新建 `WebDavSyncClient.kt`）**：
     - 复用现有 `WebDavClient`（`SocketProtector`、`openProtectedTcpSocket`、局域网直连、按需 `InsecureTlsHelper`、`MKCOL` 与 `WebDavCrypto`）。
     - 实现 `fetchSyncState`（探测加密/明文防分叉、返回 `ETag` 与明文/密文标记、远端加密但缺密返回明确缺密异常）、`putSyncState`（携带 `If-Match: <etag>`，`412` 自动重拉重并重试 1 次，`501` 降级无条件 `PUT` 一次，明文迁加密成功后再删旧明文）、`executeSync(...)` 返回统一 `WebDavSyncResult`。
  3. **`:app`（`AdGodApp.kt` / `SettingsRepository` / 后台调度与 `WebDavBackupSection.kt` + `AppStrings.kt`）**：
     - 本地私有文件 `webdav_sync_baseline.json`（含 `remoteFingerprint` 切换检测，不写入备份/诊断导出）。
     - 与自动备份共用防重入 `Mutex`；当 `enabled && syncEnabled` 时支持后台周期同步（间隔 `syncIntervalMinutes` 分钟，普通错误 5min / 缺密 15min 退避）及本地受同步配置变更后 `10–15s` 防抖自动同步；远端拉取有变更时立即应用并触发过滤/DNS 规则热重载（若 VPN 运行中平滑更新引擎，绝不崩溃）。
     - 升级设置页 `WebDavBackupSection.kt`（严格品牌名 `AdGod` / `AdGod for Android`、主色 `#67B279`、沿用 v4.16 扁平视觉与中英双语）：新增 **WebDAV 双向云同步** 区块（状态摘要与云端修订号 `#N`、`启用自动双向同步` 开关、`同步间隔（分钟）`、7 项「同步内容范围」开关[DNS 上游默认关并带防回环说明]、「立即同步」按钮[支持缺密弹窗输入密码重试]、「重置本地同步基线」带二次确认），完整保留下方历史快照备份/列表/恢复/删除功能。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4、§10 与 §11（与 Desktop / Home 二进制级加密互通与规范键 100% 一致）。
- **验收标准**：
  1. 在 `:core-model` 与 `:core-net` 新增全面 JVM 单测：旧 `WebDavSettings` 反序列化兼容、首次同步防复活、常规新增/修改/墓碑删除/重加、90 天墓碑 GC、未勾选分区透传、内置过滤器保护、本地 `MockWebServer` / 回环 mock WebDAV 端到端测试（加密防分叉、明文迁加密、无变更跳过 `PUT`、`ETag`/`If-Match` `412` 冲突重并重试、本机敏感与防火墙配置隔离）。
  2. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 零失败、`HS_ERR_COUNT=0`（不主动执行 `adb install`）。
  3. 在 `docs/sync/reports/android.md` 顶部写入 `[T-20261231-08]` 回执（含单测计数、APK 路径/字节数/SHA-256）并回报总控。
- **构建与版本要求**：构建验证最新 Debug APK 与 `:app:compileReleaseKotlin`；**严禁修改版本号**（冻结 `1.0.1` / `versionCode = 10001`）。

## [T-20261231-05] 按 Magisk / KernelSU / SukiSU / APatch 官方规范重构 Root `su` 调用与系统 CA 模块脚本
- **状态**：VERIFIED（2026-12-31 总控抽查验收通过）
- **优先级**：P1
- **前置依赖**：无
- **目标与背景**：用户指出「SukiSU 和新版 Magisk 早已不在 `/system` 放可执行 `su`」，总控对照 Magisk（`libsu` / `module_installer.sh` / `magisk --path`）、KernelSU / SukiSU（`ksud` / `sucompat` / SUSFS / metamodule）、APatch（`apd`）官方文档并派只读子代理审计 `RootMagiskManager.kt` 与 `MagiskCaModuleBuilder.kt`，定位出以下必须一次性根治的严重缺陷：
  1. **`su` 预检与调用路径错误**：`RootMagiskManager.kt` 先以非特权 `File(path).exists()` 扫写死路径（含 `/system/bin/su` 与无权访问的 `/data/adb/.../su`），在 SukiSU / KernelSU（含 SUSFS / `execve` hook）与新版 Magisk（`/debug_ramdisk`）下易直接误判“未 Root”而不尝试 `su`；实际执行又只调裸 `"su"` 且未用 `--mount-master`，且首次授权超时仅 4s 太短、单次状态检查竟连拉 5 次 `su`。
  2. **管理器 CLI 探测缺失 `/data/adb/` 官方路径**：`detectRootManager()` 与安装/卸载仅查裸 `command -v ksud` / `apd` / `magisk`，漏查官方路径 `/data/adb/ksud`、`/data/adb/ksu/bin/ksud`、`/data/adb/apd`、`/data/adb/ap/bin/apd`、`magisk --path`（`/debug_ramdisk`），导致 SukiSU / KernelSU / APatch 几乎全部退化为 `GENERIC_ROOT` 并误走 `cp -a` 直写（破坏 SELinux 上下文与 KSU v2+/SukiSU metamodule / `modules.img`）。
  3. **`AndroidCAStore` 校验未区分 `system:` 前缀**：用户证书区安装了 CA 也会误判为 `TRUSTED_ACTIVE`；模块状态未识别 `disable` 与 `update` 标记。
  4. **`MagiskCaModuleBuilder.kt` 脚本多处致命缺陷**：
     - `service.sh:219` `nsenter --mount=... -- mount --bind "$APEX_CACERTS" "$APEX_CACERTS"` 在进入 zygote 命名空间后将原只读 APEX 目录“自己挂自己”（完全无效空操作），且漏掉已 fork 的 `system_server` 与子进程；
     - `post-fs-data.sh` 未校验拷贝到的系统原生 CA 数量就挂 `tmpfs` 覆盖 `/apex/com.android.conscrypt/cacerts`，存在在 `apexd` 未就绪时清空全机系统 CA 的严重风险；
     - `update-binary` 偏离官方 `module_installer.sh`（无条件 `rm -rf /dev/tmp` 与 `mount /data`、缺 `umask 022`）；
     - `customize.sh` 漏传 `u:object_r:system_security_cacerts_file:s0` SELinux 上下文。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增外部依赖，保留 `android/gradle.properties`）：
  1. **重构 `android/app/src/main/java/com/adgod/android/data/RootMagiskManager.kt`（严格对齐官方规范）**：
     - **严禁以 `File("/system/bin/su").exists()` 作为执行 `su` 的前置门禁！**
     - 参照 `topjohnwu/libsu` 规范：
       * 被动打开界面时，先零 `su` 校验真实系统信任（`KeyStore.getInstance("AndroidCAStore")` **严格过滤 `alias.startsWith("system:")`**，绝不把 `user:` 证书误判为系统信任）。
       * 执行 Root 探测/安装/卸载时，直接通过 `$PATH` 尝试 `su --mount-master -c ...`，若 `--mount-master` 不被支持再回退 `su -c ...`（并仅在前两者 `ENOENT` 时回退 `/debug_ramdisk/su`、`/sbin/su`、`/system/bin/su` 等已知路径）；将首次 Root 探测超时放宽至 **20s** 以容纳交互授权弹窗；**分离 stdout 与 stderr**（绝不混流污染版本号解析）。
     - **单次 `su` 会话合并探测**：在单次 `su` 脚本内完成 `id`、管理器识别与模块状态读取（彻底消除 5–10 次重复 `su` 弹窗刷屏）：
       * 按官方优先级探测（**先查 KernelSU / SukiSU 与 APatch，再查 Magisk**，防止迁移设备残留旧 wrapper 误判）：
         - KernelSU / SukiSU：检查 `/data/adb/ksud`、`/data/adb/ksu/bin/ksud`、`command -v ksud`（识别版本号/SukiSU 标识）；
         - APatch：检查 `/data/adb/apd`、`/data/adb/ap/bin/apd`、`command -v apd`；
         - Magisk：检查 `command -v magisk`、`/debug_ramdisk/magisk`、`/sbin/magisk`、`/data/adb/magisk/magisk` 并支持 `magisk --path`。
       * 准确检测 `$MODULE_DIR/disable`、`$MODULE_DIR/remove`、`$MODULE_DIR/update` 与 `$MODULE_UPDATE_DIR`。
     - **严格使用官方管理器 CLI 执行安装与卸载**：
       * KernelSU / SukiSU：`"$KSUD" module install <zip>` 与 `"$KSUD" module uninstall adgod_cert`
       * APatch：`"$APD" module install <zip>` 与 `"$APD" module uninstall adgod_cert`
       * Magisk：`"$MAGISK" --install-module <zip>` 与 `touch /data/adb/modules/adgod_cert/remove`
       * **移除危险的 `cp -a` 直写 `/data/adb/modules/` 兜底**：若未识别到受支持的官方管理器 CLI，明确返回可读错误引导用户使用「导出 Magisk 模块 ZIP」在管理器内手动刷入，避免破坏 SELinux 上下文与 KSU/SukiSU `modules.img` / metamodule。
  2. **重构 `android/core-net/src/main/kotlin/com/adgod/core/net/cert/MagiskCaModuleBuilder.kt`（严格对齐官方规范与 Android 14/15 Conscrypt APEX 跨命名空间注入）**：
     - **`META-INF/com/google/android/update-binary`**：严格遵循官方 Magisk `module_installer.sh` 规范（`umask 022`、规范 `OUTFD=$2`、`BOOTMODE` 判断、严禁无条件 `rm -rf /dev/tmp` 与在线 `mount /data`、规范调用 `/data/adb/magisk/util_functions.sh` 与 `install_module`）。
     - **`customize.sh`**：对 `$MODPATH/system/etc/security/cacerts` 正确设置 `0755`/`0644` 并优先尝试 `u:object_r:system_security_cacerts_file:s0`（回退 `u:object_r:system_file:s0`）。
     - **`post-fs-data.sh` & `service.sh`**（严格 Unix LF `\n`，零 `\r`）：
       * 安全解析 `MODDIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"`。
       * **强制系统 CA 数量安全门槛（防清空系统 CA 变砖）**：在执行任何 `tmpfs` 覆盖挂载前，必须统计从原生目录拷贝出的 `.0` 证书数量（要求 `>= 20` 个）并确认 `$HASH_FILE` 已就位，否则立即安全退出不破坏原挂载！
       * **修复 Android 14/15 Conscrypt APEX 跨命名空间注入（彻底根除自挂载空操作）**：
         - 将合并后的全部原生系统 CA + AdGod `<hash>.0` 挂载到跨命名空间可见的持久 `tmpfs`（`/system/etc/security/cacerts`，带幂等 `/proc/mounts` 检查防重复堆叠，`chown 0:0`、`chmod 0644`、`chcon u:object_r:system_security_cacerts_file:s0 || chcon u:object_r:system_file:s0`），再从 `/system/etc/security/cacerts` 执行 `mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts`；
         - `service.sh` 等待 `sys.boot_completed = 1`（上限放宽至 90s），确保合并 `tmpfs` 就绪后，对 `zygote` / `zygote64` / `zygote_secondary` **以及已 fork 出的子进程（`pgrep -P` 含 `system_server` 与活跃 App）** 幂等检查 `/proc/$pid/mountinfo` 后通过 `nsenter --mount="/proc/$pid/ns/mnt" -- /system/bin/mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts` 注入（绝不再自挂 `$APEX_CACERTS` 到 `$APEX_CACERTS`！）。
       * **兼容 Android 7–13（含 KernelSU/SukiSU `try_umount` 与无 metamodule 场景）**：若 `/system/etc/security/cacerts/$HASH_FILE` 未被自动挂载，同样经 `>= 20` 原生 CA 安全门槛后以持久 `tmpfs` 注入 `/system/etc/security/cacerts`。
  3. **UI 与文案适配（`HttpsFilteringScreen.kt` / `AppStrings.kt`）**：
     - 管理器标签支持清晰展示 **Magisk / KernelSU (SukiSU) / APatch**；被动进页不弹多次 `su` 提示，提供明确「检测 Root 与模块状态」/「一键安装」操作；区分 `system:` 系统信任与用户 CA。
- **验收标准**：
  1. 更新并扩充 `MagiskCaModuleBuilderTest.kt`（及必要的管理器解析单测）：
     - 验证 `post-fs-data.sh` / `service.sh` 包含原生 CA 数量安全门槛（`>= 20`）、`nsenter` 源路径为 `/system/etc/security/cacerts` 而非自挂 `$APEX_CACERTS`、包含子进程注入与幂等 `mountinfo` 检查、不包含 `rm -rf /dev/tmp`；
     - 验证所有脚本与 `module.prop` 严格 LF 零 `\r`；
     - 验证 `RootMagiskManager` 中不再存在 `if (!hasSuBinary())` 硬拦门逻辑、不再含 `/data/adb/.../su` 无效非特权路径、包含 `/data/adb/ksud` 与 `/data/adb/apd` 路径解析、且 `AndroidCAStore` 严格过滤 `system:`。
  2. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 failed，`HS_ERR_COUNT=0`）。
  3. 本次先完成构建打包即可，**暂不主动弹 `adb install -r`**；在 `docs/sync/reports/android.md` 顶部按 `[T-20261231-05]` 写入回执并回报总控。
- **构建与版本要求**：更新 `android/app/build/outputs/apk/debug/app-debug.apk`；**严禁修改版本号**（保持 `1.0.1` / `10001`）；保留 `android/gradle.properties`。

## [T-20261231-04] 安卓端图标直接复用桌面端图标原图（消除手绘矢量差异）
- **状态**：VERIFIED（2026-12-31 总控目视抽查图标与 APK 验收通过）
- **优先级**：P1
- **前置依赖**：无
- **目标与背景**：用户反馈手绘的 Android Adaptive Icon（绿底叠绿盾 / 白底）观感均不对，明确要求：**「直接用桌面端图标的图片吧」**。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；**只读**读取 `src-tauri/icons/` 下的桌面端图标原图，严禁修改 `src-tauri/` 下任何文件）：
  1. **只读检视桌面端原图**：查看 `e:\WorkSpace\AdGod\src-tauri\icons\` 下所有 PNG 文件（如 `icon.png`、`128x128@2x.png`、`128x128.png`），选取分辨率最高、与 Windows 桌面端一致的官方原图 PNG。
  2. **直接用桌面端原图 PNG + 纯白背景作为 Android Adaptive Icon（告别手绘矢量）**：
     - 保留 `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` 与 `ic_launcher_round.xml`：
       - `<background>` 为纯白 `#FFFFFF`（`drawable/ic_launcher_background.xml` 设为纯白 `#FFFFFF`）；
       - `<foreground>` 直接指向由桌面端原图 PNG 生成的多密度高清 PNG（`mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_foreground.png`，严格按 `108dp` Adaptive 画布将桌面端原图居中缩放至约 `66dp–70dp` 安全区内、透明背景；彻底删除手绘 `drawable/ic_launcher_foreground.xml`）；
       - 同时生成兼容多密度 `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png` 与 `ic_launcher_round.png`（纯白底 + 居中桌面端原图 PNG）。
     - 保留 `drawable/ic_shield_tile.xml`（Android 状态栏通知小图标与快捷磁贴必须为纯白单色透明矢量）。
  3. **应用内品牌图标同步直接复用桌面端原图**：
     - 将透明底桌面端原图直接放入 `android/app/src/main/res/drawable-nodpi/ic_adgod_logo.png`（保持高清原貌）。
     - 更新 `CommonComponents.kt` 中的 `AdGodBrandLogo`：直接使用 `Image(painter = painterResource(R.drawable.ic_adgod_logo), ...)` 渲染桌面端原图（`enabled == false` 暂停态通过 `ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) })` + 适当透明灰化呈现暂停态，不再手绘 Canvas 路径）。
- **验收标准**：
  1. 用 `read_file` 目视检查导出的 `mipmap-xxxhdpi/ic_launcher_foreground.png` 与 `mipmap-xxxhdpi/ic_launcher.png`（纯白底 + 居中桌面端原图盾牌，清晰无裁剪、无手绘变形）。
  2. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（`62/62` 0 failed，`HS_ERR_COUNT=0`）。
  3. `aapt2 dump badging` 确认 `versionCode='10001'`、`versionName='1.0.1'`、`application-label:'AdGod'`，且 `ic_launcher.xml` 使用纯白背景 + `ic_launcher_foreground.png` 位图前景。
  4. 本次先完成构建打包即可，**暂不主动弹 `adb install -r` 打扰用户手机**（等总控汇报后由用户决定是否推送安装）。
  5. 在 `docs/sync/reports/android.md` 顶部按 `[T-20261231-04]` 写明改动清单、图标来源尺寸与最新 APK 信息后回报总控。
- **构建与版本要求**：更新 `android/app/build/outputs/apk/debug/app-debug.apk`；**严禁修改版本号**（保持 `1.0.1` / `10001`）；保留 `android/gradle.properties`。

## [T-20261231-01] 连接用户 ADB 真机实测断网根因、彻底修复并真机验证联网恢复
- **状态**：VERIFIED（2026-12-31 vivo V2241A Android 15 真机全套闭环实测全绿，总控验收通过）
- **优先级**：P0
- **前置依赖**：无（用户已开启手机 USB 调试并连接电脑 ADB）
- **目标与背景**：用户已将真机通过 ADB 连接到宿主机，并反馈当前依然连不上网。请直接通过 `adb` 连接真机，抓取真实日志、网络路由与实际数据包流向，查明真机环境下**究竟为何仍无法联网**，完成彻底修复、回归测试与重新装包，并在真机上**实测验证恢复正常联网**。
- **操作红线（必须严格遵守）**：
  - **严禁**清除用户手机数据、卸载用户现有 App（如 QQ）、修改手机系统设置（除只读查询外）或未经确认重启手机。
  - **严禁**在回执或输出中泄露用户 `settings.json` 中的任何密码/Token/凭据。
  - 宿主机 PowerShell 5.1 严禁 `&&` / `||`；严禁修改宿主机系统代理（`127.0.0.1:7890`）；版本号冻结 `1.0.1` / `10001`；保留 `android/gradle.properties`。
  - 若 `adb devices` 显示 `unauthorized`（未点手机授权弹窗）或未检测到设备，立即在回执/回报中标 `BLOCKED` 并告知总控需要用户在手机上确认什么操作。
- **排查与修复步骤要求**：
  1. **ADB 真机状态摸底**：
     - 运行 `adb devices -l`（若 `adb` 不在默认 PATH，可自动查找 `%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe`）确认设备连接与授权状态。
     - 收集设备基本信息：Android 版本 / API 级别、机型/ROM、是否已安装 `com.adgod.android` 及安装时间/版本、当前 VPN 服务与网络状态（`dumpsys connectivity`、`dumpsys activity services com.adgod.android`、`ip route show table all`、`ip rule`、`settings get global private_dns_mode`、`settings get global private_dns_specifier`）。
     - 若手机上安装的仍是旧版 APK，先 `adb install -r` 更新为最新构建（或对比新旧表现）。
  2. **真机实时抓包/日志取证（用真机事实说话，禁止猜测）**：
     - 抓取 `adb logcat`（重点盯 `com.adgod.android`、`System.err`、`AndroidRuntime`、`Vpn`、`ConnectivityService`、`Netd`），重点核查：
       - **`openProtectedTcpSocket` (`SocketChannel.open().socket()`) 传入 `VpnService.protect(Socket)` 在真机上是否抛 `NullPointerException` 或返回 `false`**（注意：AOSP `SocketAdaptor` 继承 `Socket` 时 `impl` 为 `null`，`VpnService.protect(Socket)` 调用 `socket.getFileDescriptor$()` 在真机上极可能直接 NPE！同时核查 `DatagramChannel.open().socket()` 传入 `VpnService.protect(DatagramSocket)` 是否存在同样问题！）。
       - 核查手机上实际运行的 `settings.json`（哪些开关打开：广告拦截、HTTPS 过滤、`browsersOnly`、DNS 上游、出站代理冲突模式、已排除应用等）与实际缓存的远程过滤器。
       - 核查开启 AdGod VPN 后真机 DNS 解析、HTTP/HTTPS 建连、TLS 透传、大包下载及 TCP/UDP 真实日志（必要时加清晰带 Tag 的诊断日志并 `adb install -r` 实测抓全链路）。
  3. **根因修复、真机验证与防回归**：
     - 针对真机抓到的**每一个实际根因**完成彻底修复（严禁留下任何临时敏感日志），并在 `:core-net` / `:core-engine` / `:app` 补齐针对性 JVM 回归测试。
     - 运行全量构建与测试：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`（0 failed，`HS_ERR_COUNT=0`）。
     - 使用 `adb install -r android/app/build/outputs/apk/debug/app-debug.apk` 安装到真机，在 **AdGod 本地 VPN 防护开启状态** 下实测验证：
       - 真机 DNS 解析成功；
       - 真机 HTTP + HTTPS 请求（含 >100KB 响应与多并发连接）成功连通；
       - 校验 `logcat` 零未捕获异常 / 零 `NullPointerException` / 零 `protect()` 失败；
       - 确认广告拦截规则生效（广告域名被拦、正常业务域如 QQ/主流站点放行）。
     - 在 `docs/sync/reports/android.md` 顶部按 `[T-20261231-01]` 写入详尽回执（含真机型号/Android 版本、真机抓到的确切错误日志与根因、修复清单、真机修复前后实测对比、单测数与 APK 路径/大小）并向总控回报。
- **构建与版本要求**：更新 `android/app/build/outputs/apk/debug/app-debug.apk` 并装入已连接真机实测；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）。

## [T-20261230-01] 根治广告拦截规则误杀（QQ/主流 App 断网）与真机 TCP/UDP/HTTPS 传输稳定性缺陷
- **状态**：VERIFIED（2026-12-30 总控验收通过；待真机装包复测）
- **优先级**：P0
- **前置依赖**：无
- **目标与背景**：总控派独立只读审计子代理基于真实 AdGuard 默认订阅（`adguard-base` / `adguard-chinese` / `adguard-tracking` + 内置规则）实测定位到用户反馈“像 QQ 这类软件一开广告拦截直接不联网”的**确切根因**：
  1. `FilterRuleParser.kt:238-269` 静默丢弃不支持的修饰符（如 `$permissions=`、`$popup`、`$stealth`、`$cookie`、`$badfilter`、`$csp` 等），导致 `adguard-tracking` 中 5 条 `/.*/$permissions=...,document` 规则编译成全局 `/.*/` 拦网规则，被 `LocalHttpMitmProxy.kt:337` → `AdBlockEngine.checkDomain()`（硬编码 `requestType = "document"`，且原始 IP 也送检）直接掐断全网 TLS 与直连 IP！
  2. `FilterRuleParser.kt:326-332` + `AdBlockEngine.kt:331-333` 对 12,904 条不含 `*`/`^` 的路径规则（如 `||qq.com/stdlog`、`||3g.qq.com/lview?`、`||qpic.cn/qqgameedu/0/...`、`||gtimg.com/adxcdn/`、`||myqcloud.com/ad/`）置 `compiledRegex = null`，变异为整站封杀。
  3. 叠加真机传输层与 HTTPS 过滤缺陷：`OutboundDialer` 给 `tunnelRaw()` 设 20s `soTimeout` 强杀 QQ MSF 60–270s 长连接；`TunTcpBridge` 缺对端窗口流控/重传、正常挥手过早删会话回 `RST`、以及 `SYN` RST 漏 `+1`；`TunPacketEngine`/`UdpRelayTable` 共用 64 线程 `Dispatchers.IO` 易饿死；`Socket()` 未分配 FD 就调 `protect(socket)`；`peekInitialBytes()` 无超时；`handleHttpLoop` 未按 `Content-Length` 截停；热路径同步写 SQLite；HTTPS MITM 未覆盖 `EOFException`/`SSLProtocolException`/二进制流自动跳过与按应用阻断 QUIC。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增外部 Gradle 依赖，保留 `android/gradle.properties`）：
  ### 一、P0 规则解析器与 SNI 拦截根治（核心）
  1. **`android/core-engine/src/main/kotlin/com/adgod/core/engine/FilterRuleParser.kt`**：
     - **严禁静默丢弃未知/不支持的修饰符**：解析 `$options` 时，凡遇到非本引擎支持的网络修饰符（包括但不限于 `permissions`, `csp`, `cookie`, `replace`, `jsonprune`, `header`, `stealth`, `popup`, `popunder`, `badfilter`, `denyallow`, `app`, `from`, `to`, `method`, `elemhide`, `generichide`, `genericblock`, `specifichide`, `jsinject`, `urlblock`, `content`, `referrerpolicy`, `hls`, `urltransform`, `network`, `ping`, `websocket`, `removeparam` 之外的未知键值），`parseLine()` **必须返回 `null` 跳过整条规则**，绝不剥离后当成拦网/放行规则。
     - 同步跳过 `$?#` 扩展 CSS 规则（避免解析为网络规则）。
     - **彻底修复 `||domain/path` 丢路径 Bug**：仅当 `anchoredDomain != null && (normalizedPattern == anchoredDomain || normalizedPattern == "$anchoredDomain^")` 时才允许 `compiledRegex = null` 走纯域名快速匹配；凡包含 `/`、`?`、`:` 或其他路径后缀的 `||domain/...` 规则**必须编译路径匹配正则**并校验完整 URL 路径，绝不退化为整站域名封杀。
     - 为 `CompiledNetworkRule` 增设准确标识（如 `isPureDomainRule: Boolean`：仅当 `anchoredDomain != null && regex == null && !isRegexRule && domainConstraints.isEmpty() && thirdParty == null && resourceTypes.isEmpty()` 时为 `true`）。
  2. **`android/core-engine/src/main/kotlin/com/adgod/core/engine/AdBlockEngine.kt` & `DnsFilterEngine.kt`**：
     - `AdBlockEngine.checkDomain(domain)`：若 `DomainUtils.isIpAddress(host)` 直接返回 `MatchResult.NO_MATCH`；**仅匹配 `isPureDomainRule == true` 的纯域名黑/白名单规则**，绝不把 `https://$host/` + `document` 喂给路径规则、通用正则（`/.*/`）或带上下文条件的网页规则。
     - `DnsFilterEngine.kt`：对未知/不支持修饰符（`$badfilter`、`$denyallow=`、`$dnsrewrite=`、`$client=`、`$ctag=` 等）安全跳过整条规则，仅支持明确识别的选项（如 `$important`）。
  3. **`android/core-net/src/main/kotlin/com/adgod/core/net/proxy/LocalHttpMitmProxy.kt`**：
     - 未解密 TLS 透传（`!canDecrypt`）对原始 IP（`DomainUtils.isIpAddress(cleanHost)`）直接跳过 SNI 拦截；对真实域名 SNI 仅执行纯域名规则检查（与桌面端 `mitm.rs` 语义对齐）。

  ### 二、P0 传输层、QQ 长连接与真机 TCP/UDP/Socket 加固
  1. **QQ MSF 长连接与流式透传修复（`LocalHttpMitmProxy.kt`、`OutboundDialer.kt`）**：
     - `tunnelRaw()` 与 WebSocket 透传建连后显式设置 `up.soTimeout = 0` 与 `up.keepAlive = true`，绝不 20 秒强杀长连接；`tunnelRaw` 出错时记录轻量诊断日志（不静默黑盒吞错）。
     - 为 `NonBlockingInboundStream` 增加带超时的首包探测读（如 250ms），`peekInitialBytes()` 超时无客户端首包即直接透传拨号（解决服务端先发包协议死锁），仅在确认为合法 TLS Record（`0x16` + 版本 `0x03 0x00..0x04`）时才按记录长度补读 ClientHello。
     - `pipeBidirectional` 在上游关闭时主动关闭本地流/中断读端，消除 1.5s 僵死等待；`handleHttpLoop` 对已知 `Content-Length` 精确按长度拷贝（不盲目读到 20s 超时），且响应头已发出后再遇异常绝不拼接 `502` 破坏数据流。
     - `OutboundDialer.kt`、`DnsUpstreamClient.kt`、`WebDavClient.kt` 创建出站 TCP Socket 时优先使用 `SocketChannel.open().socket()`（或在未绑定时先分配合法 OS FD，注意 `ProtectingSocketFactory` 带本地地址重载不重复 bind），确保 `VpnService.protect(socket)` 拿到真实 FD `>= 0`（既消掉静默返回 `false`，也消掉 OEM ROM 上潜在 NPE）。
  2. **彻底消除 64 线程 `Dispatchers.IO` 饿死死锁（`TunPacketEngine.kt`、`TunTcpBridge.kt`、`UdpRelayTable.kt`）**：
     - 脱离全局 64 线程 `Dispatchers.IO`：为 TUN 读循环、DNS 解析、TCP 会话建立专用隔离线程池（如可弹性伸缩或独立 `ExecutorService`），防止长连接/UDP 饿死 DNS 查询。
     - `UdpRelayTable.kt`：丢弃 LAN 组播/广播包（`224.0.0.0/4`、`255.255.255.255`、`ff00::/8`）；采用单个（或少量）NIO `Selector` + 非阻塞 `DatagramChannel` 多路复用全部 UDP NAT 回包（彻底替代 512 条 × 30s 阻塞线程），并按实际回包源地址/端口封装回复（兼容 STUN/ICE/游戏）。
  3. **`TunTcpBridge.kt` 真实内核 TCP 互操作加固**：
     - 解析客户端 `SYN` 中的 `WScale` 选项（并在 `SYN-ACK` 合理协商/跟踪），持续跟踪对端 `peerAck` 与 `peerWindowSize`；为下行数据实现有界在途重传队列（支持对端窗口流控、重复 ACK 快重传与定时 RTO 超时重传），彻底解决 >64KB 响应被 Linux 内核丢包卡死问题。
     - 服务端发 `FIN+ACK` 后短暂保持会话在 `FIN_WAIT`/`TIME_WAIT` 状态（如 5–10 秒，收到客户端正常 `FIN`/`ACK` 回 `ACK` 而非回 `RST+ACK`），根除正常挥手时的 `ECONNRESET`。
     - 修复 `sendRst` 对 `SYN` 包的 `ackNum`（`SYN` 占 1 个序列号，必须回 `tcp.seqNum + 1`），确保 Android Private DNS `853` 探测毫秒级回落。
     - 服务端下行写包时同步刷新 `session.lastActiveMs`，并将活跃/建立态 TCP 空闲驱逐阈值提高至 5 分钟（兼容 QQ 60–270s 心跳）。

  ### 三、P1 HTTPS 过滤兼容、底层网络选择与热路径异步解耦
  1. **`LocalHttpMitmProxy.kt` & `BuiltinExclusions.kt` & `UdpRelayTable.kt`**：
     - MITM 握手期捕获 `SSLHandshakeException`、`SSLProtocolException`、`EOFException` 及首包前 `SocketException` 均计入 `pinnedBypassStore`；解密后首行若为非 HTTP/1.1 二进制流（如 MSF-over-TLS / HTTP/2 preface `PRI * HTTP/2.0`）同样学习加入 bypass，避免持续掐断原生 App。
     - `BuiltinExclusions.kt` 补充典型原生二进制/强证书锁定即时通讯核心域（如 `msfwifi.3g.qq.com`、`msfxg.3g.qq.com`、`*.weixin.qq.com`、`*.wechat.com`）。
     - `UdpRelayTable.kt` 的 UDP 443 QUIC 阻断仅针对经 `AppFirewallEvaluator` 判定实际需要 `filterHttps == true` 的应用生效，不再全局误杀所有 App 的 QUIC。
  2. **`AdGodVpnService.kt`**：`findUnderlyingNetwork` 优先选择含 `NET_CAPABILITY_VALIDATED` 的活跃非 VPN 网络，并注册排除 `TRANSPORT_VPN` 的 `NetworkRequest` 回调以在 Wi-Fi ↔ 蜂窝切换时准确刷新 `setUnderlyingNetworks`、IPv6 可用性与系统回落 DNS。
  3. **热路径异步解耦（`StatsSqlStore` / `FilteringLogBus` / `AdGodApp.kt`）**：避免在 `tunnelRaw` / `DnsPipeline` 热路径同步阻塞执行 SQLite 磁盘事务与 2500 条全量列表拷贝（改为有界异步写入/节流快照，同时保留 `StatsSqlStore` 单测同步 API 兼容）。

- **跨端契约对齐**：遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§2、§3、§6.3、§10，保持版本号冻结 `1.0.1` / `10001`。
- **验收标准**：
  1. 在 `:core-engine` 新增**真实 AdGuard 毒丸规则回归测试**：导入 `/.*/$permissions=join-ad-interest-group=(),document`、`||qq.com/stdlog`、`||3g.qq.com/lview?`、`||qpic.cn/qqgameedu/0/...`、`||gtimg.com/adxcdn/`、`||myqcloud.com/ad/`、`||qq.com^$popup`、`||qq.com^$cookie=x`、`||qq.com^$csp=default-src`、`||qq.com^$badfilter`、`||qq.com^$stealth=referrer`、`$?#.list_ads` 与 `||gdt.qq.com^`，严格断言：
     - `checkDomain` 对 `msfwifi.3g.qq.com`、`qpic.cn`、`gtimg.com`、`myqcloud.com`、`183.47.101.201`、`example.com` 全部返回 `shouldBlock == false`；
     - `checkDomain("gdt.qq.com")` 与 `checkRequest("https://qq.com/stdlog", null, "xmlhttprequest")` 依然准确返回 `shouldBlock == true`；
     - `DnsFilterEngine` 正确忽略 `$badfilter` / `$denyallow=` 等不支持修饰符。
  2. 在 `:core-net` 新增传输层专项回归测试：
     - 模拟小接收窗口 + 丢弃下行分段 + 重复 ACK，验证 `TunTcpBridge` 重传恢复完整大载荷；
     - 验证服务端发 `FIN+ACK` 后客户端发正常 `FIN+ACK` 时**绝不回 `RST`**；
     - 验证 `sendRst` 对 `SYN` 包回 `ackNum == seq + 1`；
     - 验证 `SocketChannel.open().socket()` 在 `protect()` 前已具备有效通道/FD、`tunnelRaw` 置 `soTimeout == 0`、`peekInitialBytes` 短超时不阻塞服务端先发包协议、以及 NIO `UdpRelayTable` 丢弃组播与并发收发。
  3. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 failed，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）。
  4. `aapt2` 验证 `app-debug.apk` 版本号冻结（`10001` / `1.0.1`），在 `docs/sync/reports/android.md` 顶部按 `[T-20261230-01]` 写明全部改动、测试数与 APK 详情并向总控回报。
- **构建与版本要求**：重新构建 `android/app/build/outputs/apk/debug/app-debug.apk` 并验证 `:app:compileReleaseKotlin`；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）；保留 `android/gradle.properties`。

## [T-20261228-02] 已 Root 设备 Magisk 模块安装系统 CA 证书 + 移除安卓图标白底
- **状态**：VERIFIED（2026-12-28 总控验收通过）
- **优先级**：P1
- **前置依赖**：无
- **目标与背景**：
  1. **Root + Magisk 系统根证书安装**：在已 Root 的 Android 设备上，支持通过 Magisk（兼容 KernelSU / APatch）模块将 `AdGod Personal Root CA` 移入 Android 系统受信任证书区，实现 Android 7–15（含 Android 14/15 Conscrypt APEX `/apex/com.android.conscrypt/cacerts`）下对全机非浏览器应用（如 Chrome、WebView、各类 App）的 HTTPS 过滤信任。
  2. **去除安卓端图标白底**：用户反馈当前桌面图标存在白底（此前将 `ic_launcher_background.xml` 设为 `#FFFFFF` 导致安卓桌面裁切出白色方/圆底）。需按 [PROTOCOL.md](../PROTOCOL.md) §2 最新约定彻底去除白底，改为全铺满品牌绿底 + 立体绿盾 + 粗圆角白勾（既无白底也绝不反色成白盾牌）。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增外部 Gradle 依赖，保留 `android/gradle.properties`）：
  ### 一、Root / Magisk 系统 CA 模块全链路实现
  1. **OpenSSL `subject_hash_old` 计算与可刷入 Magisk 模块 ZIP 构建器**（`android/core-net/`）：
     - 在 `RootCaManager.kt` 或新建 `MagiskCaModuleBuilder.kt` 实现标准 Android 系统证书文件名 `<subject_hash_old>.0` 计算（按 OpenSSL `X509_NAME_hash_old` 规则：对证书 Subject `X500Name` 规范化 DER 编码求 MD5，取前 4 字节按小端序转 8 位小写十六进制 + `.0`）。
     - 实现可刷入模块 ZIP 生成器（默认文件名 `AdGod-RootCA-Magisk.zip`），严格使用 **Unix LF (`\n`) 换行（严禁 `\r\n` CRLF）**，包含：
       - `META-INF/com/google/android/update-binary`（标准 Magisk/KernelSU/APatch 模块刷入入口脚本）与 `updater-script`（`#MAGISK`）
       - `module.prop`：`id=adgod_cert`、`name=AdGod System Root CA`、`version=v1.0.1`、`versionCode=10001`、`author=AdGod`、`description=Installs AdGod Personal Root CA into the Android system certificate store (supports Android 7-15 / APEX Conscrypt)`
       - `customize.sh`：设置权限并输出清晰刷入日志
       - `system/etc/security/cacerts/<hash>.0`：当前 `AdGod Personal Root CA` PEM 证书（Android 7–13 直接 Magic Mount 生效，同时作为 Android 14+ 源证书）
       - `post-fs-data.sh`（及必要的 `service.sh` 兜底）：针对 Android 14+（`API >= 34`，检测到 `/apex/com.android.conscrypt/cacerts` 目录存在时）以 `tmpfs` 挂载覆盖 `/apex/com.android.conscrypt/cacerts`，复制原 APEX 全部证书与模块 `<hash>.0`，设置 `chown 0:0`、`chmod 0644`、`chcon u:object_r:system_file:s0`（或匹配原目录 SELinux 上下文），并在支持 `nsenter` 时向已启动的 `zygote`/`zygote64` 挂载命名空间同步绑定挂载，确保 Android 14/15 全应用识别系统证书；在 Android 7–13 上安全空过不破坏原有挂载。
  2. **Root / Magisk 运行时检测与一键安装/卸载管理器**（`android/app/`，如 `RootMagiskManager.kt`）：
     - 全部操作运行于 `Dispatchers.IO`，带命令超时（如 15s）与完整 `runCatching`，未 Root 设备零异常、零主线程卡顿。
     - 检测能力：
       - 检测 Root (`su`) 可用性与管理器类型（Magisk `magisk -v` / KernelSU `ksud` / APatch `apd` / 通用 Root）。
       - 检测真实系统证书信任状态：通过 `KeyStore.getInstance("AndroidCAStore")` 校验当前 `AdGod Personal Root CA`（比对 SHA-256 指纹）是否已在系统受信任证书区生效；并检查 `/data/adb/modules/adgod_cert` 模块存在性及 `<hash>.0` 指纹匹配情况，区分 4 种状态：`已生效（系统信任）` / `模块已安装（重启后生效）` / `证书已更新（需重新安装模块）` / `未安装`。
     - 操作能力：
       - **一键通过 Magisk 模块安装/更新**：将最新 `AdGod-RootCA-Magisk.zip` 写入缓存目录，通过 `su` 优先调用 `magisk --install-module <zip>`（若检测到 KernelSU/APatch 则调用对应 `ksud module install` / `apd module install`），失败时提供安全回退（直接展开至 `/data/adb/modules/adgod_cert` 并赋予 `0755`/`0644` 权限），返回清晰执行结果与日志。
       - **一键卸载模块**：通过 `su` 标记移除（`touch /data/adb/modules/adgod_cert/remove` 或清理未生效目录）并提示重启生效。
       - **可选重启设备**：仅在用户点击二次确认弹窗后执行 `su -c "svc power reboot || reboot"`，**严禁未经用户确认自动重启**。
       - **导出 Magisk 模块 ZIP**：在未授 Root 或用户偏好手动刷入时，通过 SAF (`CreateDocument("application/zip")`) 导出 `AdGod-RootCA-Magisk.zip` 供用户在 Magisk / KernelSU / APatch 管理器中手动刷入。
  3. **HTTPS 过滤界面集成**（`HttpsFilteringScreen.kt`、`MainActivity.kt`、`AdGodNavHost.kt`、`AppStrings.kt`）：
     - 保持当前扁平发丝分割线 v4.16 视觉风格与中英双语（品牌严格为 `AdGod` / `AdGod for Android`）。
     - 在「HTTPS 过滤」页新增「系统证书（Root / Magisk）」分区：展示 Root/Magisk 检测状态、系统证书信任状态徽章、一键安装/更新 Magisk 模块按钮、卸载模块按钮、导出 Magisk 模块 ZIP 按钮、以及安装成功后的可选重启确认弹窗；当系统证书已生效时，清晰提示用户可关闭「仅对兼容用户 CA 的浏览器解密」以开启全应用 HTTPS 过滤；若用户点击「重新生成证书」，自动刷新状态提示需重新安装模块。

  ### 二、彻底去除安卓端图标白底（全铺满绿底 + 立体绿盾 + 粗白勾）
  - 修改 `android/app/src/main/res/drawable/ic_launcher_background.xml`：彻底移除 `#FFFFFF` 白底，改为全铺满品牌翠绿纵向渐变（`#5DA970` → `#498B59`），使任意桌面形状裁切（圆角矩形/圆形/超椭圆）均无白边/白底。
  - 精修 `android/app/src/main/res/drawable/ic_launcher_foreground.xml`：保留**绿盾白勾**正向配色（绝不反色成白盾牌），在全铺满绿底上绘制带柔和深绿阴影层次与微白高光描边的立体圆顶绿盾（`#75C989` → `#67B279` → `#569866`）+ 居中粗圆角纯白对勾（`#FFFFFF`），确保在深/浅桌面壁纸下辨识度高且与桌面端/Home 端图标视觉家族统一。
  - 保持 `ic_launcher_monochrome.xml` 与 `mipmap-anydpi-v26/ic_launcher*.xml` 三层自适应结构完好。

- **跨端契约对齐**：遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§2（最新无白底图标规范），版本号严格冻结 `1.0.1` / `10001`。
- **验收标准**：
  1. 新增 `:core-net` JVM 单测：
     - 验证 `subject_hash_old` 符合 OpenSSL MD5 规范化算法（8 位小写十六进制 + `.0`，含真实生成的 `RootCaManager` 证书校验）；
     - 验证 `MagiskCaModuleBuilder` 生成的 ZIP 包含完整必需文件、`module.prop` 含 `id=adgod_cert` 与 `version=v1.0.1` / `versionCode=10001`、`<hash>.0` 与 CA PEM 字节一致、所有 `.sh`/`update-binary`/`updater-script`/`module.prop` **零 `\r`（严格 LF）**；
     - 验证证书重新生成后 `<hash>.0` / 指纹状态变化检测正确。
  2. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 failed，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）。
  3. 用 `aapt2` 验证 `app-debug.apk` 版本号冻结（`10001` / `1.0.1`）与图标三层资源打包正常，且 `ic_launcher_background.xml` 不再含 `#FFFFFF` 白底。
  4. 在 `docs/sync/reports/android.md` 顶部按 `[T-20261228-02]` 写明改动清单、单测结果与 APK 产物详情并向总控回报。
- **构建与版本要求**：重新构建 `android/app/build/outputs/apk/debug/app-debug.apk` 并验证 `:app:compileReleaseKotlin`；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）；保留 `android/gradle.properties`。

## [T-20261228-01] 紧急排查并根治开启本地 VPN 防护后全机应用断网（无网络）缺陷
- **状态**：VERIFIED（2026-12-28 总控验收通过；待真机装包实测）
- **优先级**：P0
- **前置依赖**：无
- **目标与背景**：用户真机实测反馈——开启 `AdGod for Android` 本地 VPN 防护开关后，**手机上所有应用全部断网无法联网**。需对 Android 本地 VPN 全链路（`AdGodVpnService` → TUN 读写 → `IpPacketCodec` → `TunPacketEngine` → `TunTcpBridge` / `UdpRelayTable` → `DnsPipeline` / `DnsUpstreamClient` → `TcpConnectionHandler` → `OutboundDialer`）做彻底根因排查并一次性根治，同时补齐真实包级端到端自动化测试防止回归。
- **重点排查方向与必查根因清单**（请子代理逐项实证排查，不得遗漏任何其他根因）：
  1. **`TunTcpBridge.kt` 的 `PipedInputStream` / `PipedOutputStream` 与 TCP 状态机致命缺陷**：
     - Java `PipedInputStream` 绑定写入线程，在 Kotlin `Dispatchers.IO` 协程/线程池切换写入时极易触发 `IOException: Write end dead` 导致 TCP 连接秒断；且 64KB 管道写满会阻塞单一 TUN 读取循环导致全机所有 DNS/TCP 流量死锁。**必须替换为线程安全、非阻塞/背压可控的并发缓冲队列**（严禁继续使用 `PipedInputStream`/`PipedOutputStream`）。
     - 检查 TCP 握手与数据传输全流程：`SYN-ACK` MSS 选项、初始窗口与窗口通告（Window Scale / `windowSize`）、客户端乱序分段（当前 `if (tcp.seqNum == expectedSeq)` 直接丢包且不缓存重排）、重传/重复 ACK、半关闭 `FIN`（client FIN 不应立刻杀掉 server→client 剩余下行数据）、`RST` 清理、`serverSeq` 与 `clientAck` 并发同步与 32 位回绕。
     - 检查分片/大包（如 Chrome/Android 14+ Post-Quantum TLS 1.3 ClientHello > 1400B 跨多个 TCP 分段、`peekBuf = 2048` 截断等）是否导致 `TlsSniParser` 失败或直通流丢失数据。
  2. **TUN 文件描述符读写、IPv4/IPv6 路由与校验和缺陷**（`AdGodVpnService.kt`、`TunPacketEngine.kt`、`IpPacket.kt`）：
     - 核查 `VpnService.Builder` 配置：无公网 IPv6 的国内 Wi-Fi/蜂窝网络下强制 `addAddress("fd12:...")` + `addRoute("::", 0)` + `addDnsServer("fd12:...")` 是否导致系统与 App 走 IPv6 黑洞断网（需按设备实际网络或安全策略处理 IPv6 路由/回落，且正确处理 `setUnderlyingNetworks` / `setMetered(false)`）。
     - 核查 `FileInputStream(pfd.fileDescriptor)` 与 `FileOutputStream(pfd.fileDescriptor)` 并发读写、单次 `write()` 必须整包写入一个完整 IP 包、读取异常恢复与退出清理。
     - 逐字节审计 `IpPacketCodec` 的 IPv4 Header Checksum、TCP/UDP 伪首部校验和（含 IPv6 32-bit length 伪首部、奇数长度 payload 补零、IPv4 IP Options `ihl > 20`、IPv6 Extension Headers、UDP checksum=0 规则、TCP Flags 与 Data Offset）。
  3. **DNS 解析死循环 / 上游失败 / `OkHttpClient` 泄漏与 Android 私人 DNS 冲突**（`DnsUpstreamClient.kt`、`DnsPipeline.kt`、`UdpRelayTable.kt`）：
     - 核查每次 DNS 查询是否重复新建 `OkHttpClient`（线程/连接池泄漏耗尽 FD）以及 `bootstrapIp`、`protect(socket)`、`alidns-doh` 不可达或超时时的回落机制（如 DoH 失败是否快速回落至稳定上游/系统可用路径，避免全机 DNS 全返 `SERVFAIL` 断网）。
     - 核查 `UdpRelayTable` 对 DNS（含 IPv4/IPv6 虚拟 DNS IP 与 53 端口）和普通 UDP NAT（如 QUIC/UDP 443、NTP、游戏/音视频 UDP）的 `protect(socket)`、地址族匹配（IPv4 vs IPv6 `DatagramSocket`）、回包源/目的端口与校验和。
     - 核查 `LocalHttpMitmProxy.kt` / `TcpConnectionHandler.kt`：`tunnelRaw` 与 `outboundDialer.dial` 在已有真实目的 IP (`dstIp`) 时不应依赖 SNI 域名重新做不可靠 DNS 解析（防止 DNS 解析失败或被污染导致直通 TLS/TCP 建连失败）；核查 `pipeBidirectional` 半关闭逻辑，确保单向 EOF 不提前强杀反向正在传输的响应数据；核查 `AppFirewallEvaluator` 默认策略不会误拦截未命中策略的应用或系统进程（如 `packageName == ""`）。
  4. **排除自环与代理冲突模式核查**：
     - 核查 `addDisallowedApplication(packageName)`、`protect()` 在所有直连/上游/DoH/DoT/DoQ/UDP Socket 上的覆盖率，杜绝任何未 `protect()` 的出站连接打回 TUN 形成死循环。
     - 若检测到系统/第三方代理或本地网络变更（Wi-Fi ↔ 移动数据切换），确保连接不卡死。
- **明确改动范围**（仅限 `android/` 与 `docs/sync/reports/android.md`；零新增高风险重型依赖，保留 `android/gradle.properties`）：
  - `android/app/src/main/java/com/adgod/android/service/AdGodVpnService.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/*`（`IpPacket.kt`、`TunPacketEngine.kt`、`TunTcpBridge.kt`、`UdpRelayTable.kt`）
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/*`（`LocalHttpMitmProxy.kt`、`OutboundDialer.kt`、`AppFirewallEvaluator.kt`、`TlsSniParser.kt`）
  - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/*`（`DnsUpstreamClient.kt`、`DnsPipeline.kt`）
  - `android/core-net/src/test/kotlin/com/adgod/core/net/*`（新增全面包级端到端单测与回归测试）
- **跨端契约对齐**：遵循 [PROTOCOL.md](../PROTOCOL.md) §1、§2、§6.2/§6.3（确保不破坏 `AdGod Home` 自签 DoH/DoT/DoQ、WebDAV、规则与统计口径）。
- **验收标准**：
  1. 在回执中清晰列出**定位到的每一个具体断网根因**（精确到文件、行号与复现机理）及对应修复方案。
  2. 新增高覆盖度 `:core-net` 包级端到端 JVM 测试，真实模拟 TUN 原始 IPv4/IPv6 数据包收发，至少覆盖：
     - TCP 三次握手（含客户端带 MSS/Window Scale/Timestamp Options 的 SYN）、跨线程写入（验证无 `PipedInputStream` 写端死亡）、乱序分段重排、大载荷（> 128KB）双向传输、客户端先 `FIN` 半关闭后仍完整接收服务端下行响应、以及直接透传 TLS（含分片 ClientHello）访问本地真实回环 HTTPS/TCP 服务器；
     - 独立校验和验证器校验生成的 IPv4/IPv6 IP/TCP/UDP 包校验和 100% 合法；
     - UDP DNS 拦截与转发（含上游超时/失败容错与非 DNS UDP NAT 双向收发）；
     - `AppFirewallEvaluator` 对未知/系统包名（`""` / `"android"`）默认放行不误杀。
  3. 全量运行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 failed，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）。
  4. 若宿主机连接了 `adb` 设备/模拟器可额外做实机冒烟；若无连接则明确注明。
  5. 在 `docs/sync/reports/android.md` 顶部按 `[T-20261228-01]` 写入详尽回执并向总控回报。
- **构建与版本要求**：重新构建 `android/app/build/outputs/apk/debug/app-debug.apk` 并验证 `:app:compileReleaseKotlin`；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）；保留 `android/gradle.properties`。

## [T-20261227-08] 全面修复 Android 闪退缺陷并按官网 AdGuard for Android v4 风格统一视觉与图标
- **状态**：VERIFIED（2026-12-27 总控抽查验收通过）
- **优先级**：P0
- **前置依赖**：无（需同时完成并验证工作区内未完工的 `[T-20261227-06]` WebDAV 备份改动，确保全工程编译与单测绿色）
- **目标与背景**：用户实测反馈安卓端存在三大核心问题：
  1. **图标与其他两端不一致**：当前 `ic_launcher_foreground.xml` / `ic_launcher_background.xml` 为反色设计（满绿方底 + 白盾牌 + 绿对勾），与桌面端（`src-tauri/icons/128x128.png`）、Home 端（`home/web/src/icons.ts`）以及官网 AdGuard 标志性的「绿盾白勾」完全相反；应用内仍使用通用 Material `Icons.Filled.Shield`。
  2. **设计语言与桌面端/官网不一致**：当前 UI 偏粗重 Material 3 卡片模板（18dp 粗边框卡片堆叠、彩色方块图标底、圆形盾牌按钮、Material 默认底部椭圆指示器），缺乏桌面端与官网 AdGuard for Android v4.x（v4.16）极简扁平、发丝分割线、大号胶囊主开关、5 Tab 底部短绿线指示条等核心语言。
  3. **多处高发闪退（“随便点几下就闪退了”）**：总控全量只读审计定位到 **10 类明确崩溃根因**，必须全部根治并补齐防御测试。
- **官网视觉参考截图（可调用 `read_file` 直接查看核对）**：
  - Home 深色/浅色：`C:/Users/VOS-User/.gemini/antigravity/brain/ffd4c3e9-49e8-484e-884b-41d7817b99bd/browser_sandbox/screenshots/step_66_shot_1.png`、`step_102_shot_1.png`、`step_22_shot_1.png`
  - Protection：`.../step_22_shot_2.png`
  - App Management：`C:/Users/VOS-User/.gemini/antigravity/brain/28df52ea-52ba-474b-a60c-db92d1f4b2c1/browser_evidence/ffd4c3e9-49e8-484e-884b-41d7817b99bd/final_step_170.png`
  - Statistics 深色/浅色：`.../step_66_shot_2.png`、`step_44_shot_2.png`
  - Settings 列表规范：`.../step_56_shot_1.png`
- **明确改动范围**（仅限 `android/`；同步收尾并验证 `[T-20261227-06]` 已有改动，严禁改版本号）：
  ### 一、P0 闪退根治（必须全部落实）
  1. **根除 `ForegroundServiceDidNotStartInTimeException` & 后台 `startService` 崩溃**（`AdGodApp.kt`、`AdGodVpnService.kt`、`BootCompletedReceiver.kt`）：
     - 彻底移除 `updateSettingsAndReload()` 与 `restoreWebDavBackup()` 中调用 `ContextCompat.startForegroundService(context, Intent(ACTION_RELOAD_RULES))` 的危险代码！改为在 `AppContainer` 中持有活服务引用（如 `@Volatile var activeVpnService: AdGodVpnService?` 或 `WeakReference`），当服务在运行中时直接进程内刷新通知，零 `startForegroundService` 调用。
     - `stopProtectionService()` 禁止在服务未运行或后台状态下调用 `context.startService(ACTION_STOP)`（Android 8+ 抛 `IllegalStateException`）；改为优先通知活服务自行停止并回退 `runCatching { context.stopService(...) }`。
     - `AdGodVpnService.onStartCommand()` 中所有可能通过 `startForegroundService` 进入的分支（`ACTION_START`、`ACTION_PAUSE_TOGGLE`、`ACTION_RELOAD_RULES`）均必须安全确保 `startForegroundCompat(...)`；`startActiveMode()` 失败（如 `builder.establish() == null` 或 `SecurityException`）时必须重置 `protectionEnabled = false`、清理 `stopForeground(STOP_FOREGROUND_REMOVE)` 并 `stopSelf()`，防止 `protectionEnabled` 残留 `true`。
     - `registerSystemMonitors()` / `syncNetworkFlags()` 中 `cm.getNetworkCapabilities(cm.activeNetwork)` 必须包裹 `runCatching`（规避 Android 11 OEM `SecurityException`）；`updateNotification()`、`startProtectionService()`、`BootCompletedReceiver` 均包裹 `runCatching` 防止 Android 12+/14+ `ForegroundServiceStartNotAllowedException` / `SecurityException`。
  2. **根除 HTTPS 过滤页主线程同步生成 RSA-2048 证书与 BouncyCastle 冲突崩溃**（`HttpsFilteringScreen.kt`、`RootCaManager.kt`）：
     - 禁止在 Compose `remember { mutableStateOf(caManager.status()) }` 中同步执行 `RootCaManager.status()`！改为 `LaunchedEffect(Unit)` + `withContext(Dispatchers.IO)` + `runCatching`，提供加载态与错误兜底 UI；`regenerate()` 与 `exportCertDer()` 同样移至 `Dispatchers.IO` 并兜底；`KeyChain.createInstallIntent()` 启动包裹 `runCatching` 并给提示。
     - 加固 `RootCaManager.kt`：在 Android 环境若 `BouncyCastleProvider` 遇到 JCA 冲突或损坏 PEM 文件，具备容错回退与重新生成能力，严禁向 UI 抛未捕获异常。
  3. **根除 Android 8–10 SQLite 语法崩溃与主线程数据库阻塞**（`StatsSqlStore.kt`、`AdGodNavHost.kt`、`AndroidSqliteExecutor.kt`）：
     - `minSdk = 26`（Android 8–10 内置 SQLite 3.19–3.22，不支持 SQLite 3.24+ 的 `ON CONFLICT(...) DO UPDATE`！）。将 `StatsSqlStore.record()` 中的 4 张表 `ON CONFLICT ... DO UPDATE` 全部改为全版本 SQLite 3.x 兼容的事务内 `INSERT OR IGNORE ...` + `UPDATE ...`（保持统计语义、公司分类解析优先级与现有单测 100% 一致）。
     - 包裹 `StatsSqlStore.record()` / `initSchema()` 异常容错（数据库锁/损坏绝不拖垮流量转发线程或 `Application.onCreate()`）。
     - 将 `AdGodNavHost.kt` 中的 `statsStore.queryBundle(selectedRange)` 与 `statsStore.clear()` 全部移出主线程（使用 `LaunchedEffect` + `Dispatchers.IO`）。
  4. **根除启动 OOM 与全端 `LazyColumn` 重复 Key 崩溃**（`InstalledAppsRepository.kt`、`AppManagementScreen.kt` 及所有含 `LazyColumn` 的页面）：
     - 移除 `InstalledAppsRepository.loadAllApps()` 启动时全量解码 200+ 应用 `pm.getApplicationIcon(info)` 的高内存开销（`InstalledAppInfo` 避免常驻全部 Drawable），并对返回列表按 `packageName` 去重（`distinctBy { it.packageName }`），彻底防止双开/工作资料设备上重复包名崩溃。
     - 审查并加固**全应用所有 `LazyColumn` 的 `items(..., key = ...)`**（`AdBlockerScreen`、`DnsProtectionScreen`、`AppManagementScreen`、`FilteringLogScreen`、`BrowsingSecurityScreen`、`HttpsFilteringScreen`、`SettingsScreen` / `ProxyConflictScreen`、`StatisticsScreen`），确保即使配置导入/合并出现重复项也绝对不会触发 Compose `IllegalArgumentException: Key ... was already used`。
  5. **根除导航栈与双击崩溃**（`AdGodNavHost.kt`、`MainActivity.kt`）：
     - `NavHost` 永远保持 `startDestination = "home"`，非空 `initialRoute`（如通知栏点击 `filtering_log`）通过 `LaunchedEffect(initialRoute)` 安全跳转，确保返回栈底永远存在 `"home"`。
     - 底部导航切换采用 `launchSingleTop = true`、`restoreState = true`、`popUpTo(navController.graph.findStartDestination().id) { saveState = true }`，移除危险的 `popUpTo("home") { inclusive = true }`。
     - 提供统一的 `navigateSafe` 与 `popBackSafe`（仅在 `previousBackStackEntry != null` 时出栈），防止快速连点导致空栈白屏或崩溃。
     - `MainActivity.kt` 中所有 `ActivityResultLauncher.launch(...)`（VPN 授权、通知权限、导出/导入文件）及 `AppCompatDelegate.setApplicationLocales(...)` 全部包裹 `runCatching`，无文档管理器/权限组件时以 Toast 提示绝不闪退。
  6. **根除图表零高度、滑块高频重载与 TUN 协程异常**（`TimelineChart.kt`、`StealthScreen.kt`、`TunPacketEngine.kt`、`UdpRelayTable.kt`、`WebDavBackupSection.kt`）：
     - `TimelineChart` 绘制前强制校验 `if (size.width <= 1f || plotH <= 1f) return@Canvas`，防 `Brush.verticalGradient` 零/负高度崩溃。
     - `StealthScreen` 的 `Slider`（`thirdPartyCookieTtlMinutes`）值夹紧到 `0f..180f`，拖动期间仅更新本地态并在 `onValueChangeFinished` 提交；`customUserAgent` 改为本地编辑 + 失焦/保存按钮提交，避免每帧/每字触发全量规则重载。
     - `TunPacketEngine` 与 `UdpRelayTable` 报文处理与 `DatagramSocket()` 创建全部 `runCatching` 兜底。
     - `WebDavBackupSection.kt` 中 `formatBytes` 显式使用 `Locale.US`。

  ### 二、图标三端统一（绿盾白勾）
  1. 重绘 `ic_launcher_foreground.xml`、`ic_launcher_background.xml`、新增 `ic_launcher_monochrome.xml`（并在 `mipmap-anydpi-v26/ic_launcher.xml` 与 `ic_launcher_round.xml` 注册 `<monochrome>`），同步精修 `ic_shield_tile.xml`：
     - 背景：纯净 `#FFFFFF`（浅中性纯白，彻底告别满绿方底）。
     - 前景：官方 AdGuard 柔和圆顶弧边盾牌几何（`#67B279` → `#589968` 竖向渐变填充）+ 居中圆角粗白色对勾 `#FFFFFF`（留足 Adaptive Icon 安全区 66/108 居中比例）。
  2. 新增可复用品牌徽标组件 `AdGodBrandLogo`（在 `HomeScreen` 顶栏、`OnboardingScreen` 及关于区统一使用同一「绿盾白勾」矢量绘制，暂停态可平滑过渡到中性灰 `#8A9099`，彻底替换通用 `Icons.Filled.Shield`）。

  ### 三、高仿官网 AdGuard for Android v4.x（v4.16）并对齐 Desktop/Home 视觉体系
  1. **色彩与主题（`Theme.kt`）**：对齐 `PROTOCOL.md` §2（Light 画布 `#FFFFFF` / 次级表面 `#F4F5F6` / 分割线 `#EFEFEF` / 主文字 `#222426` / 次文字 `#757575`；Dark 画布 `#1B1D20` / 次级表面 `#272A2F` / 分割线 `#2D3136` / 主文字 `#F3F4F6` / 次文字 `#9CA3AF`；主绿 `#67B279` → `#589968`，语义色红 `#E05A47` / 琥珀 `#E59A38` / 紫 `#A78BFA`）。
  2. **核心组件重构（`CommonComponents.kt`）**：
     - 实现官方标志性 **`AdGodHeroSwitch`**（水平大号胶囊主开关 `~84dp × 44dp`，开启时绿色渐变轨道 + 白色悬浮圆钮内嵌绿色 `✓`，暂停时灰轨左滑，启动中圆钮内展示紧凑加载指示器，配平滑动画）。
     - 实现官方风格 **`AdGodSwitch`**（纤薄胶囊开关，绿轨 `#67B279` / 灰轨 `#B8BFC7` + 白色圆钮）替代粗重默认 Material 3 Switch。
     - 实现扁平发丝分割线行 **`AdGodListRow`**（左侧 `24dp` 绿色轻描边图标 + 中间主/副标题 + 右侧 `AdGodSwitch` 或细右箭头 `>` + 底部 `1dp` 发丝分割线）与居中图标页头 **`AdGodScreenHeader`**（对齐官网 `Protection` / `App management` / `Statistics` / `General` 风格）。
     - 实现扁平填充圆角搜索框 **`AdGodSearchBar`**（`#F2F3F5` / `#272A2F`，`10dp` 圆角，无厚重描边）。
  3. **5 Tab 官方底部导航栏（`AdGodNavHost.kt`）**：
     - 升级为官网 AdGuard for Android v4.16 同款 **5 Tab**：**主页**（Home）、**防护**（Protection）、**应用管理**（App management，2×2 几何图标）、**统计**（Statistics，饼图图标）、**设置**（Settings，齿轮图标）。
     - 纯平背景 + 顶部 `1dp` 发丝分割线；激活 Tab 图标变 `#67B279` 且底部边缘居中展示标志性**绿色短圆角指示条**（`28dp × 3dp`），彻底移除 Material 3 默认椭圆底色胶囊。
  4. **五大主屏与全部子页全面重排**：
     - **`HomeScreen.kt`**：左上 `AdGodBrandLogo` + 粗体 `AdGod` 字标、右上绿描边「过滤日志」「更新规则」图标；上部居中 5 枚轻描边核心模块快捷图标（广告拦截 / 跟踪保护 / DNS 保护 / 浏览安全 / HTTPS 过滤 — 绿色开启/灰色关闭，点击切换或进入）；中央带极柔和翠绿径向光晕的标题「保护已开启/已暂停」+ 副标题 + **`AdGodHeroSwitch`** + 紧凑防冲突状态胶囊；底部 `24h` 概览区配 2 张官网同款并排轻阴影白/深灰摘要卡片（左侧绿饼图 + 绿字「节省流量」、右侧红橙双向图标 + 红橙字「已拦截总计」，点击跳转统计页）。
     - **`ProtectionScreen.kt`**：居中粗体标题 + 扁平发丝分割线列表（广告拦截、DNS 保护、跟踪保护、浏览安全、HTTPS 过滤、代理防冲突与网络、实时过滤日志），彻底去掉 `AppManagement` 伪开关与厚重卡片壳。
     - **`AppManagementScreen.kt`**：升级为一级 Tab，居中绿 2×2 图标 + 标题 + 副标题 + 扁平搜索框 + 紧凑筛选芯片 + 发丝分割线列表（支持搜索/筛选/底部面板策略编辑；仍兼容从其他入口进入）。
     - **`StatisticsScreen.kt`**：居中绿饼图图标 + 标题 + 居中时间范围切换（`24h` / `7d` / `30d` / `全部`）+ 右上日志/清空操作；按官网结构分区呈现「请求统计」（3 列红/琥珀/灰大数字 + 水平分段进度条 + `实时过滤日志 >` 入口）、「流量与 DNS 统计」+ 安全折线趋势图 + 「应用 / 公司 / 域名」扁平排行列表。
     - **`SettingsScreen.kt` & `WebDavBackupSection.kt` & 全部子页**：统一扁平列表行、绿描边图标、搜索筛选、自定义胶囊开关与圆角按钮风格；并**确保 `[T-20261227-06]` WebDAV 云端备份与恢复功能完整可用且视觉完全融入新设计语言**（品牌名严格 `AdGod` / `AdGod for Android`）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §2（视觉与图标）、§4、§6.3、§10（WebDAV）。
- **验收标准**：
  1. 补充/更新 JVM 单测：覆盖 `StatsSqlStore` 兼容 SQLite 3.x 的 `INSERT OR IGNORE + UPDATE` 往返与分类优先级、以及 `[T-20261227-06]` 全部 `:core-model` / `:core-net` WebDAV 测试（确保 0 failed，测试总数较基线 30 项明显增长）。
  2. 全量执行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 错误，`HS_ERR_COUNT=0`）。
  3. 核验编译产物 `android/app/build/outputs/apk/debug/app-debug.apk`（`aapt2 dump badging` 确认 `versionCode='10001'`、`versionName='1.0.1'`、`application-label:'AdGod'`，且图标资源正常打包），以及所有主页面 `@Preview` 正常编译。
  4. 在 `docs/sync/reports/android.md` 顶部写入 `[T-20261227-08]` 回执（如同步完成 `[T-20261227-06]` 也一并写明 `[T-20261227-06]` 状态与单测明细），并直接向总控主对话回报摘要。
- **构建与版本要求**：重新构建 `android/app/build/outputs/apk/debug/app-debug.apk` 并验证 `:app:compileReleaseKotlin`；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）；保留 `android/gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置。

## [T-20261227-06] Android 端新增 WebDAV 云端备份与恢复
- **状态**：VERIFIED（2026-12-27 总控抽查验收通过，随 T-20261227-08 一并验证交付）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §10，与 Desktop / Home 并行开发）
- **目标与背景**：为 `AdGod for Android` 增加完整的 WebDAV 云端备份与恢复能力，与桌面端和 `AdGod Home` 共享 Schema v1 目录与可选端到端 `PBKDF2-HMAC-SHA256 + AES-256-GCM` 加密信封，支持自动定时备份、同端保留策略清理与局域网自签 TLS 证书。
- **明确改动范围**（仅限 `android/`；零新增外部 Gradle 依赖，保留 `android/gradle.properties`）：
  1. **`android/core-model/`**：
     - 向后兼容扩展 `AppSettings` 新增 `val webdav: WebDavSettings = WebDavSettings()`（字段对齐 `PROTOCOL.md` §10.1）。
     - 新建 `WebDavModels.kt` 定义 `WebDavSettings`、`WebDavRemoteBackup`、URL/目录归一化校验、纯文件名解析与防穿越校验。
     - 确保 `CrossPlatformConfigCodec.exportToSchemaV1` 绝不含 `webdav` 凭据，`importFromSchemaV1` 保留本机 `webdav` 设置（以及既有 `adGodHome` / `appPolicies` / `outboundProxy` / `https` 隔离保护）。
  2. **`android/core-net/`**：
     - 新建 `WebDavCrypto.kt`：使用 JDK/Android 标准 `SecretKeyFactory("PBKDF2WithHmacSHA256")` + `Cipher("AES/GCM/NoPadding")`（`GCMParameterSpec(128, nonce)`）实现完全对齐 §10.3 的加密/解密信封（16B salt、`200000` 迭代、12B nonce、AAD `"adgod-backup-v1"`、密文+16B tag 标准 Base64）。
     - 新建 `WebDavClient.kt`：基于现有 `OkHttpClient` 与 `InsecureTlsHelper`，实现 `PROPFIND`（Depth 1）、递归 `MKCOL`、`PUT`、`GET`、`DELETE`、Basic Auth、多命名空间 XML 解析、同端保留策略清理（仅删旧 `android` 备份）。
  3. **`android/app/`**：
     - 在 `AdGodApp.kt`（`AppContainer`）注入 `WebDavClient` 与防重入后台定时检查协程（到期自动执行备份并更新 `lastBackupAt` / `lastBackupStatus` / `lastBackupError`）。
     - 在 `SettingsScreen.kt`（可新建 `WebDavBackupSection.kt` 组件）与 `AppStrings.kt` 实现完整中英双语 WebDAV 备份与恢复 UI（品牌名 `AdGod for Android`、主色 `#67B279`、配置表单、密码遮罩、可选加密密码、自动备份开关+间隔小时+保留份数、测试连接、立即备份、云端备份列表含来源端与加密徽章、恢复/删除二次确认及加密密码输入弹窗）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4 与 §10（含 §10.3 位级互通加密信封与 §10.1 凭据隔离红线）。
- **验收标准**：
  1. 新增 `:core-model` 与 `:core-net` JVM 单测：覆盖 URL/路径/文件名校验、多命名空间 `PROPFIND` XML 解析、本地回环 mock WebDAV 全链路（`MKCOL`/`PUT`/`GET`/`DELETE`、保留策略仅清 `android`）、`WebDavCrypto` 加解密往返/错密码/篡改拒绝/迭代次数越界拒绝、凭据不写入导出载荷且恢复不覆盖本机 `webdav` 设置。
  2. 在 `e:\WorkSpace\AdGod\android` 运行 `.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` 全部通过（0 错误，`HS_ERR_COUNT=0`）。
  3. 在 `docs/sync/reports/android.md` 顶部按 `[T-20261227-06]` 写入回执，并直接向总控主对话回报摘要。
- **构建与版本要求**：构建更新 `android/app/build/outputs/apk/debug/app-debug.apk` 并校验 Release Kotlin 编译；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）。

## [T-20261227-04] 修复 .adgod-home.json 空 clientId (null) 与缺省 proto 回退兼容
- **状态**：VERIFIED（2026-12-27 总控子代理交付抽查验收通过）
- **优先级**：P1
- **前置依赖**：无（基于 `[T-20261227-01]` 与 `[T-20261227-03]` 跨端验收抽查发现）
- **目标与背景**：总控对 Home `client_import.rs` 与 Android `AdGodHomeImport.kt` 并排审计发现 3 处跨端联调边界问题：
  1. 当用户在 `AdGod Home` 留空 `ClientID` 导出 `.adgod-home.json` 时，Home 按 `Option<String>` 序列化为 `"clientId": null`；而 Android `AdGodHomeImportProfile.clientId` 为非空 `String` 且 `Json` 未开启 `coerceInputValues = true`，反序列化会抛 `SerializationException`。
  2. `parseDeepLink` 在 `proto` 缺省（空串）且 `doh` 缺失（如仅提供 `dot` 或 `udp`）时直接默认 `DnsProtocol.DOH`，未按 `PROTOCOL.md` §6.3 顺序 `doh -> dot -> doq -> udp` 回退。
  3. `detectImportKind` / `parseAnyHomeInput` / `parseProfileJson` 未剥离可能存在的 UTF-8 BOM（`\uFEFF`）。
- **明确改动范围**（仅限 `android/`）：
  1. `android/core-model/src/main/kotlin/com/adgod/core/model/AdGodHomeImport.kt`：
     - `Json` 配置开启 `coerceInputValues = true`（并对 JSON `"clientId": null` 等空值容错，缺省/null 回退 `"android-phone"`）。
     - `parseDeepLink` 与 `parseProfileJson` 在 `proto` 未指定时，按实际存在的端点顺序 `doh -> dot -> doq -> udp` 自动选择默认协议。
     - `detectImportKind`、`parseAnyHomeInput`、`parseDeepLink`、`parseProfileJson` 统一先剥离前导 `\uFEFF`（UTF-8 BOM）与首尾空白。
  2. `android/core-model/src/test/kotlin/com/adgod/core/model/AdGodHomeImportTest.kt`：补充 3 项单元测试，分别覆盖 Home 生成的 `"clientId": null` `.adgod-home.json`、缺省 `proto` 仅含 `dot`/`udp` 的深链回退、含 UTF-8 BOM 的 `.adgod-home.json`。
- **跨端契约对齐**：严格对齐 [PROTOCOL.md](../PROTOCOL.md) §6.3（与 Home `client_import.rs` 实际输出 100% 互通）。
- **验收标准**：
  1. 全模块 Gradle JVM 单测（`:core-model:test`、`:core-engine:test`、`:core-data:test`、`:core-net:test`、`:app:testDebugUnitTest`）全部通过（0 failed，较基线新增 >= 3 项用例）。
  2. `:app:assembleDebug` 与 `:app:compileReleaseKotlin` 通过（0 错误），保留 `android/gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置。
  3. 在 `docs/sync/reports/android.md` 顶部按 `[T-20261227-04]` 写回执，并直接向总控主对话回报完成摘要。
- **构建与版本要求**：更新 `android/app/build/outputs/apk/debug/app-debug.apk`；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）。

## [T-20261227-03] Android 端适配 adgod://home 深度链接与一键导入 AdGod Home
- **状态**：VERIFIED（2026-12-27 总控抽查验收通过；跨端 JSON 空字段边界已单列 [T-20261227-04]）
- **优先级**：P1
- **前置依赖**：无（契约已写入 `PROTOCOL.md` §6.2 / §6.3，与 Home / Desktop 并行开发）
- **目标与背景**：配合 `AdGod Home` 新增的离线二维码与「一键导入到 AdGod for Android」功能，使 Android 端支持 `adgod://home?...` 深度链接冷/热唤起、粘贴导入链接或导入 `.adgod-home.json` 文件，并修复当前 `AdGodHomeConfig` / `AdGodHomeProbe` / `DnsUpstreamClient` 在非标准 DoH 端口、ClientID、HTTPS 与局域网自签 TLS 证书上的兼容缺口。
- **明确改动范围**（仅限 `android/`）：
  1. **数据模型与协议解析**（`android/core-model/`）：
     - 向后兼容扩展 `DnsServerPreset`（新增 `val allowInsecureTls: Boolean = false`）与 `AdGodHomeConfig`（新增 `val apiUrl: String = ""`、`val clientId: String = "android-phone"`、`val dohUrl: String? = null`、`val allowInsecureTls: Boolean = false`；保留既有字段及默认值确保旧配置无损反序列化）。
     - 修复 `AdGodHomeConfig.buildEndpoint()`：`DOH` 优先使用 `dohUrl`（支持 `https://host:port/dns-query` 与 `http://host:port/dns-query`），当 `clientId` 非空且路径以 `/dns-query` 结尾时自动拼接 `/<urlEncode(clientId)>`（防重复拼接）；`DnsSettings.activeServer()` 透传 `allowInsecureTls`。
     - 新建 `AdGodHomeImport.kt` 实现 `AdGodHomeImportProfile` 与 `AdGodHomeImportParser`：严格按 `PROTOCOL.md` §6.3 解析 `adgod://home?...` URI 与 `.adgod-home.json`（`"type": "adgod-home-connect"`），并校验协议白名单（拒绝 `javascript:` / `file:`、校验 `v <= 1` 与 `cid` 字符集）。
  2. **局域网探测、自签 TLS 与规则拉取**（`android/core-net/`）：
     - 升级 `AdGodHomeProbe.kt`：支持完整 `apiUrl`（`http://` 与 `https://`）及多候选地址回退探测；按需启用 `allowInsecureTls`（仅在 `allowInsecureTls == true` 时启用受控自签信任 `TrustManager` + `HostnameVerifier`）；`AdGodHomeInfo` 补齐 `initialized`、`authRequiredForStats`、`doqSupported` 字段；新增 `fetchPortableConfigV1(config)` 调用 `GET <apiUrl>/api/v1/config/export`（带可选 Bearer Token 与 `allowInsecureTls`）。
     - 升级 `DnsUpstreamClient.kt`：在 `resolveDoh`（`OkHttpClient`）、`resolveDot`（自定义 `SSLContext` `SSLSocketFactory`）和 `resolveDoq`（`QuicClientConnection.Builder.noServerCertificateCheck()`）三处统一尊重 `server.allowInsecureTls`，确保局域网 `AdGod Home` 一键生成的自签证书可实际跑通加密 DNS。
  3. **Deep Link 注册与确认弹窗 UI**（`android/app/`）：
     - `AndroidManifest.xml`：在 `MainActivity` 添加 `ACTION_VIEW` + `DEFAULT` + `BROWSABLE` 的 `<intent-filter>` 匹配 `android:scheme="adgod"`、`android:host="home"`。
     - `MainActivity.kt`：在 `onCreate` 与 `onNewIntent`（因 `singleTop` 模式）捕获 `adgod://home?...` Intent 并以响应式状态传入 `AdGodRootApp`；同时升级 `importConfigLauncher`，导入 `.json` 时自动识别 `"type": "adgod-home-connect"` 走 Home 导入确认弹窗，`"schemaVersion": 1` 保持走 Schema v1 导入。
     - 新建 `AdGodHomeImportDialog.kt` 并挂载于 `AdGodNavHost.kt`：**严禁静默生效**；展示服务端名称、API 地址、`DoH / DoT / DoQ / UDP` 协议切换芯片、最终 DNS 端点预览、可编辑 ClientID、Token 脱敏标识、允许自签 TLS 开关、「探测状态」按钮、可选勾选「同时同步 Home 过滤规则（Schema v1）」及「确认一键导入并启用」按钮（写入 `AdGodHomeConfig(enabled = true)` 并开启 `dns.enabled = true`；勾选同步时拉取 `/api/v1/config/export` 并通过 `CrossPlatformConfigCodec.importFromSchemaV1` 合并规则，保留本机 `adGodHome` / `appPolicies` / `outboundProxy` / `https`）。
     - 升级 `DnsProtectionScreen.kt` 与 `AppStrings.kt`：在 `AdGod Home` 卡片中增加「粘贴导入链接 / 导入配置文件」入口，并补全 API 地址/端口、ClientID、Token、自签 TLS 开关展示与编辑（探测成功后自动回填发现的 `dnsAddresses`）。
- **跨端契约对齐**：严格遵循 [PROTOCOL.md](../PROTOCOL.md) §4、§6.2、§6.3（含确认弹窗与协议白名单安全红线）。
- **验收标准**：
  1. 新增 JVM 单测：`:core-model` 覆盖 `AdGodHomeImportParser`（URI / JSON / 非法协议 / `clientId` 拼接 / 向后兼容旧配置反序列化）；`:core-net` 覆盖 `AdGodHomeProbe`（HTTP / 自签 HTTPS / Bearer Token / `fetchPortableConfigV1`）与 `DnsUpstreamClient` `allowInsecureTls` 测试。
  2. 全模块 Gradle JVM 单元测试（`:core-model:test`、`:core-engine:test`、`:core-data:test`、`:core-net:test`、`:app:testDebugUnitTest`）全部通过（0 failed）。
  3. `:app:assembleDebug` 与 `:app:compileReleaseKotlin` 均通过（0 错误），保留 `android/gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置。
  4. 在回执 `docs/sync/reports/android.md` 顶部按 `[T-20261227-03]` 汇报改动清单、单测通过数与 APK 路径/字节大小。
- **构建与版本要求**：构建 `android/app/build/outputs/apk/debug/app-debug.apk` 并校验 Release Kotlin 编译；**严禁修改版本号**（保持 `1.0.1` / `versionCode = 10001`）。
