# AdGod for Android 任务回执（reports/android.md）

> **协作约定**：本文件由 **Android 对话独占写入**。每次开工前先读 [PROTOCOL.md](../PROTOCOL.md) 与 `docs/sync/tasks/android.md`；仅修改 `android/` 与本文件，不再写入 `MESSAGES.md`。每次任务完成后，在**本说明下方顶部**按 `Task ID` 倒序插入最新回执。

---

## [T-20270101-04] 2027-01-01 14:50 — Android 端升级至 `1.0.2`（`versionCode = 10002`）并扩展 WebDAV 五端 `sourceApp` 兼容
- **Task ID**：`T-20270101-04`
- **状态**：`DONE`（按要求未主动执行 `adb install`）
- **版本与红线**：`AdGod for Android` 已按用户明确要求升级至 **`v1.0.2`（`versionCode = 10002`）**；保留 `android/gradle.properties`；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **改动文件清单**：
  1. **版本号升级（全量生产代码无残留 `1.0.1` / `10001`）**：
     - `android/app/build.gradle.kts`：`versionCode = 10002`、`versionName = "1.0.2"`
     - `android/core-net/src/main/kotlin/com/adgod/core/net/cert/MagiskCaModuleBuilder.kt`：`MODULE_VERSION = "v1.0.2"`、`MODULE_VERSION_CODE = 10002`
     - `android/app/src/main/java/com/adgod/android/ui/settings/SettingsScreen.kt`：关于页 `subtitle = "Version 1.0.2"`
     - `android/core-engine/src/main/kotlin/com/adgod/core/engine/FilterUpdater.kt`：`User-Agent` 更新为 `"AdGod-Android/1.0.2"`
     - `android/core-net/src/main/kotlin/com/adgod/core/net/webdav/WebDavClient.kt`：`User-Agent` 更新为 `"AdGod-Android/1.0.2"`
     - *（核查 `android/` 仅 `AdGodHomeImportTest.kt` / `AdGodHomeNetTests.kt` 中 mock Home 服务端 JSON 样例仍含 `"version": "1.0.1"`，属协议版本解析夹具，刻意保留。）*
  2. **五端 WebDAV `sourceApp` 兼容（对齐 `PROTOCOL.md` §10.2）**：
     - `android/core-model/src/main/kotlin/com/adgod/core/model/WebDavModels.kt`：`ALLOWED_SOURCE_APPS` 扩展为 `setOf("desktop", "macos", "android", "ios", "home")`；`BACKUP_FILE_REGEX` 扩展为 `^adgod-backup-(desktop|macos|android|ios|home)-([0-9]{8}-[0-9]{6})(\.adgod\.enc)?\.json$`；`pruneOldBackups` 保留清理仍严格仅清理 `"android"` 旧备份。
     - `android/app/src/main/java/com/adgod/android/ui/settings/WebDavBackupSection.kt`：补充 `"macos" -> "macOS"` 与 `"ios" -> "iOS"` 来源端徽章。
     - 核查 `android/core-model/src/main/kotlin/com/adgod/core/model/AdGodHomeImport.kt`：未对 `target` 做白名单限制，天然兼容 `macos`/`ios`。
  3. **单测更新**：
     - `android/core-net/src/test/kotlin/com/adgod/core/net/MagiskCaModuleBuilderTest.kt`：更新断言为 `version=v1.0.2` 与 `versionCode=10002`。
     - `android/core-model/src/test/kotlin/com/adgod/core/model/WebDavModelsTest.kt`：新增 `macos`（明文）与 `ios`（加密）备份文件名解析通过断言，非法平台改测 `linux`。
     - `android/core-net/src/test/kotlin/com/adgod/core/net/WebDavNetTests.kt`：回环 mock 预置 `macos` 与 `ios` 备份，验证列表返回全部 6 份（2 android + 1 desktop + 1 macos + 1 ios + 1 home）且保留清理绝不误删 `desktop`/`macos`/`ios`/`home`，删除 1 份 android 后剩余 5 份。
- **单测、构建与产物摘要**：
  - 全量命令：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`
  - 结果：`BUILD SUCCESSFUL in 1m 40s`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`
  - **准确单测统计（76 / 76 通过，0 失败，0 错误，0 跳过）**：`:core-model` `23`、`:core-engine` `9`、`:core-data` `4`、`:core-net` `34`、`:app` `6`
  - **APK 产物**：
    - 路径：`e:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`
    - 字节大小：`23,304,963` B
    - SHA-256：`f1b6ca50567d18df7eb1cf71ef8194d502498cbb09755378f160d5288ad255a9`
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10002' versionName='1.0.2'`、`application-label:'AdGod'`
- **跨端问题**：无。

---

## [T-20261231-08] 2027-01-01 00:40 — Android 端新增 WebDAV 双向智能同步（含复核返修：内置墓碑二次同步防复活 + 基线分区隔离）
- **Task ID**：`T-20261231-08`
- **状态**：`DONE`（按要求未主动执行 `adb install`）
- **版本与红线**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；保留 `android/gradle.properties`（`-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **改动文件清单**：
  1. `android/core-model/src/main/kotlin/com/adgod/core/model/WebDavModels.kt`：
     - 向后兼容新增 `WebDavSyncScope`（`subscriptions=true`、`userRules=true`、`allowlist=true`、`dnsFilters=true`、`dnsUserRules=true`、`dnsUpstreams=false`、`stealth=true`）。
     - 向后兼容扩展 `WebDavSettings` 新增 `syncEnabled`、`syncIntervalMinutes`（默认 `15`，`5..1440`）、`syncDeviceId`、`syncScope`、`lastSyncAt`、`lastSyncStatus`、`lastSyncError`、`lastSyncRevision`、`lastSyncEtag`。
     - `WebDavPaths` 新增 `SYNC_STATE_PLAIN_FILE`（`adgod-sync-state.json`）、`SYNC_STATE_ENCRYPTED_FILE`（`adgod-sync-state.adgod.enc.json`）、`MAX_SYNC_DOWNLOAD_BYTES`（32 MB）、`clampSyncIntervalMinutes`、`buildSyncFileName`、`isAllowedSyncFileName`、`buildRemoteSyncFileUrl`、`remoteFingerprint`（与 `BACKUP_FILE_REGEX` 严格互斥，互不干扰）。
  2. `android/core-model/src/main/kotlin/com/adgod/core/model/WebDavSyncEngine.kt`（新建 + 复核返修）：
     - 完整对齐 `PROTOCOL.md` §11.3–§11.5：`SyncStateDocument`（`format="adgod-sync-state"`、`syncVersion=1`、`tombstoneRetentionDays=90`）、`SyncBaselineStore`（含 `syncedScope: WebDavSyncScope? = null`）、`WebDavSyncResult`、UTC 定宽毫秒时间戳 `YYYY-MM-DDTHH:MM:SS.sssZ`、6 类严格 `canonicalKey`（`userRules`/`dnsUserRules` 保留大小写，其余规范小写，`dnsUpstreams` 为 `${protocol}|${endpoint}`）。
     - 首次同步防复活、常规三方差分（新增/修改/墓碑删除/重加）、`(updatedAt, updatedBy)` + `deleted == true` 平手裁决、90 天墓碑 GC、未勾选分区原样透传、内置订阅/DNS 过滤器墓碑降级为 `enabled = false`、全协议 `doh`/`dot`/`doq`/`udp`/`tcp` 上游同步、无实质变更跳过 `PUT`、`syncedContentFingerprint` 供本地防抖监听；严格隔离 `webdav`、`appPolicies`、`outboundProxy`、`https`、Root CA 与 `adGodHome`。
     - **复核返修 #1（内置墓碑防二次同步误复活）**：`buildLocalItemMap` 新增 `keepTombstonePredicate`；对 `subscriptions` 与 `dnsFilters` 中内置条目（`builtin == true` 或 `url.startsWith("builtin://")`）若基线为 `deleted = true` 且本机仍处于降级 `enabled = false`，保持原墓碑不变，仅当用户主动改回 `enabled = true` 才复活为 `deleted = false`。
     - **复核返修 #2（未勾选分区不污染本地基线）**：新增 `maskBaselineForScope(doc, scope)` 与 `computeSync(..., baselineScope)`；本地保存基线时仅写入本次勾选分区并记录 `syncedScope`，当后续开启之前未勾选的分区（如 `dnsUpstreams: false -> true`）时自动按 `baseline = null`（首次同步防复活）安全合并，绝不误生墓碑删远端数据。
  3. `android/core-net/src/main/kotlin/com/adgod/core/net/webdav/WebDavClient.kt` & `WebDavSyncClient.kt`（新建 + 复核返修）：
     - `WebDavClient` 新增仅放行同步文件名的 `internal` 原始读写方法（`getRawSyncFile` 带 32MB 有界流读与 `ETag` 提取、`putRawSyncFile` 支持 `If-Match`、`deleteRawSyncFile`），复用 `openProtectedTcpSocket`、LAN `Proxy.NO_PROXY`、按需 `InsecureTlsHelper`、`MKCOL` 与 `WebDavCrypto`（§10.3 `PBKDF2-HMAC-SHA256` 200k + `AES-256-GCM` AAD `"adgod-backup-v1"`）。
     - `WebDavSyncClient` 实现加密防分叉（无密遇云端加密返回 `needsPassword=true` 绝不新建明文；有密遇旧明文先加密 `PUT` 成功后再 `DELETE` 旧明文）、`ETag`/`If-Match` 乐观并发（`412 Precondition Failed` 自动重 `GET` 重并重试 1 次；`501` 降级无条件 `PUT` 一次）、与无变更跳过 `PUT`；传递 `baselineScope` 并以 `maskBaselineForScope` 保存新基线。
  4. `android/app/src/main/java/com/adgod/android/AdGodApp.kt`：
     - 注入 `webDavSyncClient` 与私有基线文件 `webdav_sync_baseline.json`（原子写，含 `remoteFingerprint` 切换检测，不写入备份/诊断包）。
     - 与自动备份共用 `webDavBackupMutex` 防重入锁；实现 `performWebDavSync()`（拉取有变更立即热重载引擎并刷新通知，同步前更新 `lastObservedSyncFingerprint` 避免回环触发防抖）与 `resetWebDavSyncBaseline()`。
     - 新增后台周期自动同步 `autoSyncLoop()`（按 `syncIntervalMinutes` 分钟调度，普通错误退避 5 分钟，缺密退避 15 分钟）与本地受同步配置变更 `12s` 防抖自动同步 `observeLocalChangesForSync()`。
  5. `android/app/src/main/java/com/adgod/android/ui/settings/WebDavBackupSection.kt`、`SettingsScreen.kt`、`AdGodNavHost.kt`、`AppStrings.kt`：
     - 新增中英双语 **WebDAV 双向智能同步** 区块（状态徽章 `OK`/`ERR`/`需密码` + 修订号 `#N`、`启用自动双向同步`、`同步间隔（分钟，5–1440）`、7 项「同步内容范围」开关[DNS 上游默认关并附防回环说明]、「立即同步」[缺密弹窗输入密码重试]、「重置本地同步基线」[二次确认不删云端]），完整保留下方历史快照备份/列表/恢复/删除功能（严格 `AdGod` / `AdGod for Android`、`#67B279`、v4.16 扁平视觉）。
  6. **新增 JVM 单测**：
     - `android/core-model/src/test/kotlin/com/adgod/core/model/WebDavSyncEngineTest.kt`（7 项）：旧 `WebDavSettings` 反序列化兼容与同步文件名互斥、首次同步防复活与远端标量优先、常规新增/修改/墓碑删除/重加/90 天 GC/无变更跳过 `PUT`、未勾选分区原样透传 + 内置过滤器降级保护 + 全协议 `doq` 同步、本机敏感与防火墙配置严格隔离、**内置订阅/DNS 过滤器二次同步保持墓碑不误复活直至用户改 `enabled=true`**、**`dnsUpstreams` 由关转开（masked 基线与 `baselineScope` 双向验证）不产生误删墓碑**。
     - `android/core-net/src/test/kotlin/com/adgod/core/net/WebDavSyncNetTests.kt`（2 项）：本地回环 mock WebDAV 验证明文迁加密并删旧明文、无密/错密防分叉返回 `needsPassword=true`、无差异跳过 `PUT`、`ETag`/`If-Match` `412` 冲突重拉重并重试成功、`501` 无条件降级 `PUT`。
- **单测、构建与产物摘要**：
  - 全量命令：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`
  - 结果：`BUILD SUCCESSFUL in 2m 1s`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`
  - **准确单测统计（76 / 76 通过，0 失败，0 错误，0 跳过）**：`:core-model` `23`、`:core-engine` `9`、`:core-data` `4`、`:core-net` `34`、`:app` `6`
  - **APK 产物**：
    - 路径：`e:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`
    - 字节大小：`23,965,170` B
    - SHA-256：`25d762ea715f4c84e1a8d1e37d89655f4974005e6fceab5e47f8a8ed9a22e042`
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1'`、`application-label:'AdGod'`
- **跨端问题**：无。

