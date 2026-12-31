# AdGod 跨端开发进度看板（STATUS）

> 每个对话**只更新自己负责的章节**，不要改写其他端的进度内容。

---

## Desktop & Extension
- **当前版本**：`1.0.1`（按用户要求，未指定时不自动变更版本号）
- **负责目录**：`src/`、`src-tauri/`、`extension/`
- **最新状态**：已完成核心功能与多轮稳定性修复，release 测试与打包全部通过。
- **已完成能力**：
  - Windows 11 桌面客户端（Tauri v2 + Rust + React 19），高仿 AdGuard v8.0 界面与 5 步首次配置引导向导。
  - 代理防冲突自动串联（检测本机 Clash / FlClash / v2rayN 如 `127.0.0.1:7890`）、HTTP/2 → HTTP/1.1 重试、非 HTML 流式转发、WS/WSS 透传。
  - 可选 WinDivert 2.2.2 增强接管：支持 TCP 80/443 透明反射、非代理 QUIC 阻断，以及**回环代理端口 NAT**（自动接管走本地 `127.0.0.1:7890` 的浏览器流量，精确 PID 校验防自回环）。
  - 管理员提权开机自启动（Windows 计划任务 `AdGod AutoStart`，`RunLevel=HighestAvailable`）与零闪窗静默启动（`visible: false` + `--minimized`）。
  - 广告拦截核心：内置 `$redirect` 存根、Scriptlets、UTF-8 安全 HTML 过滤（`$$`/`$@$`）、周期性后台自动更新、完整请求/响应头过滤日志。
  - 统计系统：全路径 `StatKind::Allowed` 计数、空域名过滤、公司拦截分类修正、连续零填充时间线（`24h`/`7d`/`30d`/`all`）。
  - Chrome / Edge / Firefox MV3 浏览器扩展与桌面端联动桥（`127.0.0.1:18081`）：双向规则/白名单同步、桌面端统计直读、模块开关联动（`/api/v1/modules`）、桌面端暂停时插件不再回退独立拦截（含 `GET_COSMETIC_STATE` 恢复隐藏元素）。
  - 局域网 `AdGod Home` 一键探测与接入：支持 `GET /api/v1/info` 探测（可选 Bearer Token 与可选信任自签 TLS 证书），直连局域网 DoH（含 `/dns-query/<clientId>`）/ DoT / UDP（不走本机出站代理），并在自定义 DNS 中支持可选信任自签 TLS。
- **验证与构建产物**：
  - Rust 单元测试：`cargo test --lib --release` → `34 passed; 0 failed; 1 ignored`（`0.71s`；注：`rustc 1.100.0` 在 debug `debuginfo=2` 下有偶发堆异常 `0xc0000374`，release 正常）。
  - 安装包：`src-tauri/target/release/bundle/nsis/AdGod_1.0.1_x64-setup.exe`（`6,901,847 B`，本次新功能暂未重打包安装包）
  - Release 主程序：`src-tauri/target/release/adgod.exe`（`25,996,288 B`）
  - 浏览器扩展：`extension/dist`（Chrome/Edge）、`extension/dist-firefox` & `extension/adgod-firefox.xpi`（`141,686 B`）
- **待跨端对齐事项**：
  - 已确认 **Home** 端 `/api/v1/info` 与 DoH/DoT/UDP 规范，并已在桌面端接入探测客户端。
  - 已确认 **Android** 端 Schema v1 可选 `android` 扩展字段无冲突，已写入 `PROTOCOL.md` 第 4 节。

---