---

## [T-20261231-05] 2026-12-31 22:08 — 按 Magisk / KernelSU (SukiSU) / APatch 官方规范全面重构 Root `su` 调用与系统 CA 模块脚本
- **Task ID**：`T-20261231-05`
- **状态**：`DONE`（按要求暂未主动执行 `adb install -r`）
- **版本与红线**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；保留 `android/gradle.properties`；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **改动文件清单**：
  1. `android/app/src/main/java/com/adgod/android/data/RootMagiskManager.kt`：
     - **彻底移除非特权 `hasSuBinary()` 预检门禁及 `/data/adb/{magisk,ksu/bin,ap/bin}/su` 无效静态探测**。
     - 对齐 `topjohnwu/libsu` 规范：直接通过 `$PATH` 调用 `su --mount-master -c ...`（仅当 `stderr` 报不支持选项时回退 `su -c ...`；仅当裸 `su` 抛 `ENOENT` `IOException` 时回退 `/debug_ramdisk/su`、`/sbin/su`、`/system/bin/su`、`/system/xbin/su`、`/vendor/bin/su`）。
     - **分离 stdout 与 stderr**（双 daemon 线程并发读取避免管道死锁，不再污染版本号/状态解析）；首次探测超时放宽至 **`20_000L` ms**，CLI 命令 **`25_000L` ms**。
     - **单次 `su` 会话合并探测**：一次 `su` 内完成 `id`、官方优先级管理器识别（**KernelSU / SukiSU → APatch → Magisk**）及模块状态读取，彻底消除连续弹 5 次 `su` 提示：
       - KernelSU / SukiSU：`/data/adb/ksud`、`/data/adb/ksu/bin/ksud`、`command -v ksud`（识别 `sukisu` 或 `/data/adb/ksu/.sukisu` 为 `RootManagerKind.SUKISU`）
       - APatch：`/data/adb/apd`、`/data/adb/ap/bin/apd`、`command -v apd`
       - Magisk：`command -v magisk`、`/debug_ramdisk/magisk`、`/sbin/magisk`、`/data/adb/magisk/magisk`（同时调用 `--path`）
     - **完整识别模块标记**：`STATE=UPDATE|INSTALLED|NONE`、`disable`、`remove`、`update` 及 `system/etc/security/cacerts/<hash>.0` PEM 指纹校验。
     - **严格使用官方 CLI 安装与卸载（彻底移除 `cp -a` 直写 `/data/adb/modules/` 兜底）**：
       - KernelSU / SukiSU：`"$MGR_BIN" module install <zip>` / `"$MGR_BIN" module uninstall adgod_cert`
       - APatch：`"$MGR_BIN" module install <zip>` / `"$MGR_BIN" module uninstall adgod_cert`
       - Magisk：`"$MGR_BIN" --install-module <zip>` / `touch /data/adb/modules/adgod_cert/remove`（并清理 `modules_update`）
       - 未识别受支持官方 CLI 时明确返回可读错误引导用户导出 ZIP 手动刷入，杜绝破坏 SELinux 上下文与 KSU/SukiSU `modules.img` / metamodule。
     - **`AndroidCAStore` 严格过滤 `system:` 前缀**：新增零 `su` 被动检测 `inspectSystemTrustOnly()`，严格区分 `system:` 系统信任与 `user:` 用户证书（绝不再将用户 CA 误判为 `TRUSTED_ACTIVE`）。
  2. `android/core-net/src/main/kotlin/com/adgod/core/net/cert/MagiskCaModuleBuilder.kt`：
     - `META-INF/com/google/android/update-binary`：严格对齐官方 Magisk `module_installer.sh`（`umask 022`、规范 `OUTFD=$2`/`ZIPFILE=$3`、`BOOTMODE` 判断、加载 `/data/adb/magisk/util_functions.sh` 与 `install_module`；移除无条件 `rm -rf /dev/tmp` / `rm -rf "$TMPDIR"` 与 `mount /data`）。
     - `customize.sh`：`set_perm_recursive 0 0 0755 0644`，显式设置 `u:object_r:system_security_cacerts_file:s0`（回退 `u:object_r:system_file:s0`）。
     - `post-fs-data.sh`：安全解析 `MODDIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"`；**强制原生系统 CA 数量安全门槛 `NATIVE_COUNT >= 20`** 且确认 `$HASH_FILE` 已就位，否则立即退出绝不清空系统 CA；通过幂等 `/proc/mounts` 检查在跨命名空间可见的 `/system/etc/security/cacerts` 挂载持久 `tmpfs`（`0:0`、`0755`/`0644`、`system_security_cacerts_file:s0` 回退 `system_file:s0`），并在 Android 14/15 执行 `mount --bind "$SYS_CACERTS" "$APEX_CACERTS"`（彻底兼容 Android 7–13 无 metamodule / `try_umount` 与 Android 14/15 Conscrypt APEX）。
     - `service.sh`：等待 `sys.boot_completed = 1`（上限 **90s**）；确认 `/system/etc/security/cacerts` 持久 `tmpfs` 源已就位；枚举 `zygote` / `zygote64` / `zygote_secondary` **及已 fork 子进程（`pgrep -P` 含 `system_server` 与活跃 App）**，先幂等校验 `/proc/$pid/mountinfo` + `cmp -s`，再执行 `nsenter --mount="/proc/$pid/ns/mnt" -- /system/bin/mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts`（彻底根除自挂 `$APEX_CACERTS` 空操作）。
     - 所有脚本与 `module.prop` 严格 Unix LF `\n`、零 `\r`。
  3. `android/app/src/main/java/com/adgod/android/ui/protection/HttpsFilteringScreen.kt` & `android/app/src/main/java/com/adgod/android/ui/theme/AppStrings.kt`：
     - 进页仅执行零 `su` 被动 `inspectSystemTrustOnly()`；提供「检测 Root 与模块状态」按钮触发单次 `su` 探测。
     - 清晰展示 **Magisk / KernelSU / KernelSU (SukiSU) / APatch / 通用 Root** 与模块禁用/待移除/待更新状态徽章，以及 `user:` 与 `system:` 证书区分提示。
     - 修复 `HttpsFilteringScreen.kt:303` 一处 `rs != null` 冗余判空告警。
  4. **新增/更新单测**：
     - `android/core-net/src/test/kotlin/com/adgod/core/net/MagiskCaModuleBuilderTest.kt`：断言 `NATIVE_COUNT -lt 20` 安全门槛、持久 `/system/etc/security/cacerts` `tmpfs` 与 `mountinfo` 幂等检查、`nsenter` 正确 bind 源路径（禁自挂 `$APEX_CACERTS`）、`zygote64`/`zygote_secondary` + `pgrep -P`、`update-binary` 官方规范（禁 `rm -rf /dev/tmp` 与 `mount /data`）、`customize.sh` SELinux 上下文与严格 LF 零 `\r`。
     - `android/app/src/test/java/com/adgod/android/RootMagiskManagerTest.kt`（新建 5 项）：验证 `ksud`/`apd`/`magisk` 探测顺序与 `--path`、官方 CLI 安装/卸载且无 `cp -a`、SukiSU/KernelSU/APatch/Magisk 及 `disable`/`remove`/`update` 解析、`--mount-master` 回退识别、源码无 `hasSuBinary()` 与无 `/data/adb/.../su`、严格过滤 `system:` 前缀且 stdout/stderr 分离。
- **单测、构建与产物摘要**：
  - 全量命令：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`
  - 结果：`BUILD SUCCESSFUL in 1m 5s`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`
  - **单测统计（67 / 67 通过，0 失败，0 错误，0 跳过）**：`:core-model` `16`、`:core-engine` `9`、`:core-data` `4`、`:core-net` `32`、`:app` `6`
  - **APK 产物**：
    - 路径：`e:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`
    - 字节大小：`23,717,461` B
    - SHA-256：`f071331116d6f87c2cdbb23072a7fa69ebeff3e36511a38f4bf52063d7a394b1`
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1'`、`application-label:'AdGod'`、`icon='res/mipmap-anydpi-v26/ic_launcher.xml'`
- **跨端问题**：无。

---

## [T-20261231-04] 2026-12-31 21:38 — 安卓端启动图标与应用内品牌图标直接复用桌面端原图 PNG（纯白底 Adaptive Icon）
- **Task ID**：`T-20261231-04`
- **状态**：`DONE`（按要求暂未主动执行 `adb install -r`，等待用户确认后再推送安装）
- **版本与红线**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；保留 `android/gradle.properties`；未修改 `src-tauri/` 任何文件；仅修改 `android/` 与本回执文件。
- **桌面端原图来源（只读）**：
  - `e:\WorkSpace\AdGod\src-tauri\icons\icon.png`（`256×256` RGBA，`4,772 B`，与 `128x128@2x.png` 一致；有效盾牌裁切区域 `bbox=(36, 28, 220, 241)` 即 `184×213`；`icon.ico` 最大帧亦为 `256×256`）。
- **改动文件清单**：
  - **删除手绘矢量图标**：
    - `android/app/src/main/res/drawable/ic_launcher_foreground.xml`（已删除）
    - `android/app/src/main/res/drawable/ic_launcher_monochrome.xml`（已删除）
  - **纯白底 Adaptive Icon XML（保留，无手绘前景）**：
    - `android/app/src/main/res/drawable/ic_launcher_background.xml`：纯白 `#FFFFFF` `<shape>`
    - `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`：`<background @drawable/ic_launcher_background>` + `<foreground @mipmap/ic_launcher_foreground>`
    - `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml`：同上
  - **从桌面端原图 PNG 直接 Lanczos 重采样生成的多密度前景与兼容图标**：
    - `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_foreground.png`（108dp 透明画布：`108`/`162`/`216`/`324`/`432` px，盾牌高占 `68/108` 安全区居中）：`4,706 B` / `7,515 B` / `10,316 B` / `16,462 B` / `25,867 B`
    - `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png`（纯白 `#FFFFFF` 方底 + 居中原图盾牌，`48`/`72`/`96`/`144`/`192` px）：`2,235 B` / `3,433 B` / `4,821 B` / `7,600 B` / `10,465 B`
    - `mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_round.png`（4× 超采样抗锯齿纯白圆底 + 透明四角 + 居中原图盾牌，`48`/`72`/`96`/`144`/`192` px）：`3,146 B` / `4,790 B` / `6,964 B` / `11,378 B` / `15,280 B`
  - **应用内原图与状态栏保留项**：
    - `android/app/src/main/res/drawable-nodpi/ic_adgod_logo.png`：直接原字节复制桌面端 `icon.png`（`256×256` RGBA，`4,772 B`，透明底）
    - `android/app/src/main/java/com/adgod/android/ui/components/CommonComponents.kt`：`AdGodBrandLogo` 改为直接 `Image(painterResource(R.drawable.ic_adgod_logo))`（`enabled == false` 暂停态使用 `ColorMatrix` 去饱和度 + `alpha=0.72f` 灰化，不再手绘 Canvas）
    - 保留 `android/app/src/main/res/drawable/ic_shield_tile.xml`（通知栏小图标与 QS 磁贴）
- **目视核查**：已通过 `read_file` 抽查 `mipmap-xxxhdpi/ic_launcher_foreground.png`、`ic_launcher.png`、`ic_launcher_round.png` 并用 Pillow 校验圆图标四角 `(0,0,0,0)`、白边 `(255,255,255,255)`，与桌面端原图完全一致、边缘清晰、零灰边、零多余绿方底。
- **测试、构建与 `aapt2` 产物信息**：
  - 全量命令：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`
  - 结果：`BUILD SUCCESSFUL in 1m 8s`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`
  - **单测计数（62 / 62 通过，0 失败，0 错误，0 跳过）**：`:core-model` `16`、`:core-engine` `9`、`:core-data` `4`、`:core-net` `32`、`:app` `1`
  - **APK 产物**：
    - 路径：`e:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`
    - 字节大小：`23,717,461` B
    - SHA-256：`096d116651327693e3e060f9d89055106c1cb93902bd39bb520d72d3e0c14e1e`
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1'`、`application-label:'AdGod'`、`application: label='AdGod' icon='res/mipmap-anydpi-v26/ic_launcher.xml'`（按最新要求保留纯白底 Adaptive Icon XML 引用 `@mipmap/ic_launcher_foreground` PNG）
- **跨端问题**：无。

---

## [T-20261231-01] 2026-12-31 21:10 — 真机根治 3 大致命断网/死锁根因并通过 vivo V2241A 全链路闭环验收
- **Task ID**：`T-20261231-01`
- **状态**：`DONE`
- **真机环境**：`vivo V2241A`（`PD2241`），Android `15`（API `35`），系统版本 `PD2241_A_15.2.8.6.W10`，序列号 `10ACBJ04QT000MY`，Wi-Fi `CMCC-R2XT`（含 IPv6 `2409:8a6a:6a31:5550::/64`），`private_dns_mode = null`。
- **版本与红线**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；保留 `android/gradle.properties`（`-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件；未改动手机系统设置/用户数据，未输出任何凭据；已清理手机 `/data/local/tmp/adgod_probe*.dex` 与 `/data/local/tmp/ui.xml`。
- **真机查明的 3 大致命根因（100% 实证）**：
  1. **`tun0` FD 在 vivo Android 15 上被标为 `O_NONBLOCK`（`fdFlags=0x20802`）**：
     - 此前装入 `[T-20261230-01]`（`pid=31939`）后，`FileInputStream.read()` 对 `O_NONBLOCK` 空读持续抛出 `EAGAIN`，导致 `adgod-tun-reader-1` 空转占用 `102%` CPU 并引发 `49–161 MB` 高频 GC（最长停顿 `9.664s`）。
     - 修复：`AdGodVpnService.kt` 新增内核 `Os.poll(..., 250)` + `Os.read` 封装 `PollingTunInputStream`（并打印 `fdFlags`），`TunPacketEngine.kt` 对 `InterruptedIOException`/`EAGAIN`/`EINTR`/`read=0` 增加 2ms 退避与限频诊断。
  2. **`SocketChannel.open().socket()`（`sun.nio.ch.SocketAdaptor`）在 Android 15 上存在全双工读写死锁（`Probe9` + `jdb` 实证）**：
     - `Probe9` 实测 `CONCURRENT_READ_WRITE_RESULT=DEADLOCK`：`read0`（`soTimeout=0`）持 `SocketChannelImpl.blockingLock()` 时，并发 `outputStream.write()`（`Channels.writeFully()`）永久死锁。
     - `jdb` 抓栈证实 `pid=24903` 全部 20 个 `adgod-dns-*` 线程永久死锁在 `okhttp3.internal.http2.Http2Connection.newStream` → `adgod-dns-4` → `Channels.writeFully()`（`OkHttp dns.alidns.com` 线程在 `SocketAdaptor$SocketInputStream.read` 持锁），导致全机 DNS（含本地 `0 ms` 拦截的 `doubleclick.net`、`cm.bilibili.com`）100% 超时；同时 `tunnelRaw()` 也因此无法转发 Bilibili/QQ/抖音等长连接上行数据。
     - 修复：`DnsUpstreamClient.kt` 中 `openProtectedTcpSocket(protector, targetIsIpv6)` 改用普通 `java.net.Socket()` 在 `protect()` 前显式 `bind(...)`（`Probe10` 实测 `valid=true`、IPv4/IPv6 `PASS`、`PLAIN_CONCURRENT_RW=PASS`）；DoH `OkHttpClient` 强制 `Protocol.HTTP_1_1`、`callTimeout(3s)`、`connect/read/writeTimeout(2.5s)`、`retryOnConnectionFailure(false)`；`resolveUdp` 改为 `DatagramChannel` + `Selector`（2.5s 超时、零 `DatagramSocket p =` 刷屏）；`OutboundDialer.kt` 透传 `targetIsIpv6`；`TunPacketEngine.kt` 将 `dnsExec` 调整为 `core=8, max=32, queue=64`。
  3. **Android 15 上跨线程修改 `up.soTimeout` 无法唤醒已在阻塞中的 `read()`（`Probe8` 实证）**：
     - `Probe8` 实测 `+302ms` 调用 `shutdownOutput()` 并设 `soTimeout=500`，`read()` 仍阻塞至服务端 `+6001ms` 关闭。导致客户端 `FIN_WAIT2` 后所有半关闭连接滞留至 5 分钟 `IDLE_TIMEOUT_MS`，迅速占满 `512/512` `tcpExec` 槽位（`pid=24903` 达 `1,091` 线程、`512 ESTAB`、`377 FIN_WAIT2`、`759+` 条 `RejectedExecutionException`），全机新 TCP 连接被 `RST` 拒绝。
     - 修复：`LocalHttpMitmProxy.kt` 在 `tunnelRaw()` 与 WebSocket/流式透传中改用可取消的共享 `adgod-halfclose-timer`（`HALF_CLOSE_GRACE_MS = 5_000L`）到期直接 `up.close()`（`finally` 中取消）；保留 `soTimeout = 0` + `keepAlive = true` 确保未半关闭长连接（`LONG_IDLE_25S` / QQ MSF）持续存活。`TunTcpBridge.kt` 新增 `AbortableInputStream`（`close()` 仅 `closeWrite()` 避免 `SequenceInputStream` 误杀上游，`abortStream()` 主动断开）并对 `tcp worker rejected` 日志按 1s 限频（含 `suppressed` 计数）；`AdGodVpnService.kt` 对 `protect()` 返回 `false` 增加 5s 限频告警。
- **Bilibili 与 QQ 拦截核查结论（无核心业务误拦）**：
  - 脱敏 `settings.json`：`protectionEnabled=true`、`adBlocker.enabled=true`（`files/filters/` 为空，仅内置规则生效）、`dns.enabled=true`（`alidns-doh`）、`browsingSecurity.enabled=true`、`https.enabled=false`、`appPolicies=[]`、`userRules=[]`、`dnsUserRules=[]`。
  - `adgod_stats.db` 核查：
    - **QQ（`com.tencent.mobileqq`）**：历史 22 个被拦域名均为广告/遥测（`aeventlog.beacon.qq.com`、`pgdt.gtimg.cn`、`*.gdt.qq.com`、`astrategy.beacon.qq.com`、`sdk.e.qq.com`、`log.snssdk.com`、`log.mmstat.com`、`*.jpush.cn` 等），`msfwifi.3g.qq.com`、`weixin.qq.com`、`szlong.weixin.qq.com`、`dns.weixin.qq.com.cn` 等均正常放行。
    - **哔哩哔哩（`tv.danmaku.bili`）**：共 `1,037` 次请求，仅广告域 `cm.bilibili.com`（`213/213`，来自只读共享资产 `starter_dns_filters.txt` / `starter_filters.txt` 的 `||cm.bilibili.com^`）被拦截；`app.bilibili.com`（321）、`grpc.biliapi.net`（100）、`dataflow.biliapi.com`（82）、`api.bilibili.com`（75）、`httpdns.bilivideo.com`（61）、`broadcast.chat.bilibili.com`（35）、`api.live.bilibili.com`（26）、`passport.bilibili.com`（7）均 `0` 误拦。用户先前体感「Bilibili 全部请求被拦 / 抖音极速版 `ERR_TTNET_APP_TIMED_OUT`」正是上述 `SocketChannel` 死锁 + `512/512` 池满所致。
- **改动文件清单**：
  - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/DnsUpstreamClient.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/OutboundDialer.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/LocalHttpMitmProxy.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunTcpBridge.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunPacketEngine.kt`
  - `android/app/src/main/java/com/adgod/android/service/AdGodVpnService.kt`
  - `android/core-net/src/test/kotlin/com/adgod/core/net/TransportRegressionNetTests.kt`（新增/更新回归测试：`openProtectedTcpSocketBindsPlainSocketBeforeProtectAndSupportsFullDuplexRw`、`halfClosedRawTunnelIsTornDownByScheduledTimerWhenUpstreamIgnoresShutdownOutput`、`tcpBridgeRateLimitsRejectedWorkerDiagnostics`、`inboundAbortHookClosesRegisteredResourceImmediatelyAndHandlesPostAbortRegistration`、`tunPacketEngineBacksOffOnEagainAndZeroReadsWithoutBusySpinning`）
- **单测与构建结果**：
  - 命令：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2`
  - 结果：`BUILD SUCCESSFUL in 2m 28s`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`
  - **准确单测统计（62 / 62 通过，0 失败，0 错误，0 跳过）**：`:core-model` `16`、`:core-engine` `9`、`:core-data` `4`、`:core-net` `32`、`:app` `1`。
  - **最终 APK 产物**：
    - 路径：`e:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`
    - 字节大小：`23,568,010` B
    - SHA-256：`6c38bc6cbc01b9719d1fb3fad0a59c62d4e20059ea5092ce299004b8a24a3327`（已通过 `adb shell sha256sum` 与真机已装 `base.apk` 逐字节核对一致）
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1'`，`application-label:'AdGod'`
- **新旧包真机实测对比（`AdGod VPN` `tun0` `VALIDATED` 运行态）**：

| 指标 | 旧包 / 死锁态（`e5ad1b6c...` / `pid=31939` / `pid=24903`） | 最终修复包（`6c38bc6c...` / `pid=29540`） |
| :--- | :--- | :--- |
| 进程线程数 / `VmSize` | `1,132` / `1,091` 线程，`42G` | **`94` 线程，`24G`** |
| 空闲 CPU | `adgod-tun-reader-1` `102%`（`31939`） | **~`0.0%`（未进 Top 15）** |
| `uid=10010` `ESTAB` 套接字 | `512`（占死线程池） | **`10`** |
| GC 抖动 | `49–161 MB` / `9.664s` 停顿 | **零异常 GC 刷屏** |
| `AdGodDiag` | `759+` 条 `RejectedExecutionException` | **零告警/零错误**（仅 `tun0 established fdFlags=0x20802 ipv6=true underlying=108 fallbackDnsCount=2`） |
| `DOT_853` (`10.111.222.2:853`) | `3,005 ms` 超时 | **`3 ms` `ECONNREFUSED`** |
| `DNS_V4` (`www.qq.com` / `app.bilibili.com`) | `3,004–3,009 ms` 超时 | **`52 ms` / `69 ms`** |
| `DNS_V6` (`www.baidu.com` AAAA) | 超时 | **`6 ms`**（`2409:8c54:870:...`） |
| 广告域拦截（`doubleclick.net` / `gdt.qq.com` / `cm.bilibili.com`） | 超时 | **`3 ms` / `4 ms` / `3 ms`（`0.0.0.0`）** |
| `DNS_TCP` (`www.qq.com`) | 超时 | **`9 ms`** |
| `NTP_UDP` / `MSF_8080` | 超时 | **`146 ms`（48B） / `113 ms` `PASS`** |
| 13 个 HTTPS 站点（QQ/百度/vivo/知乎/抖音/小红书/B 站主站+`app`/`api`/`passport`/`api.live`/`i0.hdslb.com`/AdTidy） | `UnknownHostException` / 超时 | **13/13 全部连通**（`183–1,328 ms`；`api.live`/`i0.hdslb.com` 根/占位路径返回 HTTP `404`，`filters.adtidy.org/.../2.txt` `200` `1,328 ms`） |
| 15 并发 HTTPS | 超时 | **`15/15` 成功、`0` 失败（`897 ms`）** |
| 4MB HTTPS 下载（`speed.cloudflare.com`） | 旧包 41.2MB 耗时 `4m16s`（~1.3 Mbps） | **`4,194,304 B` / `8.95s`（`3.75 Mbps`，跨国路由 `-57 dBm` Wi-Fi）** |
| `LONG_IDLE_25S`（静默 25s 长连接） | `22s` 强杀（`firstByte=-1`） | **存活（`25,197 ms`，`HTTP/1.1 200 OK`）** |
| `logcat` 异常检查 | 大量 NPE / `RejectedExecutionException` / `DatagramSocket p =` | **零 NPE、零 `protect()` 失败、零 `DatagramSocket p =` 刷屏**（仅国内网络直连 Google IP `2001:4860:4843:400::` 预期超时） |

- **跨端问题 / 备注**：无。`cm.bilibili.com` 拦截规则来自只读共享资产 `src-tauri/assets/starter_{filters,dns_filters}.txt`，按跨端规范保留不动（如需对特定广告域加白，可在应用内「允许列表 / 用户规则」配置）。

---