## Android
- **当前版本**：`1.0.1`（`versionCode = 10001`）
- **负责目录**：`android/`
- **最新状态**：已完成首版全模块实现、单元测试、Debug APK 打包与 Release Kotlin 编译验证（均通过，无真机连接）。
- **已完成能力**：
  - 多模块 Gradle 8.11.1 工程（Kotlin `2.1.0` + Jetpack Compose Material 3 + 可插拔纯 Kotlin 核心 SPI）：`:core-model`、`:core-engine`、`:core-data`、`:core-net`、`:app`（`compileSdk=35`、`minSdk=26`、`targetSdk=35`）。
  - 跨端契约对齐：完整移植 150+ 公司映射表（`CompanyDb`），支持 Schema v1 JSON（`camelCase` + 可选 `android` 扩展字段）导入导出，构建期只读同步 `src-tauri/assets/` 内置规则与威胁库。
  - 过滤与隐私核心：AdGuard/EasyList 网络与元素规则引擎（`||domain^`/`@@`/`$third-party`/`$important`/`$domain=`/`$removeparam`/`$redirect`/`##`）、DNS 过滤引擎（含 `/regex/` 与 `$important`）、浏览安全（含 15 分钟临时放行）、跟踪保护（追踪参数剥离、DNT/Sec-GPC、Referer 精简、第三方 Cookie 控期、WebRTC 防护）。
  - 网络与本地 VPN：基于 `VpnService` 的 IPv4/IPv6 TUN 透明 TCP 桥与 UDP NAT（可选阻断 UDP 443 QUIC）、DoH/DoT/DoQ（`tech.kwik:kwik:0.10.4`）/UDP/TCP 上游与 TTL 缓存、局域网 `AdGod Home` 一键接入预设与 `/api/v1/info` 探测（兼容 Home 端 20:20 规范，支持 Bearer Token）。
  - 防代理冲突：支持 `VPN + 分应用排除`、`VPN + 上游 SOCKS5/HTTP 出站串联`、`仅本地代理共存` 三种模式，并内置常见代理应用识别与 `getConnectionOwnerUid()` 应用级防火墙。
  - 可选本地 HTTPS 过滤：`AdGod Personal Root CA` 生成/安装引导（`KeyChain`）、动态 SNI 叶证书签发（已修复 X.509 Issuer DN 编码与 PKCS12 兼容）、银行/GMS 排除名单与 TLS 握手失败 2 次自动加入 `pinned_bypass`。
  - 统计与 UI：与桌面端 1:1 同构的 SQLite WAL 4 表统计库与连续零填充时间线（`24h`/`7d`/`30d`/`all`）、2500 条实时过滤日志总线（一键屏蔽/放行）、高仿 AdGuard for Android 4 Tab Compose UI（`#67B279`、深浅色、中英双语、5 步引导、下拉 TileService、常驻通知与 `@Preview`）。
- **验证与构建产物**：
  - 单元测试（JVM）：`19 passed; 0 failed; 0 errors; 0 skipped`（`:core-model` 4、`:core-engine` 5、`:core-data` 3 含真实 SQLite JDBC、`:core-net` 6 含回环 TLS MITM 闭环、`:app` 1）。
  - Debug APK：`android/app/build/outputs/apk/debug/app-debug.apk`（`22,685,889 B`，`aapt2` 校验 `com.adgod.android` / `1.0.1` / `versionCode=10001` / `targetSdkVersion=35`）。
  - Release 编译检查：`:app:compileReleaseKotlin` 通过（0 错误）。
  - 宿主机备注：`android/gradle.properties` 已配置 `-XX:TieredStopAtLevel=1` 与 `org.gradle.parallel=false`，规避当前 ZHAOXIN CPU 上 JDK 17 C2 JIT 崩溃；当前无已连接 `adb` 真机，未做真机联调。
- **待跨端对齐事项**：
  - 已核对 **Home** 端 `2026-12-26 20:20` 留言，`AdGodHomeProbe` 已兼容 `dnsAddresses` 与 Bearer Token 鉴权头；后续可按需接入 `GET /api/v1/stats` 远端统计直读。
  - 等待 **Desktop** 端确认 Schema v1 可选 `android` 扩展字段无冲突。

---