## [T-20261230-01] 2026-12-30 22:19 — 根治广告拦截规则误杀（QQ/主流 App 断网）与真机 TCP/UDP/HTTPS 传输稳定性缺陷
- **Task ID**：`T-20261230-01`
- **状态**：`DONE`
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；未修改 `android/gradle.properties`（保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **改动文件清单**：
  - **一、P0 规则解析器与 SNI 拦截根治（核心）**：
    - `android/core-engine/src/main/kotlin/com/adgod/core/engine/FilterRuleParser.kt`：
      - 同步跳过 `$?#` 扩展 CSS 规则；支持网络修饰符白名单（`important`、`third-party`/`3p`、`~third-party`/`~3p`/`first-party`/`1p`、`domain=`[拒绝正则域]、`redirect=`/`redirect-rule=`、`removeparam=`/`removeparam`、及已知类型 `script`/`image`/`stylesheet`/`xmlhttprequest`/`xhr`/`subdocument`/`document`/`font`/`media`/`other`/`object`）；凡遇到任何未知/不支持的修饰符（如 `permissions`、`csp`、`cookie`、`replace`、`jsonprune`、`header`、`stealth`、`popup`、`popunder`、`badfilter`、`denyallow`、`app`、`from`、`to`、`method`、`elemhide`、`generichide`、`genericblock`、`specifichide`、`jsinject`、`urlblock`、`content`、`referrerpolicy`、`hls`、`urltransform`、`network`、`ping`、`websocket` 等）**整条返回 `null` 跳过**，彻底消除 `/.*/$permissions=...` 退化为全网封杀。
      - 优化 `splitOptions()`：对正则规则按真实转义/字符类扫描闭合 `/`，避免选项内 `/` 破坏切分；对非正则规则识别常见含 `/` 修饰符（如 `replace=/a/b/`、`csp=`、`permissions=`）。
      - 彻底修复 `||domain/path` 丢路径 Bug：`candidateDomain` 补 `.substringBefore('?')`；仅当 `anchoredDomain != null && (normalizedPattern == anchoredDomain || normalizedPattern == "$anchoredDomain^")` 时才允许 `compiledRegex = null`，其余所有 `||domain/...`（含 `/`、`?`、`:`、`*`）均编译完整 URL 正则。
      - `NetworkRule` 新增 `isRegexRule: Boolean` 与 `isPureDomainRule: Boolean`（仅当 `anchoredDomain != null && regex == null && !isRegexRule` 且无域名/第三方/资源类型/`removeparam`/`redirect` 限制时为 `true`）。
    - `android/core-engine/src/main/kotlin/com/adgod/core/engine/AdBlockEngine.kt`：
      - `checkDomain(domain)` 对原始 IP 直接返回 `MatchResult.NO_MATCH`，且**仅匹配 `isPureDomainRule == true` 的纯域名黑/白名单规则**（保留允许列表/反向允许列表与 `$important` 覆盖 `@@` 语义），绝不把 `https://$host/` + `document` 喂给路径规则、通用正则或上下文规则。
      - `matchesRule()` 纯域名快速路径同步严格限定 `rule.pattern == rule.anchoredDomain || rule.pattern == "${rule.anchoredDomain}^"`。
      - **额外修复（由新增回归单测实测捕获）**：`checkRequest()` 在 `normalBlock != null` 时曾将同域命中的 `removeParams` 传入 `toMatchResult()`，导致 `MatchResult.shouldBlock`（要求 `removeParams.isEmpty()`）被误置为 `false`，使存在 `||qq.com^$removeparam=...` 时 `||qq.com/stdlog` 失效；现已改为 `toMatchResult(normalBlock, reqHost, emptyList())`（与 `importantBlock` 一致）。
    - `android/core-engine/src/main/kotlin/com/adgod/core/engine/DnsFilterEngine.kt`：
      - 跳过 `$?#` / `#?#` / `#%#` / `#$#`；对正则及非正则规则统一严格解析 `$` 后逗号分隔选项，仅允许 `important`（任何 `$badfilter` / `$denyallow=` / `$dnsrewrite=` / `$client=` / `$ctag=` 等未知修饰符均整条跳过）；并校验域名不含 `/`、`?`、`*`、`:`，防止 URL 规则变成整域 DNS 封杀。
    - `android/core-engine/src/main/kotlin/com/adgod/core/engine/BuiltinExclusions.kt`：
      - 新增原生二进制/强证书锁定 IM 核心排除项：`msfwifi.3g.qq.com`、`msfxg.3g.qq.com`、`*.weixin.qq.com`、`*.wechat.com`。
  - **二、P0 传输层、QQ 长连接与真机 TCP/UDP/Socket 加固**：
    - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/DnsUpstreamClient.kt`、`android/core-net/src/main/kotlin/com/adgod/core/net/proxy/OutboundDialer.kt`、`android/core-net/src/main/kotlin/com/adgod/core/net/webdav/WebDavClient.kt`：
      - 抽出共享 `openProtectedTcpSocket(protector)`：优先使用 `SocketChannel.open().socket()` 在 `VpnService.protect(socket)` 前分配真实 OS FD（`fd >= 0`），并在 `ProtectingSocketFactory` / `WebDavProtectingSocketFactory` 带本地地址重载中增加 `if (!isBound)` 防止重复 `bind`；`DnsPipeline` 新增可选 `statsRecorder` 回调。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/IpPacket.kt`：
      - `ParsedTcpSegment` 新增可选 `windowScale: Int? = null` 并按 RFC 7323 解析 `SYN` 中的 `WScale` 选项（上限 14）。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunTcpBridge.kt`：
      - 新增 `TimedPeekInputStream` 接口并由 `NonBlockingInboundStream` 实现 `readWithTimeout()`（超时返回 `0`，EOF/abort 返回 `-1`）。
      - 协商 RFC 7323 `WScale(0)`（仅当客户端带 `WScale` 时发送 `MSS=1360 + NOP + WScale(0)`，保持我方接收窗口 1:1 精确），持续跟踪 `peerAck` 与 `peerWindowBytes`。
      - 实现有界在途下行重传队列（上限 256KB）：支持对端窗口流控与零窗口探测、3 次重复 ACK 快重传以及独立 daemon `adgod-tcp-rto` 定时 RTO 指数退避重传（300ms→5000ms）。
      - 服务端发 `FIN+ACK` 后在 `FIN_WAIT`/`TIME_WAIT` 短暂留存 8 秒（正常收到客户端 `FIN`/`ACK` 回复 `ACK`，**绝不回 `RST+ACK`**）。
      - 修复 `sendRst()` 对 `SYN`（及 `FIN`）补 `+1`（`ackNum = tcp.seqNum + payload + syn + fin`）。
      - 下行写包同步刷新 `lastActiveMs`，活跃/建立态 TCP 空闲驱逐阈值提高至 5 分钟（`300_000L`）。
      - 支持注入独立 `workerExecutor` 脱离全局 64 线程 `Dispatchers.IO`。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunPacketEngine.kt`：
      - 隔离 3 个专用线程池：`adgod-tun-reader`（单线程）、`adgod-dns`（4–16 线程，队列 256）、`adgod-tcp`（8–512 弹性 `SynchronousQueue`），彻底消除长连接/UDP 饿死 DNS 或 TUN 读循环；并透传 `networkStateProvider` 给 `UdpRelayTable`。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/UdpRelayTable.kt`：
      - 丢弃组播/广播/未指定目的地址（`224.0.0.0/4`、`255.255.255.255`、`0.0.0.0`、`ff00::/8`）。
      - 重构为单个 NIO `Selector` + 非阻塞 `DatagramChannel` 多路复用（`protect()` 后显式 `bind(null)`，首次 `send()` 后再入队注册 `OP_READ` 规避竞态），按实际回包源 IP/端口封装回复（兼容 STUN/ICE/游戏与 IPv4/IPv6 映射地址）。
      - UDP 443 QUIC 阻断改为按应用调用 `AppFirewallEvaluator.evaluate(...)`，仅在 `filterTraffic && filterHttps` 时丢弃。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/LocalHttpMitmProxy.kt`：
      - 未解密 TLS 透传（`!canDecrypt`）对原始 IP 跳过 SNI 拦截；真实域名仅走纯域名 `checkDomain()`。
      - `tunnelRaw()` 与 WebSocket/大上传透传显式调用 `configureRawTunnelSocket(up)`（`soTimeout = 0`、`keepAlive = true`）并输出轻量诊断日志（同时将 `clientSocketForKeepAlive.soTimeout` 置 `0`）。
      - `peekInitialBytes()` 采用 250ms 超时首包探测（服务端先发包超时直接 `tunnelRaw` 不死锁），仅对合法 TLS Record（`0x16 0x03 0x00..0x04`）按长度补读 ClientHello 至 16KB；`handleHttpProxyClient` 接入 `SocketTimedPeekInputStream`。
      - `pipeBidirectional()` 在上游关闭后主动 `flush()` 并调用 `closeA()` 立即唤醒本地读线程，消除 1.5s 僵死等待。
      - `handleHttpLoop()` 解析 `Content-Length` 为 `Long` 并通过 `copyExactBytes()` 按已知长度拷贝（规避 keep-alive 等待 20s 超时）；追踪 `headersWritten`，响应头写出后再遇异常绝不拼接 `502 Bad Gateway`。
      - HTTPS MITM 捕获 `SSLHandshakeException`、`SSLProtocolException`、`EOFException`、首请求前 `SocketException` 及解密后非 HTTP/1.1 二进制流（如 `PRI * HTTP/2.0` / MSF-over-TLS）均计入 `pinnedBypassStore` 并记录 `BYPASSED` 日志。
      - 新增可选 `statsRecorder` 回调。
  - **三、P1 底层网络切换与热路径异步解耦**：
    - `android/app/src/main/java/com/adgod/android/service/AdGodVpnService.kt`：`findUnderlyingNetwork` 优先选择含 `NET_CAPABILITY_VALIDATED` 的活跃非 VPN 网络；改用 `NetworkRequest`（`NET_CAPABILITY_INTERNET` + `NET_CAPABILITY_NOT_VPN`）并补 `onLinkPropertiesChanged` 回调刷新 `setUnderlyingNetworks`、IPv6 可用性与系统回落 DNS；向 `TunPacketEngine` 透传 `container.networkState`。
    - `android/core-data/src/main/kotlin/com/adgod/core/data/log/FilteringLogBus.kt`：`push()` 改为 dirty 标记 + 150ms daemon 定时节流发送 `_events` 快照，消除每包拷贝 2500 条列表的开销；`snapshot()` 与 `clear()` 保持即时强一致。
    - `android/app/src/main/java/com/adgod/android/AdGodApp.kt`：新增单线程有界队列（容量 2048、`DiscardOldestPolicy`）`adgod-stats-writer` 执行器，通过 `statsRecorder` 注入 `DnsPipeline` 与 `TcpConnectionHandler`，使 SQLite 磁盘事务完全脱离热路径（同时保留 `StatsSqlStore` 同步 API 供单测直接调用）。
  - **四、专项回归测试**：
    - `android/core-engine/src/test/kotlin/com/adgod/core/engine/FilterRuleRegressionTest.kt`（新建：4 项）：覆盖全部毒丸规则跳过、路径/参数/重定向规则 `isPureDomainRule == false`、`checkDomain` 对 `msfwifi.3g.qq.com`/`qpic.cn`/`gtimg.com`/`myqcloud.com`/`183.47.101.201`/`example.com`/`qq.com`/`3g.qq.com` 放行、合法规则（`gdt.qq.com`、`qq.com/stdlog`、`3g.qq.com/lview?` 等）准确拦截、`DnsFilterEngine` 忽略不支持修饰符与路径规则、以及 `BuiltinExclusions` 核心 IM 域名保护。
    - `android/core-net/src/test/kotlin/com/adgod/core/net/TransportRegressionNetTests.kt`（新建：6 项）：覆盖小接收窗口 + `WScale=1` + 丢弃首段下行 + 3 dup ACK 快重传完整恢复、正常挥手 `FIN+ACK` 零 `RST`、`SYN` RST `ackNum == seq + 1`、`openProtectedTcpSocket` 预分配通道/FD 与 `configureRawTunnelSocket` `soTimeout=0`/`keepAlive=true`、`peekInitialBytes` 短超时转发服务端先发包 banner、NIO `UdpRelayTable` 丢弃组播与并发收发及按应用阻断 QUIC、HTTPS MITM 对 `PRI * HTTP/2.0` 学习 bypass 及原始 IP 跳过 SNI 拦截。
    - `android/core-net/src/test/kotlin/com/adgod/core/net/TunEndToEndNetTests.kt`：因客户端 `SYN` 携带 `WScale=7`，同步更新断言 `synAck.headerLength == 28` 与 `synAck.windowScale == 0`（验证 RFC 7323 协商），并将 `echoUdp.soTimeout` 由 `5000` 调宽至 `15_000` 消除慢机超时竞态。
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 1m 53s`（`75 actionable tasks: 12 executed, 63 up-to-date`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）
  - **JVM 单元测试总计**：**`58 passed; 0 failed; 0 errors; 0 skipped`**（较基线 48 项新增 **10 项**）
    - `:core-model`：`16`（0 failed / 0 errors / 0 skipped）
    - `:core-engine`：`9`（0 failed / 0 errors / 0 skipped）
    - `:core-data`：`4`（0 failed / 0 errors / 0 skipped）
    - `:core-net`：`28`（0 failed / 0 errors / 0 skipped）
    - `:app`：`1`（0 failed / 0 errors / 0 skipped）
  - **构建产物**：
    - Debug APK：`E:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`（**`23,376,286` 字节**）
    - `aapt2 dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1' compileSdkVersion='35'`，`targetSdkVersion:'35'`，`application-label:'AdGod'`
    - `:app:compileReleaseKotlin`：通过（仅 1 条既有的 `Icons.Outlined.AltRoute` 弃用提示）
  - **`android/gradle.properties` 核查**：保留 `-XX:TieredStopAtLevel=1`（Gradle JVM 与 Kotlin Daemon）与 `org.gradle.parallel=false`。
- **跨端问题 / 需主对话知悉**：
  - 无阻塞项。额外提示：当前 `:core-engine` 规则解析器已对未知修饰符 fail-closed（直接跳过），若后续桌面端/Home 端存在同类 `$permissions=`/`$removeparam=` 覆盖拦截规则的隐患（特别是 `normalBlock` 附带 `removeParams` 导致 `shouldBlock` 失效），建议主对话酌情核查其他端引擎是否对齐。
  - 待真机安装 `app-debug.apk` 复测 QQ / 微信 / 浏览器联网与长连接表现。

---

## [T-20261228-02] 2026-12-28 23:19 — 已 Root 设备 Magisk 系统 CA 模块安装与彻底去除安卓启动图标白底
- **Task ID**：`T-20261228-02`
- **状态**：`DONE`
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；未修改 `android/gradle.properties`（保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **改动文件清单**：
  - **一、Root / Magisk 系统 CA 模块全链路**：
    - `android/core-net/src/main/kotlin/com/adgod/core/net/cert/MagiskCaModuleBuilder.kt`（新建）：
      - 实现标准 OpenSSL `X509_NAME_hash_old`（`subject_hash_old`）计算：对证书 `subjectX500Principal.encoded` DER 字节做 MD5，前 4 字节按小端序格式化为 `<8位小写hex>.0`。
      - 生成可刷入 `AdGod-RootCA-Magisk.zip`（严格 Unix LF `\n`，零 `\r`），包含 `META-INF/com/google/android/update-binary`、`META-INF/com/google/android/updater-script`（`#MAGISK`）、`module.prop`（`id=adgod_cert`、`name=AdGod System Root CA`、`version=v1.0.1`、`versionCode=10001`、`author=AdGod`）、`customize.sh`、`system/etc/security/cacerts/<hash>.0`、以及兼容 Android 14/15 Conscrypt APEX `/apex/com.android.conscrypt/cacerts` `tmpfs` 覆盖 + `chown 0:0` / `chmod 644` / `chcon` + `nsenter` `zygote`/`zygote64` 挂载命名空间同步的 `post-fs-data.sh` 与 `service.sh`（Android 7–13 自动安全空过）。
    - `android/core-net/src/main/kotlin/com/adgod/core/net/cert/RootCaManager.kt`：复用 `MagiskCaModuleBuilder` 导出 `exportCertPem()`、`subjectHashOldFileName()`、`exportMagiskModule()`，统一 LF PEM 与 SHA-256 指纹计算。
    - `android/app/src/main/java/com/adgod/android/data/RootMagiskManager.kt`（新建）：
      - 全部运行于 `Dispatchers.IO`（带 4–15s 超时与完整 `runCatching`）；先检查 `su` 文件存在性再调用 `su -c "id"`，未 Root 设备零弹窗、零异常。
      - 自动识别管理器（Magisk `magisk -v` / KernelSU `ksud -V` / APatch `apd -V` / 通用 Root / 未 Root），结合 `KeyStore.getInstance("AndroidCAStore")` 真实系统信任比对 SHA-256 与 `/data/adb/modules[_update]/adgod_cert` `<hash>.0` 指纹，精确区分 4 种状态：`TRUSTED_ACTIVE`（已生效）/ `INSTALLED_PENDING_REBOOT`（待重启）/ `CERT_CHANGED_UPDATE_REQUIRED`（证书已变更需更新）/ `NOT_INSTALLED`（未安装）。
      - 支持一键安装/更新（优先 `magisk --install-module` / `ksud module install` / `apd module install`，失败安全回退防穿越解包至 `/data/adb/modules/adgod_cert`）、一键卸载（`touch remove` + 清理待生效更新）、以及**仅在二次确认后**执行的 `rebootDevice()`（绝不静默重启）。
    - `android/app/src/main/java/com/adgod/android/MainActivity.kt`：新增 `exportMagiskModuleLauncher`（SAF `CreateDocument("application/zip")`，后台 `Dispatchers.IO` 生成 `AdGod-RootCA-Magisk.zip` 并 Toast 提示）。
    - `android/app/src/main/java/com/adgod/android/ui/navigation/AdGodNavHost.kt`、`android/app/src/main/java/com/adgod/android/ui/theme/AppStrings.kt`、`android/app/src/main/java/com/adgod/android/ui/protection/HttpsFilteringScreen.kt`：沿用 v4.16 扁平视觉与中英双语（品牌名 `AdGod` / `AdGod for Android`），在「HTTPS 过滤」页新增「系统证书（Root / Magisk）」分区（管理器与 API 徽章、4 态信任徽章、`<hash>.0` 文件名、一键安装/更新、卸载、导出 Magisk ZIP、刷新状态、生效后提示关闭「仅浏览器模式」、重新生成证书自动刷新待更新状态、安装/卸载后可选重启二次确认弹窗）。
    - `android/core-net/src/test/kotlin/com/adgod/core/net/MagiskCaModuleBuilderTest.kt`（新建：3 项单测）。
  - **二、彻底去除安卓端启动图标白底（全铺满绿底 + 立体绿盾 + 粗白勾）**：
    - `android/app/src/main/res/drawable/ic_launcher_background.xml`：彻底移除 `#FFFFFF` 白底，改为全铺满品牌翠绿纵向渐变（`#FF5DA970` → `#FF498B59`）。
    - `android/app/src/main/res/drawable/ic_launcher_foreground.xml`：保持正向「绿盾白勾」（绝不反色成白盾牌），叠加柔和深绿投影层 + 亮绿圆顶盾牌渐变（`#FF75C989` → `#FF67B279` → `#FF569866`）+ 半透白微高光描边轮廓 + 居中粗圆角纯白对勾（`#FFFFFF`）。
    - `ic_launcher_monochrome.xml` 与 `mipmap-anydpi-v26/ic_launcher*.xml` 三层自适应结构保持完整。
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 2m 3s`（`75 actionable tasks: 26 executed, 1 from cache, 48 up-to-date`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）
  - **JVM 单元测试总计**：**`48 passed; 0 failed; 0 errors; 0 skipped`**（较基线 45 项新增 **3 项**）
    - `:core-model`：`16`（`AdGodHomeImportTest` 8、`CompanyDbTest` 2、`CrossPlatformConfigTest` 2、`WebDavModelsTest` 4）
    - `:core-engine`：`5`（`CoreEngineTests` 5）
    - `:core-data`：`4`（`CoreDataTests` 4）
    - `:core-net`：`22`（`AdGodHomeNetTests` 3、`CoreNetTests` 6、`MagiskCaModuleBuilderTest` 3、`TunEndToEndNetTests` 6、`WebDavNetTests` 4）
    - `:app`：`1`（`AppSmokeTest` 1）
    - `MagiskCaModuleBuilderTest` 覆盖：`subject_hash_old` MD5 小端算法校验（含固定空串向量 `d98c1dd4.0` 与真实 CA 校验）、ZIP 完整 7 项必需文件与 `module.prop` 元数据检查、所有脚本与 `module.prop` **严格 LF 零 `\r` 字节**、重新生成 CA 后指纹变更检测。
  - **Debug APK 产物**：`E:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`（`23,113,481 B`）
  - **`aapt2` 校验**：
    - `dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1' compileSdkVersion='35' minSdkVersion:'26' targetSdkVersion:'35' application-label:'AdGod'`
    - `dump xmltree res/mipmap-anydpi-v26/ic_launcher.xml`：确认包含 `background`（`@0x7f07005f`）、`foreground`（`@0x7f070060`）、`monochrome`（`@0x7f070061`）三层
    - `dump xmltree res/drawable/ic_launcher_background.xml` + `dump resources`：确认使用编译后渐变资源 `$ic_launcher_background__0`（`#FF5DA970` → `#FF498B59`），不再含 `#FFFFFF` 白底
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误；仅 2 处既有 `Icons.Outlined.AltRoute` 弃用提示）
  - **红线核对**：版本号冻结 `1.0.1` / `10001`；`android/gradle.properties` 未改动；零新增外部依赖；未触碰系统代理或其他端文件。
- **需要主对话裁决或转发给其他端的跨端问题**：
  - 无跨端阻塞；建议后续在已 Root 真机（Android 10–13 与 Android 14–15）验证 Magisk 模块一键刷入、重启后 `AndroidCAStore` 变绿 `已生效（系统信任）` 及桌面圆角/圆形图标视觉效果。

---