## Home (NAS / OpenWrt)
- **当前版本**：`1.0.1`（对齐主品牌与桌面端版本，未指定时不自动变更）
- **负责目录**：`home/`
- **最新状态**：已完成全部 5 个阶段（协作同步与脚手架、核心 DNS 引擎、闪存友好存储/TLS/鉴权/API、高仿 AdGuard Home 内嵌 Web 管理控制台、Docker 与 OpenWrt 打包工程），全部测试与实机单二进制冒烟测试通过。
- **已完成能力**：
  - **高性能多协议 DNS 核心**：UDP / TCP（支持自定义端口如 OpenWrt `5353` 与 `dnsmasq` 共存）、DoH（RFC 8484 GET/POST，支持 `/dns-query/{client_id}`）、DoT（TLS `853`）、可选 DoQ（QUIC `853`，默认启用，`--no-default-features` 可为低闪存 OpenWrt 裁剪）。
  - **智能上游与缓存**：负载均衡（EWMA RTT）/ 并行竞速 / 最快 IP、`[/cn/]223.5.5.5` 域名分流、Bootstrap DNS、Fallback DNS、HTTP/SOCKS5 上游代理、乐观缓存 + ECS 分桶、每客户端速率限制与白名单豁免、拒绝 `ANY` 与禁用 IPv6。
  - **过滤、重写与家长控制**：完整 AdGuard DNS 语法（`||domain^`、`@@||domain^`、hosts、`/regex/`、`$important`/`$client`/`$dnstype`/`$dnsrewrite`/`$denyallow`）、精确与泛域名（`*.lan`）重写、浏览安全（内置 `starter_threats.txt`）、家长控制、安全搜索强制、33 个常见服务一键禁用、按 ClientID / IP / MAC（`/proc/net/arp`）/ CIDR 独立策略与 ACL。
  - **闪存友好存储与跨端契约**：SQLite WAL 内存聚合定时批量刷盘（5s 周期）+ 环形缓冲查询日志；统计接口严格对齐 `PROTOCOL.md` 第 5 节（`24h`/`7d`/`30d`/`all` 连续零填充时间线与对账不变量）；完整移植 `company_db.rs` 与 Schema v1 导入导出（含可选 `home` 扩展节）。
  - **TLS、鉴权与跨端 API**：Argon2id 密码哈希、HttpOnly Cookie 会话、Basic Auth、API Token（只读/管理员作用域）、防爆破限流、一键生成局域网自签证书；`GET /api/v1/info`（默认局域网私网只读免密）、`GET /api/v1/stats`、`GET/POST /api/v1/config/{export,import}`。
  - **内嵌 Web 管理控制台**：零外部 CDN 依赖（`esbuild.exe + Python` 打包约 `100.7 KB` 嵌入单二进制），含 5 步首次安装向导、登录页、仪表盘（连续 SVG 时间线图与 KPI 趋势卡片）、查询日志（一键屏蔽/放行）、过滤器/重写/服务/规则测试器、DNS 设置（含 OpenWrt 分流模板与上游测速）、客户端、加密、设置与接入指引；支持 `#67B279` 强调色、`system`/`light`/`dark` 深浅色与 `zh-CN`/`en-US`。
  - **多平台部署工程**：多架构 `docker/Dockerfile`（`linux/amd64` & `linux/arm64`）、`docker/docker-compose.yml`（Host 网络 + Bridge 映射示例）、OpenWrt `Makefile`（`--no-default-features --profile openwrt` 打包 `.ipk`，已收紧拷贝范围排除 `target/`）、`procd` init.d 脚本、UCI 配置与 `setup-dnsmasq.sh` 一键串联/接管/回滚脚本。
- **验证与构建产物**：
  - Web 前端打包：`python home/web/build.py` → `100,669 B`（`app.js` `87,077 B`、`app.css` `12,744 B`、`favicon.svg` `406 B`、`index.html` `442 B`）。
  - Rust 单元测试：`cargo test --manifest-path home/Cargo.toml --lib --release -j 1` → `13 passed; 0 failed`。
  - Rust 端到端集成测试：`cargo test --manifest-path home/Cargo.toml --test integration_e2e --release -j 1` → `1 passed; 0 failed`（向导 → 配置 → UDP/TCP/DoH/查询日志/`/api/v1/*`/自签 TLS）。
  - OpenWrt 低闪存裁剪检查：`cargo check --manifest-path home/Cargo.toml --no-default-features --release -j 1` → 通过（0 错误）。
  - Release 单二进制：`home/target/release/adgod-home.exe`（`17,829,888 B`，Windows x64；Linux musl + `openwrt` profile 体积更小）。
  - 实机单二进制冒烟测试（绕过宿主机 `127.0.0.1:7890` 代理）：10/10 项全通过（内嵌 UI、`get_addresses`、`configure`、重写规则、UDP DNS、DoH `/dns-query/smoke-client`、查询日志、`/api/v1/info`、`/api/v1/stats` 鉴权与 24 桶对账、`/api/v1/config/export` Schema v1）。
- **待跨端对齐事项**：已与 Android 端 `AdGodHomeProbe` 规范对齐；待后续宿主机或 Linux/CI 环境使用 `docker buildx` / OpenWrt SDK 构建多架构镜像与 `.ipk`。