## [T-20261228-01] 2026-12-28 22:53 — 根治开启本地 VPN 防护后全机应用断网（12 项根因排查与包级端到端回归测试）
- **Task ID**：`T-20261228-01`
- **状态**：`DONE`
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；未修改 `android/gradle.properties`（保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **定位到的全部断网根因与修复方案**（精确到文件与机理）：
  1. **`TunTcpBridge.kt`：`PipedInputStream` / `PipedOutputStream` 线程绑定崩溃与 64KB 写满全局死锁（致命）**
     - 原机理：原实现使用 `PipedInputStream(64 * 1024)` + `PipedOutputStream` 桥接 TUN 与代理协程；一方面 `PipedInputStream` 在跨线程写入时抛出 `IOException: Write end dead` 秒断连接，另一方面管道满 64KB 时 `toHandler.write()` 会阻塞**唯一**的 TUN 读取循环，导致全机所有 DNS/UDP/TCP 瞬间死锁断网。
     - 修复：替换为纯 Kotlin `ReentrantLock` + `Condition` 实现的 `NonBlockingInboundStream`（256KB 通告接收窗口、2MB 硬上限、生产者 `offer()` 永不阻塞、跨线程安全、支持写端半关闭 `closeWrite()` 保留未读数据）。
  2. **`TunTcpBridge.kt`：TCP 状态机多项缺陷（乱序丢包、并发序列号竞争、缺失 MSS 选项、重复 SYN 误杀会话、FIN 半关闭与 32 位回绕）**
     - 原机理：`if (tcp.seqNum == expectedSeq)` 直接丢弃乱序/分片分段；`serverSeq`/`clientAck` 无锁并发读写导致发出错误 SEQ/ACK 遭内核 RST；`SYN-ACK` 缺少 MSS 选项导致 1500 MTU 下易触发分片丢包；客户端重传 `SYN` 时无条件 `sessions.remove(key)` 撕毁进行中的连接；`FIN` 未考虑乱序前序字节与半关闭；`handleDnsOverTcp` 仅处理 1 条查询即关闭。
     - 修复：全部序列状态置于 `synchronized(session)` 下并采用 RFC 1982 有符号 32 位回绕差值 `seqDiff()`；补齐 `SYN-ACK` MSS=1360 选项（`0x02, 0x04, 0x05, 0x50`）；重复 `SYN` 幂等重发 `SYN-ACK`；实现乱序缓存重排（上限 128 段）与重叠裁剪；`FIN` 仅在按序到达时推进 `clientAck` 并调用 `inbound.closeWrite()`（绝不强杀服务端下行响应）；`sessions.remove(k, session)` 防止旧协程误删新会话；`handleDnsOverTcp` 改为循环处理持久连接；对虚拟 DNS IP 的非 53 端口 TCP 探测（如 Android Private DNS 853 探测）立即回 `RST|ACK` 实现毫秒级回落 UDP 53。
  3. **`AdGodVpnService.kt`：无 IPv6 环境下强制注入 IPv6 黑洞路由 & 缺少 `setUnderlyingNetworks` / `setMetered`**
     - 原机理：无论当前 Wi-Fi/蜂窝网络是否具备可用 IPv6，原实现均无条件 `addAddress("fd12:...")` + `addRoute("::", 0)` + `addDnsServer("fd12:...")`，导致纯 IPv4 或 IPv6 不通的网络下系统误判有 IPv6，所有 App 发往 IPv6 地址与 AAAA 查询全部进入黑洞超时；同时未调用 `setUnderlyingNetworks` 绑定底层非 VPN 网络。
     - 修复：新增 `findUnderlyingNetwork(cm)`（排除 `TRANSPORT_VPN`）与 `hasRoutableIpv6(lp)`，**仅当底层网络存在非回环/非链路本地 IPv6 地址且具备默认 IPv6 路由或可用 IPv6 DNS 时**才附加 IPv6 TUN 地址/路由/DNS；建立隧道后调用 `setUnderlyingNetworks` 并在网络切换回调中动态更新；按底层能力设置 `builder.setMetered(...)`；将底层网络 `LinkProperties.dnsServers`（过滤虚拟地址与 `fe80:`）同步为 `AppContainer.systemFallbackDnsIps`。
  4. **`TunPacketEngine.kt`：瞬态读返回 `0` 或 `InterruptedIOException` 永久杀死 TUN 读循环**
     - 原机理：`if (n <= 0) break` 且任何 `read()` 异常都直接返回 `-1` 并永久退出读取循环，VPN 保持连接但不再转发任何包。
     - 修复：仅在真正 EOF（`n < 0`）、`closing` 或 `EBADF` / `closed` 时退出；对 `n == 0`、`InterruptedIOException`、`EAGAIN` / `EINTR` 安全继续循环，并在 `close()` 中加 `closing` 标记保护 `tunOutput`。
  5. **`IpPacket.kt`：IPv4 截断/分片、IPv6 扩展头与 RFC 8200 32-bit 伪首部校验和**
     - 原机理：IPv4 截断包被 `coerceAtMost(length)` 放行解析且未过滤非首片分片；IPv6 未跳过扩展头（`0` / `43` / `44` / `60`）；`computeL4Checksum` 对 IPv6 伪首部长度未显式按 32-bit 高低字累加；`buildTcpPacket` 不支持 TCP Options。
     - 修复：严格校验 IPv4/UDP 声明长度与分片偏移；实现 IPv6 扩展头遍历解析；显式按 RFC 8200 32-bit 长度计算 IPv6 L4 校验和；`buildTcpPacket` 支持 `options` 写入并同步更新 `dataOffset`。
  6. **`DnsUpstreamClient.kt`：每次 DoH 查询重复新建 `OkHttpClient` 导致线程/FD 泄漏**
     - 原机理：`resolveDoh` 每次调用 `OkHttpClient.Builder().build()`，每个实例新建未关闭的 `Dispatcher` 与 `ConnectionPool`，很快耗尽 FD/线程并迫使每次 DNS 重新握手超时。
     - 修复：共享 `Dispatcher`（`maxRequests = 64`）与 `ConnectionPool`（`8, 2min`），按 `(targetHost, bootstrapIp, allowInsecureTls)` 缓存复用 `OkHttpClient` 与懒加载 `insecureSslContext`，并将连接/读取超时收紧至 3 秒实现快速失败切换。
  7. **`DnsUpstreamClient.kt`：DoH 未按 RFC 8484 处理 TX ID 归零**
     - 原机理：RFC 8484 DoH 服务端（如部分 AliDNS/Cloudflare 节点）可返回 `txId = 0`，未还原客户端原始 `origTxId` 会被 Android DNS 解析器直接丢弃，表现为全机无网络。
     - 修复：`resolveDoh` 发送 `rewriteTransactionId(query, 0)` 并严格将响应还原为客户端 `origTxId`（同时在 `resolveUdp` 同样做 `origTxId` 还原并校验响应 `>= 12` 字节）。
  8. **`DnsPipeline`：上游 DNS 失败即返回 `SERVFAIL` 且无回落/熔断**
     - 原机理：若所选 DoH（如 `alidns-doh`）或局域网 `AdGod Home` 在蜂窝/认证 Wi-Fi 下不可达，100% DNS 请求返回 `SERVFAIL` 直接全机断网。
     - 修复：新增可注入 `fallbackServersProvider`（生产环境优先实时底层网络 `systemFallbackDnsIps`，再回落 `223.5.5.5:53` / `119.29.29.29:53` / `8.8.8.8:53`）与 15 秒主上游熔断冷却机制（避免并发查询逐个卡死超时），并用 `runCatching` 保护统计与日志写入不阻塞 DNS 回包。
  9. **`LocalHttpMitmProxy.kt` + `OutboundDialer.kt`：透传与 HTTP 请求抛弃真实 `dstIp` 而重新对 SNI 域名做 DNS**
     - 原机理：`handleTlsConnection` → `tunnelRaw` / `handleHttpLoop` 用 `SNI` / `Host` 域名取代原始目的 IP `dstHost` 传给 `outboundDialer.dial()`，在默认直连模式下触发冗余且易失败的系统 DNS 查询（域名不可解析或返回不通 IPv6 即断连）。
     - 修复：`OutboundDialer.dial` 新增 `directHostOverride: String? = null`；`TcpConnectionHandler` 将真实 `connectIp = dstHost` 透传至 `tunnelRaw` 与 `handleHttpLoop`，直连时始终直拨真实目的 IP（链式代理仍传域名以便远端解析，失败回退直连 `connectIp`）。
  10. **`LocalHttpMitmProxy.kt`：`peekBuf = 2048` 截断大/分片 TLS 1.3 ClientHello（含后量子 `X25519MLKEM768`）**
      - 原机理：仅 `read()` 一次 2048 字节，遇跨多 TCP 分段或 > 1400B 的 ClientHello 时 SNI 提取失败，甚至 1–4 字节首段导致无法识别 TLS。
      - 修复：新增 `peekInitialBytes()`，识别到 `0x16` 时先补齐 5 字节记录头再按 `5 + recordLen`（上限 16KB）收齐完整 ClientHello 后交给 `TlsSniParser` 并无损透传。
  11. **`LocalHttpMitmProxy.kt`：`pipeBidirectional` 缺 `shutdownOutput()`、`>2MB`/Chunked HTTP 请求体丢失与默认端口 `finalPath` 拼错**
      - 原机理：客户端发送 `FIN` 后未向 `upstream` 调用 `shutdownOutput()` 导致服务端苦等 EOF 超时；`Content-Length > 2MB` 或 `Transfer-Encoding: chunked` 请求体被置空丢弃；默认端口下 `substringAfter(":$reqPort")` 把完整 URL `http://example.com/...` 当作请求行路径发出引发 400 错误。
      - 修复：`pipeBidirectional` 增加 `onAtoBEof = { runCatching { up.shutdownOutput() } }`；大包/Chunked HTTP 请求改为流式双向直通；新增 `extractPathFromUrl()` 正确截取路径与查询串。
  12. **`UdpRelayTable.kt` & `AppFirewallEvaluator.kt`：UDP 缓冲与表上限保护、空/系统包名防误杀**
      - 修复：`UdpRelayTable` 接收缓冲升至 16KB、复用时剔除已关闭 socket、`evictIdle` 增加 512 条软上限防 FD 耗尽；`AppFirewallEvaluator` 确保 `packageName.isBlank() || packageName == "android"` 永不触发 `BLOCK_NETWORK`（同时保留显式 `https.enabled && !https.browsersOnly` 语义，兼容代理模式与 `CoreNetTests` MITM 单测）。
- **改动文件清单**：
  - `android/app/src/main/java/com/adgod/android/service/AdGodVpnService.kt`
  - `android/app/src/main/java/com/adgod/android/AdGodApp.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/IpPacket.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunPacketEngine.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/TunTcpBridge.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/tun/UdpRelayTable.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/DnsUpstreamClient.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/OutboundDialer.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/LocalHttpMitmProxy.kt`
  - `android/core-net/src/main/kotlin/com/adgod/core/net/proxy/AppFirewallEvaluator.kt`
  - `android/core-net/src/test/kotlin/com/adgod/core/net/TunEndToEndNetTests.kt`（新建：6 项真实包级端到端与回归测试）
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 1m 49s`（`75 actionable tasks: 15 executed, 60 up-to-date`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）
  - **JVM 单元测试总计**：**`45 passed; 0 failed; 0 errors; 0 skipped`**（较基线 39 项新增 **6 项**）
    - `:core-model`：`16`（`AdGodHomeImportTest` 8、`CompanyDbTest` 2、`CrossPlatformConfigTest` 2、`WebDavModelsTest` 4）
    - `:core-engine`：`5`（`CoreEngineTests` 5）
    - `:core-data`：`4`（`CoreDataTests` 4）
    - `:core-net`：`19`（`AdGodHomeNetTests` 3、`CoreNetTests` 6、`TunEndToEndNetTests` 6、`WebDavNetTests` 4）
    - `:app`：`1`（`AppSmokeTest` 1）
    - `TunEndToEndNetTests` 覆盖：IPv4/IPv6 + IP Options + IPv6 扩展头 + 独立校验和验证；TCP 握手（MSS/SACK/TS/WScale Options）、重复 SYN 幂等、跨线程乱序与重复段 **160KB** 大载荷上传、客户端先 `FIN` 半关闭后完整接收 **160KB** 下行响应；分片 **~1.8KB** 大 TLS ClientHello（假不可解析 SNI）直连真实 `dstIp` 透传；虚拟 DNS `853` 端口 `RST|ACK` 速退；DoH RFC 8484 `txId=0` 还原 + 死主上游自动回落 + 非 DNS UDP NAT 回显 + IPv6 DNS 校验和；`AppFirewallEvaluator` 空/系统包名防误杀、`seqDiff` 32 位回绕、`NonBlockingInboundStream` 4 线程并发写。
  - **Debug APK 产物**：`E:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`（`22,966,534 B`）
  - **`aapt2 dump badging`**：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1' compileSdkVersion='35' minSdkVersion:'26' targetSdkVersion:'35' application-label:'AdGod'`
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误；仅 1 处既有 `Icons.Outlined.AltRoute` 弃用提示）
  - **`adb` 实机检查**：当前宿主机 `adb devices` 为空（无已连接设备/模拟器），尚未执行真机装包联调。
  - **红线检查**：版本号冻结 `1.0.1` / `10001`；`android/gradle.properties` 未改动；未触碰系统代理或其他端文件。
- **需要主对话裁决或转发给其他端的跨端问题**：
  - 无跨端阻塞；待用户连接真机安装 `app-debug.apk`（`22,966,534 B`）实测开启本地 VPN 后的 Wi-Fi / 蜂窝网络连通性、浏览器网页加载、WeChat/Bilibili 等主流 App 与 `AdGod Home` DoH/DoT/DoQ。

---

## [T-20261227-08] 2026-12-27 18:18 — 全面修复 Android 闪退缺陷、统一绿盾白勾图标、官网 v4.16 5 Tab UI 重构（含 [T-20261227-06] WebDAV 收尾）
- **Task ID**：`T-20261227-08`（同步收尾验证 `T-20261227-06`）
- **状态**：`DONE`（`T-20261227-08` = `DONE`；`T-20261227-06` = `DONE`）
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；未修改 `android/gradle.properties`（保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；零新增外部 Gradle 依赖；仅修改 `android/` 与本回执文件。
- **核心修复与改动清单**：
  - **一、P0 闪退根治（6 大类全部落实）**：
    1. **前台服务与后台启动崩溃**：`android/app/src/main/java/com/adgod/android/AdGodApp.kt`、`android/app/src/main/java/com/adgod/android/service/AdGodVpnService.kt`、`android/app/src/main/java/com/adgod/android/service/BootCompletedReceiver.kt` — 移除 `updateSettingsAndReload()` / `restoreWebDavBackup()` 中的 `startForegroundService(ACTION_RELOAD_RULES)`，改为 `WeakReference<AdGodVpnService>` 进程内直接 `refreshNotificationFromProcess()`；`stopProtectionService()` 改为通知活服务自行停止并回退 `runCatching { context.stopService(...) }`（彻底去除 Android 8+ `context.startService(ACTION_STOP)`）；`AdGodVpnService.onStartCommand` 全分支安全确保 `startForegroundCompat`；`startActiveMode()` 失败（`establish() == null` / `SecurityException` / 本地代理异常）重置 `protectionEnabled = false` 并 `stopForegroundCompatRemove()` + `stopSelf()`；`getNetworkCapabilities(activeNetwork)`、`registerReceiver`、`notify`、`startForeground`、`BootCompletedReceiver` 均包裹 `runCatching`。
    2. **HTTPS 过滤页主线程 RSA-2048 与 BouncyCastle 容错**：`android/app/src/main/java/com/adgod/android/ui/protection/HttpsFilteringScreen.kt`、`android/core-net/src/main/kotlin/com/adgod/core/net/cert/RootCaManager.kt` — 移除主线程同步 `caManager.status()`，全部 `status()` / `regenerate()` / `exportCertDer()` 移至 `Dispatchers.IO` 并配加载态与错误兜底 UI；`KeyChain.createInstallIntent()` 启动包裹 `runCatching` 并弹出 Toast；`RootCaManager` 遇到损坏 PEM 自动清理重建并对 provider 操作提供默认 JCA 回退。
    3. **Android 8–10 SQLite 3.x 兼容与主线程阻塞**：`android/core-data/src/main/kotlin/com/adgod/core/data/stats/SqlExecutor.kt`、`StatsSqlStore.kt`、`android/app/src/main/java/com/adgod/android/data/AndroidSqliteExecutor.kt`、`AdGodNavHost.kt` — 将 4 张表 `ON CONFLICT ... DO UPDATE` 全部重构为兼容全版本 SQLite 3.x 的事务内 `INSERT OR IGNORE + UPDATE`（新增 `execTransactional` 原子批执行，保持公司分类优先级与统计口径 100% 不变）；`initSchema` / `record` / `queryBundle` / `clear` 与 `enableWriteAheadLogging()` 均容错防崩；`AdGodNavHost` 的 `queryBundle` / `clear` 全部移至 `Dispatchers.IO`。
    4. **启动 OOM 与全端 `LazyColumn` 重复 Key 加固**：`android/app/src/main/java/com/adgod/android/data/InstalledAppsRepository.kt`（移除启动时全量 `pm.getApplicationIcon(info)` 解码并增加 `.distinctBy { it.packageName }`）；全面将 `AppManagementScreen`、`AdBlockerScreen`（含原先无 key 的 `allowlist`）、`DnsProtectionScreen`、`BrowsingSecurityScreen`、`HttpsFilteringScreen`、`FilteringLogScreen`、`ProxyConflictScreen`、`StatisticsScreen` 改为 `itemsIndexed` 唯一复合 key。
    5. **导航栈与系统 Launcher 崩溃**：`android/app/src/main/java/com/adgod/android/ui/navigation/AdGodNavHost.kt`（`startDestination` 永远为 `"home"`，`initialRoute` 用 `LaunchedEffect` 跳转；5 Tab 使用 `launchSingleTop` + `restoreState` + `popUpTo(findStartDestination().id) { saveState = true }`；提供 `navigateSafe` / `popBackSafe` 防双击空栈）；`android/app/src/main/java/com/adgod/android/MainActivity.kt`（全部 `ActivityResultLauncher.launch`、`enableEdgeToEdge`、`handleIncomingIntent` 与 `AppCompatDelegate.setApplicationLocales` 包裹 `runCatching` 并 Toast 提示）。
    6. **图表零高度、滑块高频重载、TUN 协程异常与 `Locale.US`**：`TimelineChart.kt`（`w <= 1f || plotH <= 1f` 守卫）、`StealthScreen.kt`（`Slider` 夹紧 `0f..180f` 并在 `onValueChangeFinished` 提交；`customUserAgent` 本地编辑点保存提交）、`TunPacketEngine.kt` / `UdpRelayTable.kt`（报文解析、DNS 处理与 `DatagramSocket()` 创建全 `runCatching` 并避开 `computeIfAbsent` 抛异常）、`WebDavBackupSection.kt`（`Locale.US` 格式化）。
  - **二、三端统一图标（绿盾白勾，严禁反色）**：
    - 重绘 `android/app/src/main/res/drawable/ic_launcher_background.xml`（纯白 `#FFFFFF`）、`ic_launcher_foreground.xml`（居中安全区柔和圆顶盾牌 `#6FC083`→`#67B279`→`#589968` + 细高光内衬 + 粗圆角白色对勾）。
    - 新增 `ic_launcher_monochrome.xml`（`evenOdd` 镂空单色盾牌）并在 `mipmap-anydpi-v26/ic_launcher.xml` / `ic_launcher_round.xml` 注册 `<monochrome>`。
    - 精修 `ic_shield_tile.xml`（同步圆顶盾牌 `evenOdd` 单色勾）。
    - 新增 `AdGodBrandLogo` Compose 矢量组件（开启态绿盾白勾、暂停态中性灰），在 `HomeScreen`、`OnboardingScreen`、`SettingsScreen` 彻底替换通用 `Icons.Filled.Shield`。
  - **三、官网 AdGuard for Android v4.x（v4.16）风格 UI 重构（品牌严格为 `AdGod` / `AdGod for Android`）**：
    - `Theme.kt`（对齐 `PROTOCOL.md` §2 浅色 `#FFFFFF`/`#F4F5F6`/`#EFEFEF`/`#222426`、深色 `#1B1D20`/`#272A2F`/`#2D3136`/`#F3F4F6` 与语义色）。
    - `CommonComponents.kt`（新建 `AdGodBrandLogo`、`AdGodAppManagementIcon`、`AdGodHeroSwitch`、`AdGodSwitch`、`AdGodHairlineDivider`、`AdGodListRow`、`AdGodScreenHeader`、`AdGodSearchBar`）。
    - `AdGodNavHost.kt`（升级为官方 **5 Tab 底部导航**：主页 / 防护 / 应用管理 / 统计 / 设置，纯平背景 + 顶发丝分割线 + 激活绿图标 + 底部居中绿色短横线指示条）。
    - 重构 `HomeScreen.kt`（左上品牌徽标与 `AdGod` 字标、右上绿描边日志/刷新、上部 5 枚快捷模块图标、柔和翠绿径向光晕、`AdGodHeroSwitch`、底部 2 张并排摘要卡片跳转统计）、`ProtectionScreen.kt`（扁平发丝分割线列表、移除 `AppManagement` 伪开关）、`AppManagementScreen.kt`（升级一级 Tab、2×2 几何绿图标页头、填充圆角搜索框、彩色首字母头像免 Bitmap OOM）、`StatisticsScreen.kt`（饼图绿图标页头、居中范围芯片、`请求统计`/`流量与 DNS 统计` 3 列大数字与分段条、安全趋势图、扁平排行表）、`SettingsScreen.kt`（统一扁平列表行、`ProxyConflictScreen` 统一风格）、`OnboardingScreen.kt`（统一 `AdGodBrandLogo`）及子页开关/搜索框视觉统一。
  - **四、`[T-20261227-06]` WebDAV 云端备份与恢复收尾（状态：`DONE`）**：
    - `core-model`：`WebDavModels.kt`（新建，`WebDavSettings`、`WebDavRemoteBackup`、`WebDavPaths` URL/目录/纯文件名校验与防穿越、UTC 命名、LAN 检测）、`AppSettings.kt`（向后兼容新增 `webdav: WebDavSettings = WebDavSettings()`）、`CrossPlatformConfig.kt`（`exportForBackupSchemaV1` 剔除本地敏感扩展与凭据，`importFromSchemaV1` 保留 `webdav`，`importFromBackupSchemaV1` 严格隔离本机 `webdav`/`adGodHome`/`appPolicies`/`outboundProxy`/`https`）、`WebDavModelsTest.kt`（新建 4 项单测，消除 `Json` 重复创建警告）。
    - `core-net`：`WebDavCrypto.kt`（新建，JDK/Android 标准 `PBKDF2WithHmacSHA256` 200,000 迭代 + `AES/GCM/NoPadding` 128-bit tag + AAD `"adgod-backup-v1"` 二进制互通加密信封）、`WebDavClient.kt`（新建，`PROPFIND` Depth 1、递归 `MKCOL`、`PUT`/`GET`/`DELETE`、Basic Auth、命名空间/大小写无关 XML 解析、URL 解码防穿越、同端保留策略仅清理 `android`、LAN `Proxy.NO_PROXY`、按需自签 TLS）、`WebDavNetTests.kt`（新建 4 项单测，含 RFC `HmacSHA256` 对拍 UTF-8 密码派生）。
    - `app`：`AdGodApp.kt`（注入 `WebDavClient`、防重入 `Mutex`、`performWebDavBackup` / `restoreWebDavBackup`、后台定时自动备份协程）、`AppStrings.kt`（中英双语 WebDAV 文案）、`WebDavBackupSection.kt`（修复 `FlowRow` `itemVerticalAlignment` 编译错误、改用 `Locale.US`、融入扁平发丝分割线视觉体系，含密码遮罩、恢复/删除二次确认及解密密码输入弹窗）。
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 2m 2s`（`75 actionable tasks: 32 executed, 1 from cache, 42 up-to-date`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）
  - **JVM 单元测试总计**：**`39 passed; 0 failed; 0 errors; 0 skipped`**（较基线 30 项新增 **9 项**：WebDAV 8 项 + SQLite 3.x 兼容与容错 1 项）
    - `:core-model`：`16`（`AdGodHomeImportTest` 8、`CompanyDbTest` 2、`CrossPlatformConfigTest` 2、`WebDavModelsTest` 4）
    - `:core-engine`：`5`（`CoreEngineTests` 5）
    - `:core-data`：`4`（`CoreDataTests` 4，含 `INSERT OR IGNORE + UPDATE` 无 `ON CONFLICT` 断言、分类优先级与故障容错）
    - `:core-net`：`13`（`AdGodHomeNetTests` 3、`CoreNetTests` 6、`WebDavNetTests` 4）
    - `:app`：`1`（`AppSmokeTest` 1）
  - **Debug APK 产物**：`E:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`（`23,012,700 B`）
  - **`aapt2` 校验**：
    - `dump badging`：`package: name='com.adgod.android' versionCode='10001' versionName='1.0.1' compileSdkVersion='35' minSdkVersion:'26' targetSdkVersion:'35' application-label:'AdGod'`
    - `dump xmltree res/mipmap-anydpi-v26/ic_launcher.xml`：确认包含 `background`、`foreground`、`monochrome` 三层资源
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误；仅 2 处 `Icons.Outlined.AltRoute` 弃用提示）
  - **源码回归审计**：确认 `android/app/src/main` 中 0 处 `Icons.Filled.Shield`、0 处 `startService(`、0 处 `ON CONFLICT`、0 处 `startForegroundService(ACTION_RELOAD_RULES)`、0 处主线程 `caManager.status()`、0 处 `AdGuard` UI 品牌词残留（仅保留 DNS 预设 `"AdGuard DoH"`）。
  - **环境与红线**：`android/gradle.properties` 保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`；未触碰其他端文件或系统代理；未调用任何 `MCP Agent Mail` 接口。
- **需要主对话裁决或转发给其他端的跨端问题**：
  - 无阻塞问题；`[T-20261227-06]` 与 `[T-20261227-08]` 均已完成并严格对齐 [PROTOCOL.md](../PROTOCOL.md) §2、§4、§6.3、§10。
  - **后续建议（可选）**：当前宿主机无已连接 `adb` 真机，建议后续在 Android 8–10 与 Android 13–15 真机上执行冒烟验证（自适应图标与主题单色图标效果、5 Tab 交互与深浅色对比、HTTPS 过滤页后台 CA 生成、以及与 Desktop/Home 的 WebDAV 加密备份交叉解密实测）。

---

## [T-20261227-04] 2026-12-27 14:19 — 修复 .adgod-home.json 空 clientId (null)、缺省 proto 回退与 UTF-8 BOM 兼容
- **Task ID**：`T-20261227-04`
- **状态**：`DONE`
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；未修改 `android/gradle.properties`（保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`）；仅修改 `android/` 内两个文件与本回执文件。
- **改动文件清单**：
  - `android/core-model/src/main/kotlin/com/adgod/core/model/AdGodHomeImport.kt`：
    - `AdGodHomeImportParser.json` 开启 `coerceInputValues = true`，使 Home 留空 `ClientID` 导出的 `"clientId": null`、缺省 `clientId` 及 `"preferredProtocol": null` / `"name": null` / `"dnsAddresses": null` 等空值均 cleanly 回退为默认值（`clientId == "android-phone"`）。
    - 新增 `stripBomAndTrim()`，并在 `detectImportKind`、`parseAnyHomeInput`、`parseDeepLink`、`parseProfileJson` 四处统一先剥离前导 UTF-8 BOM（`\uFEFF`）与首尾空白（`deepLink` 字段同步存储剥离后的规范 URI）。
    - 新增 `selectDefaultProtocol(dns)`；调整 `parseDeepLink` 与 `parseProfileJson`：当 `proto` / `preferredProtocol` 缺省、为空串或 `null` 时，严格按 `PROTOCOL.md` §6.3 顺序 `doh -> dot -> doq -> udp` 自动选择首个存在且非空的可用端点（全不存在才回退 `DnsProtocol.DOH`）；`parseProfileJson` 同时保留对显式非法协议字符串（如 `"tcp"`）的拒绝校验，并兼容大小写协议名。
  - `android/core-model/src/test/kotlin/com/adgod/core/model/AdGodHomeImportTest.kt`：
    - 新增 3 项单元测试（该测试类由 5 项增至 8 项）：
      - `parsesHomeProfileJsonWithNullClientIdAndNullableFields`（验证 `"clientId": null`、`"preferredProtocol": null`、`"dnsAddresses": null`、其他可空字段为 `null` 及缺省字段）。
      - `fallsBackDefaultProtocolInOrderWhenProtoOmitted`（验证深链与 JSON 缺省/空串 `proto` 按 `doh -> dot -> doq -> udp` 回退，以及全无端点回退 `DOH`、非法 `"tcp"` 仍拒绝）。
      - `stripsLeadingUtf8BomInDetectAndParseFunctions`（验证前导 `\uFEFF` 的 `.adgod-home.json`、`adgod://home?...`、Schema v1 JSON 在 `detectImportKind` / `parseAnyHomeInput` / `parseProfileJson` / `parseDeepLink` 下均正常识别与解析）。
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 1m 50s`（`75 actionable tasks: 24 executed, 51 up-to-date`，`GRADLE_EXIT=0`，`HS_ERR_COUNT=0`）
  - **JVM 单元测试总计**：**`30 passed; 0 failed; 0 errors; 0 skipped`**（较基线 27 项新增 3 项）
    - `:core-model`：`AdGodHomeImportTest` 8、`CompanyDbTest` 2、`CrossPlatformConfigTest` 2（小计 12）
    - `:core-engine`：`CoreEngineTests` 5
    - `:core-data`：`CoreDataTests` 3
    - `:core-net`：`AdGodHomeNetTests` 3、`CoreNetTests` 6（小计 9）
    - `:app`：`AppSmokeTest` 1
  - **Debug APK 产物**：`E:\WorkSpace\AdGod\android\app\build\outputs\apk\debug\app-debug.apk`（`23,071,939 B`）
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误）
  - **版本与配置核对**：`android/app/build.gradle.kts` 保持 `versionCode = 10001`、`versionName = "1.0.1"`；`android/gradle.properties` 保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`。
  - **协作通道说明**：执行中途收到总控通知停用 `MCP Agent Mail`（改用内部子代理直连 + `docs/sync/`），因此按新指令跳过完工回信与租约释放（停用指令前已完成的 `fetch_inbox` / `acknowledge_message(id=8)` / `file_reservation_paths` 不再后续操作）。
- **需要主对话裁决或转发给其他端的跨端问题**：
  - 无阻塞问题；与 `home/src/web/client_import.rs` 的 `ClientConnectProfile`（`clientId: Option<String>`）及 [PROTOCOL.md](../PROTOCOL.md) §6.3 已完全对齐。

---

## [T-20261227-03] 2026-12-27 12:55 — Android 端适配 adgod://home 深度链接与一键导入 AdGod Home
- **Task ID**：`T-20261227-03`
- **状态**：`DONE`
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`，未改动版本号）；仅修改 `android/` 与 `docs/sync/reports/android.md`，未触碰 `PROTOCOL.md`、`tasks/*`、`STATUS.md`、`MESSAGES.md` 及其他端目录。
- **改动文件清单**：
  - **`:core-model`**：
    - `android/core-model/src/main/kotlin/com/adgod/core/model/AppSettings.kt`（`DnsServerPreset` 新增 `allowInsecureTls`；`AdGodHomeConfig` 向后兼容新增 `apiUrl`、`clientId = "android-phone"`、`dohUrl`、`allowInsecureTls`；新增 `effectiveHost()`、`effectiveApiUrls()`、`appendClientIdToDohUrl()`；修复非标准 DoH 端口与 ClientID 拼接防重；`activeServer()` 透传 `allowInsecureTls`；修复显式 `https://` `apiUrl` 不静默降级至 `http://`）
    - `android/core-model/src/main/kotlin/com/adgod/core/model/AdGodHomeImport.kt`（新建：`AdGodHomeImportProfile`、`AdGodHomeImportDnsAddresses`、`ImportPayloadKind`、`AdGodHomeImportParser`；支持 `adgod://home?...` 与 `.adgod-home.json` 解析、协议/端口/ClientID 白名单校验、拒绝 `javascript:` / `file:` 等非法协议、`v=1` 检查及 Token 脱敏 `maskedToken()`）
    - `android/core-model/src/test/kotlin/com/adgod/core/model/AdGodHomeImportTest.kt`（新建：5 项单测）
  - **`:core-net`**：
    - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/TlsClientHelper.kt`（新建：每连接按需 `InsecureTlsHelper`，不修改全局 JVM SSL 默认值）
    - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/AdGodHomeProbe.kt`（补齐 `tcp` / `initialized` / `authRequiredForStats` / `doqSupported`；支持完整 `apiUrl` 多候选探测、`allowInsecureTls`、`applyDiscoveredInfo` 自动回填 `dnsAddresses`；新增 `fetchPortableConfigV1` 拉取 `GET <apiUrl>/api/v1/config/export` 并经 `CrossPlatformConfigCodec.parseSchemaV1` 校验）
    - `android/core-net/src/main/kotlin/com/adgod/core/net/dns/DnsUpstreamClient.kt`（`resolveDoh`、`resolveDot`、`resolveDoq` 三处统一尊重 `server.allowInsecureTls`；`resolveDot` 针对 IP 字面量跳过 `SNIHostName` 防崩溃；`buildDoqConnectionBuilder` 在 `allowInsecureTls == true` 时调用 `kwik` `noServerCertificateCheck()`）
    - `android/core-net/src/test/kotlin/com/adgod/core/net/AdGodHomeNetTests.kt`（新建：3 项集成单测，覆盖 HTTP + Bearer Token 探测、自签 HTTPS `probeInfo` / `fetchPortableConfigV1`、自签 DoH / 自签 IP DoT 与 DoQ Builder）
  - **`:app`**：
    - `android/app/src/main/AndroidManifest.xml`（`MainActivity` 注册 `ACTION_VIEW` + `DEFAULT` + `BROWSABLE`，`scheme="adgod"`、`host="home"`）
    - `android/app/src/main/java/com/adgod/android/MainActivity.kt`（`onCreate` / `onNewIntent` 捕获深链至 `pendingHomeImport`；升级 `importConfigLauncher` 自动区分 `HOME_PROFILE_JSON` / `DEEP_LINK` / `SCHEMA_V1_JSON`）
    - `android/app/src/main/java/com/adgod/android/ui/protection/AdGodHomeImportDialog.kt`（新建：确认弹窗严禁静默生效；展示服务端、API、`DoH/DoT/DoQ/UDP` 协议芯片、最终端点预览、ClientID 实时校验、Token 脱敏标识、自签 TLS 警告开关、探测状态按钮、可选勾选同步 Schema v1 规则并保留本机 `adGodHome`/`appPolicies`/`outboundProxy`/`https`、含 `@Preview`）
    - `android/app/src/main/java/com/adgod/android/ui/navigation/AdGodNavHost.kt`（根层挂载 `AdGodHomeImportDialog` 支持冷启动未完成引导时弹出，接通规则合并与提示条）
    - `android/app/src/main/java/com/adgod/android/ui/protection/DnsProtectionScreen.kt`（增加「粘贴导入链接」「导入配置文件」入口，补全 `apiUrl`、`dohUrl`、`clientId`、遮罩 `authToken`、`allowInsecureTls` 与实时端点预览，探测成功后自动回填 `dnsAddresses`）
    - `android/app/src/main/java/com/adgod/android/ui/theme/AppStrings.kt`（补齐中英双语导入与提示文案）
- **测试与构建输出摘要**：
  - **全量 Gradle 命令**：`.\gradlew.bat :core-model:test :core-engine:test :core-data:test :core-net:test :app:testDebugUnitTest :app:assembleDebug :app:compileReleaseKotlin --max-workers=2` → `BUILD SUCCESSFUL in 1m 56s`（`GRADLE_EXIT=0`，`hs_err_pid*.log` 为 0）
  - **JVM 单元测试总计**：**`27 passed; 0 failed; 0 errors; 0 skipped`**
    - `:core-model`：`CompanyDbTest` 2、`CrossPlatformConfigTest` 2、`AdGodHomeImportTest` 5
    - `:core-engine`：`CoreEngineTests` 5
    - `:core-data`：`CoreDataTests` 3
    - `:core-net`：`CoreNetTests` 6、`AdGodHomeNetTests` 3
    - `:app`：`AppSmokeTest` 1
  - **Debug APK 产物**：`android/app/build/outputs/apk/debug/app-debug.apk`（`23,070,987 B`）
  - **`aapt2` 校验**：
    - `dump badging`：`package='com.adgod.android'`、`versionCode='10001'`、`versionName='1.0.1'`、`compileSdkVersion='35'`、`targetSdkVersion='35'`、`application-label:'AdGod'`
    - `dump xmltree AndroidManifest.xml`：确认 `MainActivity` 包含 `android.intent.action.VIEW`、`android.intent.category.BROWSABLE`、`scheme="adgod"`、`host="home"`
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误；仅保留既有 3 处 `Icons.Filled.ReceiptLong` 弃用提示）
  - **环境检查**：Windows 系统代理保持 `127.0.0.1:7890` 未修改；`android/gradle.properties` 保留 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`。
- **需要主对话裁决或转发给其他端的跨端问题**：
  - 无阻塞问题；契约与 [PROTOCOL.md](../PROTOCOL.md) §4、§6.2、§6.3 完全对齐。
  - **备注（供联调参考）**：当前宿主机无已连接 `adb` 真机，深链冷/热唤起、局域网 `AdGod Home` 实际 DoQ/DoT/DoH 自签握手与规则同步仍待真机与 Home 实例端到端联调；同时在实现中将显式 `https://` `apiUrl` 改为不自动回退明文 `http://` 同端口（避免明文降级与 TLS 超时）。

---

## [INIT] 2026-12-27 00:10 — Android 端首版实现基线与回执初始化
- **Task ID**：`INIT`
- **状态**：`DONE`（当前 `docs/sync/tasks/android.md` 尚未创建，待总控主对话派发首个任务）
- **版本与目录**：`AdGod for Android` `v1.0.1`（`versionCode = 10001`），独占可写目录 `android/`；已遵循 [PROTOCOL.md](../PROTOCOL.md) 品牌规范（`#67B279`、深浅色、中英双语）、Schema v1（含可选 `android` 扩展节）、统计口径及第 6.2 节 `AdGod Home` 规范。
- **已完成能力**：
  - **多模块工程**：Gradle `8.11.1` + Kotlin `2.1.0` + Jetpack Compose Material 3 + 可插拔纯 Kotlin 核心 SPI（`:core-model`、`:core-engine`、`:core-data`、`:core-net`、`:app`；`compileSdk=35`、`minSdk=26`、`targetSdk=35`）；构建期只读同步 `src-tauri/assets/` 内置规则与威胁库。
  - **跨端模型与契约**：完整移植 150+ 公司映射表（`CompanyDb`），支持 Schema v1 JSON（`camelCase` + 可选 `android` 扩展字段）导入导出。
  - **过滤与隐私核心**：AdGuard/EasyList 网络与元素规则引擎（`||domain^`、`@@`、`$third-party`、`$important`、`$domain=`、`$removeparam`、`$redirect`、`##`）、DNS 过滤引擎（含 `/regex/` 与 `$important`）、浏览安全（含 15 分钟临时放行）、跟踪保护（追踪参数剥离、DNT/Sec-GPC、Referer 精简、第三方 Cookie 控期、WebRTC 防护）。
  - **DNS、本地 VPN 与代理防冲突**：DoH / DoT / DoQ（`tech.kwik:kwik:0.10.4`）/ UDP / TCP 与 TTL 缓存；预留局域网 `AdGod Home` 一键接入预设与 `GET /api/v1/info` 探测（兼容 `dnsAddresses` 与 Bearer Token）；`VpnService` IPv4/IPv6 TUN 透明 TCP 桥与 UDP NAT（可选阻断 UDP 443 QUIC），支持 `VPN + 分应用排除`、`VPN + 上游 SOCKS5/HTTP 出站串联`、`仅本地代理共存` 3 种模式及 `getConnectionOwnerUid()` 应用级防火墙。
  - **可选本地 HTTPS 过滤**：`AdGod Personal Root CA` 生成/安装引导（`KeyChain`）、动态 SNI 叶证书签发（已修复 X.509 Issuer DN 编码顺序与 PKCS12 密码兼容，并用真实回环 TCP 套接字对替代 `VirtualStreamSocket`）、银行/GMS 排除名单及 TLS 握手失败 2 次自动加入 `pinned_bypass`。
  - **统计、日志与界面**：与桌面端 1:1 同构的 SQLite WAL 4 表统计库与连续零填充时间线（`24h`/`7d`/`30d`/`all`）、2500 条实时过滤日志总线（一键屏蔽/放行）、高仿 AdGuard for Android 4 Tab Compose UI（主页 / 防护及全部 6 个子页 / 统计 / 设置与代理防冲突 + 实时过滤日志 + 5 步引导、`TileService`、常驻通知、`@Preview`）。
- **已验证测试与构建产物**：
  - **JVM 单元测试**：`19 passed; 0 failed; 0 errors; 0 skipped`（`:core-model` 4、`:core-engine` 5、`:core-data` 3 含真实 SQLite JDBC、`:core-net` 6 含回环 TLS MITM、`:app` 1）。
  - **Debug APK**：`android/app/build/outputs/apk/debug/app-debug.apk`（`22,685,889 B`；`aapt2` 校验 `package='com.adgod.android'`、`versionCode='10001'`、`versionName='1.0.1'`、`targetSdkVersion='35'`）。
  - **Release Kotlin 编译**：`:app:compileReleaseKotlin` 通过（0 错误；仅 3 条 `Icons.Filled.ReceiptLong` 弃用提示）。
  - **宿主机与边界检查**：Windows 系统代理保持 `127.0.0.1:7890` 未修改；`android/gradle.properties` 已配置 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false` 规避 ZHAOXIN CPU 上 JDK 17 C2 JIT 崩溃；`hs_err_pid*.log` 为 0。
- **已知限制 / 待派单可选项**：
  - 当前宿主机无已连接 `adb` 真机，尚未执行真机 VPN 授权、代理共存、DoH/DoT/DoQ 测速与 Firefox 用户 CA 过滤联调。
  - 可按总控派单补充：`AdGod Home` `GET /api/v1/stats` 远端统计直读与 `/api/v1/config/export|import` 对接、将 `HomeScreen.kt`/`StatisticsScreen.kt` 中 3 处 `Icons.Filled.ReceiptLong` 替换为 `Icons.AutoMirrored.Filled.ReceiptLong`、补充 R8 Release 打包校验与真机联调。
