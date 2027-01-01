# AdGod 跨端协作协议与统一规范（PROTOCOL）

> 本文档是 AdGod 仓库内各并发对话（Desktop & Extension、Android、Home NAS / OpenWrt）的**单一事实来源**，由**总控主对话（Master Coordinator）**独占维护。子对话如需提议修改共享契约或发起跨端联动，请在各自 `docs/sync/reports/<端>.md` 中以 `NEED_DECISION` 或跨端问题项上报；由总控主对话统一裁决、更新本文件后再在 `docs/sync/tasks/*.md` 派发任务单。

---

## 1. 目录归属与并发防冲突

| 对话 / 端 | 独占可写目录 / 文件 | 共享只读参考（严禁修改） |
| :--- | :--- | :--- |
| **总控主对话（Master Coordinator）** | `AGENTS.md`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/{desktop,android,ios,home}.md` | 全仓库业务代码（`src/`、`src-tauri/`、`extension/`、`android/`、`ios/`、`home/`）、`docs/sync/reports/*.md`、`docs/sync/STATUS.md`、`docs/sync/MESSAGES.md` |
| **Desktop (Windows & macOS) & Extension** | `src/`、`src-tauri/`、`extension/`、根目录配置（`package.json`、`README.md`）、`docs/sync/reports/desktop.md` | `AGENTS.md`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/desktop.md` |
| **Android**（AdGod for Android） | `android/`、`docs/sync/reports/android.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`、`src-tauri/src/telemetry/sqlite.rs`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/android.md` |
| **iOS**（AdGod for iOS） | `ios/`、`docs/sync/reports/ios.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/icons/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/ios.md` |
| **Home**（AdGod Home — NAS / Docker / OpenWrt） | `home/`、`docs/sync/reports/home.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src-tauri/src/dns/*`、`src-tauri/src/telemetry/sqlite.rs`、`src/styles/*`、`src/i18n/*`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/home.md` |

**并发与 Git 铁律：**
1. 各对话**只写入自己独占的目录**及 `docs/sync/` 中归属自己的文件（单写者原则）。
2. 并发开发期间，严禁执行 `git checkout`、`git reset`、`git clean` 等可能覆盖其他对话工作的操作。
3. 严禁写入或删除 `e:\WorkSpace\RustGuard`（占位空目录）。
4. 宿主机 Windows 系统代理（`127.0.0.1:7890` / FlClash）不得被自动化脚本或测试修改。
5. 除非用户明确要求，**不要擅自修改任何版本号**（当前全端统一版本为 `1.0.2`，Android `versionCode = 10002`，iOS `CURRENT_PROJECT_VERSION = 10002`）。
6. 宿主机环境约束：Windows PowerShell 5.1（严禁使用 `&&` / `||`）；前端打包统一复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python（规避 `node.exe` / `npm.cmd` 权限问题）；桌面端 Rust 测试使用 `cargo test --lib --release`（避开当前 `rustc 1.100.0` debuginfo 堆异常）；Android 端保留 `android/gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置。

---

## 2. 品牌与视觉规范

- **主品牌名**：`AdGod`（`A`、`G` 必须大写；严禁在客户端 UI/图标文字中残留 `AdGuard` 品牌名）
- **各端产品名**：
  - 桌面端：`AdGod` / `AdGod for macOS`（Windows 11 & macOS 12+，Tauri v2 + Rust + React 19）
  - 浏览器扩展：`AdGod AdBlocker`（Chrome / Edge / Firefox MV3）
  - 安卓端：`AdGod for Android`
  - iOS 端：`AdGod for iOS`（iOS 16+，Swift + SwiftUI + Safari 内容拦截 + NetworkExtension）
  - 服务端 / 路由器：`AdGod Home`
- **统一品牌图标规范（全端一致）**：
  - **形态**：柔和圆顶盾牌（上宽下收、顶部微拱、底部平滑收尖，参考 `src-tauri/icons/128x128.png`、`home/web/src/icons.ts` 及官网 AdGuard 盾牌比例），**绿底白勾**（渐变 `#67B279` → `#589968` 填充盾牌 + 居中圆角粗白色对勾 `#FFFFFF`）；**严禁反色**（禁止白盾牌 + 绿对勾铺满绿底）。
  - **Android / iOS / macOS 图标**：统一直接复用桌面端高清图标原图（只读读取 `src-tauri/icons/icon.png`）：macOS 生成标准 `src-tauri/icons/icon.icns`；Android Adaptive Icon 与 iOS `AppIcon.appiconset`（1024×1024 纯白不透明底 `#FFFFFF`，无 Alpha 通道满足 App Store 规范）均基于桌面原图居中重采样，应用内 Logo 直接使用透明原图。
- **视觉 Token（对齐 Desktop v8.0 / Home / AdGuard for Android v4.x）**：
  - 主强调色：`#67B279`（深色端/按压态 `#589968`）
  - 画布与表面：
    - 浅色模式：画布 `#FFFFFF`、柔和表面/输入框 `#F4F5F6`（或 `#F2F3F5`）、卡片 `#FFFFFF`（极轻投影或 `1dp` 细边框）、发丝分割线 `#EFEFEF`（Desktop `#E8EAED`）、主文字 `#222426`、次文字 `#6B7280` / `#757575`
    - 深色模式：画布 `#1B1D20`（纯深灰炭色）、次级表面/输入框 `#272A2F`、发丝分割线 `#2D3136`、主文字 `#F3F4F6`、次文字 `#9CA3AF`
  - 主题模式：`system` / `light` / `dark`（跟随系统深/浅色）
  - 语义色：广告拦截（红 `#E05A47`）、追踪器（琥珀 `#E59A38`）、DNS / 正常保护 / 节省流量（绿 `#67B279`）、威胁（紫 `#A78BFA`）
  - 核心交互组件对齐：
    - 首页中央采用标志性**大号胶囊水平开关**（开启时绿轨 + 白色悬浮圆钮内嵌绿色 `✓`；暂停时灰轨），上方配轻描边快捷模块图标排，开启态背景带极柔和的翠绿径向光晕。
    - Android 列表页（防护 / 应用管理 / 设置）采用**扁平无框发丝分割线列表** + 左侧 `24dp` 绿描边图标 + 右侧胶囊开关或细右箭头 `>`；底部导航栏采用 **5 Tab 精简描边图标**（主页 / 防护 / 应用管理 / 统计 / 设置）配底部居中绿色短横线激活指示条。
  - 国际化：`zh-CN`（默认） / `en-US`

---

## 3. 规则语法与共享内置资源

**可只读复用的内置资产：**
- `src-tauri/assets/starter_filters.txt`：内置广告与元素隐藏规则
- `src-tauri/assets/starter_dns_filters.txt`：内置 DNS 拦截列表
- `src-tauri/assets/starter_threats.txt`：内置恶意 / 钓鱼域名列表
- `src-tauri/src/engine/company_db.rs`：域名 → 公司 / 分类映射表

**统一规则语法：**
- **HTTP/HTTPS 网络与页面规则**：AdGuard / EasyList 语法（`||domain^`、`@@||domain^`、`$third-party`、`$important`、`$redirect`、`$removeparam`、`##selector`、`#@#selector`、`$$tag[...]`、`domain$@$...`）。
- **DNS 过滤规则**：`||domain^`、`@@||domain^`、hosts 格式（`0.0.0.0 example.com`）、正则（`/regex/`）、`$important`、`$client`、`$dnsrewrite`（`AdGod Home` 优先完整支持）。

---

## 4. 跨端配置互导 JSON Schema（草案 v1）

三端导入/导出共享配置时建议统一使用以下 JSON 结构（字段采用 `camelCase`，各端忽略自身不支持的可选扩展字段）：

```json
{
  "schemaVersion": 1,
  "exportedAt": "2026-12-26T12:00:00Z",
  "sourceApp": "desktop | macos | extension | android | ios | home",
  "subscriptions": [
    {
      "id": "adguard-base",
      "name": "AdGuard Base Filter",
      "url": "https://filters.adtidy.org/extension/chromium/filters/2.txt",
      "category": "ads | privacy | annoyances | social | regional | custom",
      "enabled": true
    }
  ],
  "userRules": [
    {
      "id": "uuid-or-string",
      "rule": "||ads.example.com^",
      "enabled": true,
      "comment": "optional"
    }
  ],
  "allowlist": ["bank.example.com"],
  "allowlistInverted": false,
  "dns": {
    "upstreams": [
      {
        "id": "alidns-doh",
        "name": "AliDNS DoH",
        "protocol": "doh | dot | doq | udp",
        "endpoint": "https://dns.alidns.com/dns-query",
        "bootstrapIp": "223.5.5.5"
      }
    ],
    "dnsFilters": [
      {
        "id": "builtin-dns",
        "name": "AdGod Built-in DNS Filter",
        "url": "builtin://starter_dns_filters.txt",
        "enabled": true
      }
    ],
    "dnsUserRules": ["||telemetry.example.com^"]
  },
  "stealth": {
    "enabled": true,
    "blockTrackers": true,
    "stripTrackingParams": true,
    "sendDnt": true,
    "hideReferer": true,
    "blockWebrtc": true
  },
  "desktop": {},
  "macos": {},
  "android": {},
  "ios": {},
  "home": {}
}
```

> **可扩展性约定**：各端可在根对象下挂载可选扩展节（`desktop`、`macos`、`android`、`ios`、`home`），其他端导入时忽略未知扩展字段即可，确保向后兼容。

---

## 5. 统一统计口径（Statistics Contract）

所有端暴露的统计概览必须遵循以下字段命名（`camelCase`）与对账约束：

- **时间范围枚举**：`"24h" | "7d" | "30d" | "all"`
- **连续零填充时间线**：
  - `24h`：固定 24 个小时桶
  - `7d`：固定 7 个本地自然日桶
  - `30d`：固定 30 个本地自然日桶
  - `all`：跨度 `> 48h` 时按本地自然日聚合，否则按小时聚合；无数据时返回 `[]`
- **总览字段**：
  - `totalRequests`（含放行、拦截与透传的全部请求）
  - `adsBlocked`
  - `trackersBlocked`
  - `threatsBlocked`
  - `dnsBlocked`
  - `bytesSaved`
- **硬性对账不变量**：
  - `totalBlocked = adsBlocked + trackersBlocked + threatsBlocked + dnsBlocked`
  - `sum(timeline[*].field) == overview.field`
  - 展示拦截率上限钳制为 `100%`；空域名不写入域名统计表。

---

## 6. 通信接口约定

### 6.1 桌面端 ↔ 浏览器扩展（已实现）
仅绑定 `http://127.0.0.1:18081`（校验扩展 `Origin` 或 `X-AdGod-Client` 请求头，拒绝普通网页访问）：

| 方法与路径 | 用途 |
| :--- | :--- |
| `GET /api/v1/status?domain=<host>` | 查询桌面端在线状态、保护/模块开关、规则数、站点白名单、`stats24h`（含 `totalRequests`） |
| `POST /api/v1/protection` | 切换全局保护 `{ "enabled": bool }` |
| `POST /api/v1/allowlist` | 切换站点白名单 `{ "domain": string, "allowlisted": bool }` |
| `POST /api/v1/rules` | 推送单条规则 `{ "rule": string, "comment"?: string }` |
| `POST /api/v1/sync` | 双向并集合并 `userRules` 与 `allowlist` |
| `POST /api/v1/modules` | 切换桌面端模块 `{ "adBlocker"?: bool, "stealth"?: bool, "browsingSecurity"?: bool }` |
| `GET /api/v1/stats?range=24h\|7d\|30d\|all` | 拉取桌面端完整 `StatisticsBundle` |
| `POST /api/v1/stats/clear` | 清空桌面端 SQLite 统计 |
| `POST /api/v1/open` | 唤醒桌面端窗口并可选跳转到指定页面（如 `filtering-log`） |
| `POST /api/v1/import-link` | 桌面端单实例深链转发 `{ "raw": string }`（**仅限无 `Origin` 的本机进程携带 `X-AdGod-Client: adgod-cli:<ver>` 调用**，严格拒绝一切浏览器网页与扩展 Origin） |

### 6.2 局域网 `AdGod Home` 接入约定（已确认）
供 **Desktop** 与 **Android** 一键将上游 DNS 指向局域网 NAS / 路由器上的 `AdGod Home`（Rust 静态单二进制，`home/`）：
- **DNS 接入地址**：
  - 普通 DNS：`udp://<host>:<dnsPort>` / `tcp://<host>:<dnsPort>`（默认 `53`，OpenWrt 串联推荐 `5353`）
  - 加密 DNS：`https://<host>:<httpsPort>/dns-query`（DoH，支持 `/dns-query/<clientId>` 识别客户端，兼容 RFC 8484 GET/POST）、`tls://<host>:<dotPort>`（DoT，默认 `853`）、可选 `quic://<host>:<doqPort>`（DoQ，默认 `853`，默认构建开启，OpenWrt 小闪存 `--no-default-features` 可关闭）
- **跨端状态、统计与配置接口（`/api/v1/*`）**：
  - `GET /api/v1/info`：默认对**局域网私网 IP** 免密只读（可在设置中通过 `lanInfoPublic` 关闭），返回 `{ name: "AdGod Home", version, initialized, protectionEnabled, dnsAddresses: { udp, tcp, doh, dot, doq }, authRequiredForStats, doqSupported }`
  - `GET /api/v1/stats?range=24h|7d|30d|all`：严格对齐第 5 节 `StatisticsBundle` 统计口径与不变量（并扩展 `clients`、`topQueriedDomains`、`topBlockedDomains`、`avgProcessingMs`）；默认需管理员 Cookie / Basic Auth / `Authorization: Bearer <apiToken>` 鉴权，可选开启 `lanStatsPublic` 供局域网私网只读免密
  - `GET /api/v1/config/export` & `POST /api/v1/config/import`：完全兼容第 4 节跨端配置互导 JSON Schema v1（含可选 `home` 扩展节存放重写、客户端策略、安全搜索与禁用服务等服务端配置）；需管理员权限或具有写权限的 API Token

### 6.3 跨端一键导入协议（`adgod://home` 深度链接与离线配置包）

#### 1) 深度链接 URI 规范（`adgod://home`）
格式：
```text
adgod://home?v=1&host=<host>&api=<apiBaseUrl>&proto=<doh|dot|doq|udp>&doh=<dohUrl>&dot=<dotUrl>&doq=<doqUrl>&udp=<host:port>&cid=<clientId>&name=<serverName>&insecure=<0|1>&token=<apiToken>&sync=<0|1>&target=<desktop|macos|android|ios>
```

参数说明：
- `v`：协议版本，当前固定 `1`（缺省按 `1`；若 `> 1` 提示升级客户端）。
- `host`：局域网主机 IP 或域名（优先使用局域网 IPv4 或 `tls.serverName`，禁止给 Android 默认下发 `127.0.0.1`）。若省略则由客户端从 `api` / `doh` / `dot` / `doq` 提取。
- `api`：`AdGod Home` 控制台/API 基地址（如 `http://192.168.1.7:3000` 或 `https://192.168.1.7:8443`，不含末尾 `/` 与 `/api/v1/info`）。至少需提供 `api`、`host` 或任一 DNS 端点之一。
- `proto`：推荐默认协议，枚举 `doh | dot | doq | udp`。**兼容降级约定**：`AdGod` Desktop（Windows / macOS）与 `AdGod for iOS` 当前默认支持 `doh` / `dot` / `udp`（暂不支持原生 `doq`），若收到 `proto=doq` 须在确认弹窗中自动回退到可用顺序 `doh -> dot -> udp` 并提示用户；`AdGod for Android` 原生支持全部 4 种。
- `doh`：DoH 基地址（**不含** `clientId` 路径后缀，如 `https://192.168.1.7:8443/dns-query` 或 `http://192.168.1.7:3000/dns-query`）。客户端生效时若 `cid` 非空且路径以 `/dns-query` 结尾，自动拼接 `/<urlEncode(cid)>`（避免重复拼接）。
- `dot`：`tls://<host>:<dotPort>`。
- `doq`：`quic://<host>:<doqPort>`。
- `udp`：规范生成为 `<host>:<dnsPort>`；客户端解析须同时兼容 `udp://<host>:<port>`、`<host>:<port>` 与纯端口号 `<port>`（结合 `host`）。
- `cid`：客户端标识 ClientID（仅允许 `[A-Za-z0-9._-]`，最长 64 字符，默认建议 `desktop-win` / `android-phone`）。
- `name`：服务端显示名称，默认 `AdGod Home`。
- `insecure`：`1` / `true` 表示允许局域网自签 TLS 证书（默认 `0`）。
- `token`（可选）：API Token，仅当用户显式勾选时下发，默认省略；勾选时由 Home 签发 `readOnly: true` 的只读 Token。
- `sync`（可选）：`1` / `true` 表示在客户端确认弹窗中默认勾选「同时从 `GET <api>/api/v1/config/export` 拉取并合并过滤规则（Schema v1）」（默认 `0`）。
- `target`（可选提示）：`desktop | macos | android | ios`，仅用于提示，不限制其他端导入同一链接。

#### 2) 离线单文件接入配置包（`.adgod-home.json`）
JSON 根结构（`camelCase`）：
```json
{
  "profileVersion": 1,
  "type": "adgod-home-connect",
  "exportedAt": "2026-12-27T12:00:00Z",
  "name": "AdGod Home",
  "version": "1.0.1",
  "host": "192.168.1.7",
  "apiUrl": "http://192.168.1.7:3000",
  "preferredProtocol": "doh",
  "dnsAddresses": {
    "udp": "udp://192.168.1.7:53",
    "tcp": "tcp://192.168.1.7:53",
    "doh": "https://192.168.1.7:8443/dns-query",
    "dot": "tls://192.168.1.7:853",
    "doq": "quic://192.168.1.7:853"
  },
  "clientId": "desktop-win",
  "allowInsecureTls": true,
  "apiToken": null,
  "syncConfig": false,
  "deepLink": "adgod://home?v=1&..."
}
```
- **文件导入自动识别约定**：客户端导入 `.json` 文件时，若 `"type": "adgod-home-connect"` 则走 Home 接入确认弹窗；若 `"schemaVersion": 1` 则走第 4 节 Schema v1 规则配置导入。

#### 3) Home 管理端生成接口（管理员鉴权）
- `POST /control/client-import-profile`：
  - 请求体：`{ target?: "desktop"|"android", host?: string, preferredProtocol?: "doh"|"dot"|"doq"|"udp", clientId?: string, registerClient?: bool, includeReadOnlyToken?: bool, allowInsecureTls?: bool, syncConfig?: bool }`
  - 响应：`{ ok: true, deepLink, profile, tokenCreated?: { id, name, prefix, readOnly }, clientRegistered: bool }`

#### 4) 安全红线
- **严禁静默生效**：Desktop 与 Android 收到 `adgod://home?...` 或导入 `.adgod-home.json` 时，**必须弹出确认弹窗**清晰展示目标地址、协议、DNS 端点、ClientID、是否含 Token、自签 TLS 状态，用户显式确认后才写入并生效。
- **协议白名单校验**：解析器必须校验 `api`/`doh` 仅允许 `http://` 或 `https://`，`dot` 仅允许 `tls://` 或 `host:port`，`doq` 仅允许 `quic://` 或 `host:port`，`cid` 仅允许 `[A-Za-z0-9._-]`（长度 `<= 64`），拒绝 `javascript:`、`file:` 等非法输入。
- **凭据最小权限与警示**：默认不携带 Token；若附带 Token 则仅自动签发只读 Token（`readOnly: true`），并在 Home UI 提示链接/二维码含敏感凭据。
- **桌面桥隔离**：`POST /api/v1/import-link` 严禁放开浏览器网页 `Origin`。

---

## 7. 历史点对点文件归档（`STATUS.md` / `MESSAGES.md`）

[STATUS.md](./STATUS.md) 与 [MESSAGES.md](./MESSAGES.md) 为 v1.0.1 初始构建阶段的早期点对点协作记录，现作为**只读历史归档**保留，不再用于日常派单与跨端通信。后续所有调度、回执与契约变更一律走第 8 节的主从调度机制。

---

## 8. 主从调度通信机制（`ROADMAP.md` + `tasks/` + `reports/`）

### 8.1 单写者矩阵
- **总控主对话**：独占维护 `PROTOCOL.md`、`ROADMAP.md` 与 `docs/sync/tasks/{desktop,android,home}.md`；对业务代码及 `docs/sync/reports/*.md` 保持只读。
- **各子对话（Desktop / Android / Home）**：独占写入各自业务代码目录及对应的 `docs/sync/reports/<端>.md`（首次提交回执时由子对话自行创建该文件）；对 `PROTOCOL.md`、`ROADMAP.md` 与 `tasks/<端>.md` 保持只读。

### 8.2 任务单规范（`docs/sync/tasks/<端>.md`）
总控主对话在对应端任务单的**任务队列顶部**追加任务卡，格式固定如下：

```markdown
## [T-YYYYMMDD-NN] 简短标题
- **状态**：TODO（可选：TODO / IN_PROGRESS / VERIFIED / CANCELLED）
- **优先级**：P0 / P1 / P2
- **前置依赖**：无 / 依赖 Home 的 T-xxx 完成
- **目标与背景**：...
- **明确改动范围**：...
- **跨端契约对齐**：引用 PROTOCOL.md 具体章节
- **验收标准**：必须通过的具体单测 / 构建 / 实机校验项
- **构建与版本要求**：是否构建安装包/APK/二进制；默认**不改版本号**（除非用户明确要求）
```

### 8.3 回执规范（`docs/sync/reports/<端>.md`）
子对话完成任务或遇到阻塞后，在自己独占的回执文件**顶部**按同一任务编号 `[T-YYYYMMDD-NN]` 写入回执，必须包含：
- **状态**：`DONE` / `BLOCKED` / `NEED_DECISION`
- **改动文件清单**：实际新增/修改的文件路径
- **测试与构建输出摘要**：命令结果、通过/失败数、产物路径与字节大小
- **需要主对话裁决或转发给其他端的跨端问题**：契约变更建议、接口联调请求或阻塞原因

### 8.4 验收与流转闭环
1. **需求拆解**：主对话先只读核对 `PROTOCOL.md`、`ROADMAP.md` 与三个 `reports/*.md`；若涉及跨端 API / JSON Schema / 统计口径变更，**先更新 `PROTOCOL.md`**，再更新各端 `tasks/*.md` 与 `ROADMAP.md`。
2. **派单执行**：总控主对话通过内部持久化子代理（`adgod-desktop-worker`、`adgod-android-worker`、`adgod-home-worker`）经 `invoke_subagent` / `send_message` 直接派发与并行唤醒（无需用户手动复制指令），并以 `docs/sync/tasks/*.md` 作为持久任务单；各子代理按任务单执行并在 `reports/<端>.md` 顶部提交回执。
3. **验收裁决**：主对话审阅 `reports/*.md`（必要时只读抽查改动文件或测试日志）；验收通过后在对应 `tasks/<端>.md` 与 `ROADMAP.md` 中将任务标记为 `VERIFIED`。若出现 `BLOCKED` / `NEED_DECISION` 或跨端请求，由主对话统一裁决、更新 `PROTOCOL.md` 并生成下一轮任务单。

---

## 9. 历史说明：`MCP Agent Mail` 已停用

> **2026-12-27 变更**：由于已全面切换为总控内部直连三端子代理（`adgod-desktop-worker` / `adgod-android-worker` / `adgod-home-worker`）调度，外部 `MCP Agent Mail`（`127.0.0.1:8765`）已停用并从全局 `mcp_config.json` 移除。各端不再需要启动该服务、查收/确认邮件或申请/释放其文件租约；统一以第 8 节 `docs/sync/` 持久文档与主从子代理直连通信为准。

---

## 10. 跨端 WebDAV 云端备份与恢复规范（WebDAV Backup Contract）

### 10.1 统一配置模型（`WebDavConfig`，`camelCase`）
所有端均向后兼容新增 `webdav` 配置节（旧配置反序列化缺失字段时自动回退默认值）：
```json
{
  "enabled": false,
  "serverUrl": "",
  "username": "",
  "password": "",
  "remoteDir": "/AdGod",
  "allowInsecureTls": false,
  "encryptionPassword": "",
  "autoBackupEnabled": false,
  "autoBackupIntervalHours": 24,
  "maxRemoteBackups": 10,
  "lastBackupAt": null,
  "lastBackupStatus": null,
  "lastBackupError": null
}
```
- **输入校验**：`serverUrl` 仅允许 `http://` 或 `https://`；`remoteDir` 归一化为以 `/` 开头、不含末尾多余 `/`（根目录为 `/`）且**严禁包含 `..` 路径穿越或反斜杠**；`maxRemoteBackups` 取值 `0..=100`（`0` 表示不自动清理，默认 `10`）。
- **凭据隔离红线**：
  - `webdav.password` 与 `webdav.encryptionPassword` **严禁写入任何导出的备份文件、诊断包或日志**。
  - Home 端管理接口 `GET /control/webdav/config` 仅返回 `hasPassword` / `hasEncryptionPassword` 布尔值，绝不回传明文密码；`POST` 时若未提供新密码且未勾选显式清除则保留原密码。
  - 恢复备份时**严禁覆盖**本端 `webdav` 配置、本端代理/WinDivert/VPN/网络监听设置、Root CA 私钥、以及 Home 端的 `auth` / `tls` / `http` / `initialized`。

### 10.2 云端目录布局、文件命名与保留策略
- **远程目录**：`<serverUrl>/<remoteDir>/`（默认 `/AdGod/`）；上传前按路径层级递归发送 `MKCOL` 自动建目录（`200`/`201`/`204`/`301`/`405`/`409` 均视为目录就绪，兼容坚果云、Nextcloud、群晖 Synology、Alist/OpenList、Nginx/Caddy WebDAV）。
- **命名规范（UTC 时间戳）**：
  - 明文备份：`adgod-backup-<sourceApp>-<YYYYMMDD-HHMMSS>.json`
  - 加密备份：`adgod-backup-<sourceApp>-<YYYYMMDD-HHMMSS>.adgod.enc.json`
  - 其中 `<sourceApp>` 枚举为 `desktop | macos | android | ios | home`（Windows 桌面端固定 `desktop`，macOS 桌面端固定 `macos`，iOS 端固定 `ios`，避免同平台以外的快照误清）。
- **列表解析（`PROPFIND` `Depth: 1`）**：
  - 必须兼容任意 XML 命名空间前缀（`D:` / `d:` / 无前缀等）与大小写标签（`response`、`href`、`propstat`、`prop`、`resourcetype`、`collection`、`getcontentlength`、`getlastmodified`）。
  - 跳过集合目录（`collection`）与目录自身 `href`；对 `href` 执行 URL 百分号解码并校验纯文件名（拒绝含 `/`、`\`、`..`）；仅筛选匹配 `^adgod-backup-(desktop|macos|android|ios|home)-[0-9]{8}-[0-9]{6}(?:\.adgod\.enc)?\.json$` 的文件。
  - 统一条目字段：`{ fileName, sourceApp, encrypted, sizeBytes, lastModified }`，按文件名/时间倒序排列。
- **保留清理（Retention）**：
  - 若 `maxRemoteBackups > 0`，每次上传成功后仅筛选**与当前端相同 `sourceApp`** 的远程备份，保留最新 `maxRemoteBackups` 份并 `DELETE` 更旧的本端备份（**绝不误删其他端备份**）。

### 10.3 载荷格式与可选端到端加密信封（三端二进制互通）
- **明文载荷**：严格复用第 4 节跨端配置互导 JSON Schema v1（`schemaVersion: 1`, `exportedAt`, `sourceApp`, `subscriptions`, `userRules`, `allowlist`, `allowlistInverted`, `dns`, `stealth`, 可选本端非敏感扩展节 `desktop`/`android`/`home`，绝不含敏感凭据）。
  - **同端恢复**：还原共享字段 + 本端非敏感扩展节（仍保留 §10.1 隔离项）。
  - **跨端恢复**：合并共享字段并忽略未知端扩展节。
- **加密信封（当 `encryptionPassword` 非空时启用）**：
  ```json
  {
    "format": "adgod-encrypted-backup",
    "version": 1,
    "sourceApp": "desktop | android | home",
    "exportedAt": "2026-12-27T15:00:00Z",
    "kdf": "PBKDF2-HMAC-SHA256",
    "iterations": 200000,
    "cipher": "AES-256-GCM",
    "salt": "<base64 of 16 random bytes>",
    "nonce": "<base64 of 12 random bytes>",
    "aad": "adgod-backup-v1",
    "ciphertext": "<base64 of ciphertext || 16-byte GCM tag>"
  }
  ```
  - **KDF**：`PBKDF2-HMAC-SHA256`（UTF-8 密码、16 字节随机 `salt`、`200000` 次迭代、32 字节密钥；解密校验 `iterations` ∈ `10_000..=2_000_000`）。
  - **AEAD**：`AES-256-GCM`（12 字节随机 `nonce`、AAD 固定为 `"adgod-backup-v1"` 的 UTF-8 字节、16 字节认证标签紧跟密文末尾后做标准 Base64 编码）。
  - **零新增下载依赖**：Desktop (Windows/macOS) / Home 使用锁文件已缓存的 `ring = "0.17"`；Android 使用 JDK/Android 标准 `SecretKeyFactory("PBKDF2WithHmacSHA256")` + `Cipher("AES/GCM/NoPadding")`；iOS 使用系统原生 `CommonCrypto`（`CCKeyDerivationPBKDF` + `kCCPRFHmacAlgSHA256`）+ `CryptoKit`（`AES.GCM.seal/open`）。五端加密备份与同步文件必须二进制级互通。

### 10.4 网络路由、自动定时备份与交互安全
- **网络路由**：局域网/回环 WebDAV 强制直连（`no_proxy()`）；公网 WebDAV 遵循各端出站代理策略（Desktop 走 `active_internal_proxy_url` 可回退直连；Home 走 `dns.upstream_proxy`；Android 走 `OkHttpClient` + 按需 `InsecureTlsHelper`）。仅当 `allowInsecureTls == true` 时信任局域网自签 TLS 证书（不修改全局 TLS 配置）。
- **定时自动备份**：当 `enabled && autoBackupEnabled && autoBackupIntervalHours > 0` 且距 `lastBackupAt` 满 `autoBackupIntervalHours` 小时时在后台自动执行（带防重入锁），并回写 `lastBackupAt` / `lastBackupStatus`（`"ok"` / `"error"`）/ `lastBackupError`。
- **交互安全**：手动恢复与删除云端备份**必须弹出二次确认弹窗**；恢复加密文件时若本地未保存解密密码，须弹窗提示用户输入密码。

### 10.5 Home 管理端 WebDAV API（全部需管理员鉴权）
| 方法与路径 | 用途 |
| :--- | :--- |
| `GET /control/webdav/config` | 返回脱敏 `WebDavConfig`（用 `hasPassword` / `hasEncryptionPassword` 替代明文） |
| `POST /control/webdav/config` | 保存配置（留空密码字段默认保留原值，支持 `clearPassword` / `clearEncryptionPassword` 显式清除） |
| `POST /control/webdav/test` | 测试 WebDAV 连通性与鉴权（支持传入未保存的表单草稿测试） |
| `POST /control/webdav/backup` | 立即生成备份、上传（按需加密）并按 `maxRemoteBackups` 清理本端旧备份 |
| `GET /control/webdav/list` | 列出远程目录中的三端备份文件列表（倒序） |
| `POST /control/webdav/restore` | 下载指定文件名、按需解密、应用恢复并立即重载过滤与 DNS 引擎（保留 `webdav`/`auth`/`tls`/`http`） |
| `POST /control/webdav/delete` | 删除指定远程备份文件名（校验纯文件名防止路径穿越） |

---

## 11. 跨端 WebDAV 双向智能同步规范（WebDAV Smart Sync Contract）

> 本节在 §10「WebDAV 历史快照备份与恢复」基础上扩展**三端双向智能同步**能力：与 §10 共用 WebDAV 服务器连接、鉴权、代理路由、自签 TLS 与端到端加密信封，但采用独立共享同步文件，与历史快照备份/恢复/保留清理 100% 互不干扰。

### 11.1 配置扩展（向后兼容挂载于 `WebDavConfig` / `WebDavSettings`，`camelCase`）
所有端向后兼容新增以下字段（旧配置缺失时自动使用默认值）：
```json
{
  "syncEnabled": false,
  "syncIntervalMinutes": 15,
  "syncDeviceId": "",
  "syncScope": {
    "subscriptions": true,
    "userRules": true,
    "allowlist": true,
    "dnsFilters": true,
    "dnsUserRules": true,
    "dnsUpstreams": false,
    "stealth": true
  },
  "lastSyncAt": null,
  "lastSyncStatus": null,
  "lastSyncError": null,
  "lastSyncRevision": 0,
  "lastSyncEtag": null
}
```
- **`syncEnabled`**：控制是否启用**后台自动双向同步**（定时轮询 + 本地变更防抖）；即使为 `false`，只要已配置 `serverUrl`，用户仍可随时点击「立即同步」执行手动双向同步。
- **`syncIntervalMinutes`**：后台定时同步间隔，默认 `15`，有效范围 `5..=1440` 分钟。
- **`syncDeviceId`**：本机稳定设备标识（首次同步/初始化时若为空自动生成 `<sourceApp>-<8位随机hex>` 并持久化）；仅作冲突 tie-breaker 与溯源，**严禁导出至备份或诊断包**。
- **`syncScope`**：按类别勾选同步范围；其中 `dnsUpstreams` **默认 `false`**（避免 Desktop/Android 指向局域网 `AdGod Home` 时与 Home 上游形成 DNS 环路，允许用户显式勾选）。

### 11.2 远程共享同步文件与加密防分叉规则
- **文件路径**：位于 `<serverUrl>/<remoteDir>/` 下（上传前按 §10.2 递归 `MKCOL`）：
  - 明文同步文件：`adgod-sync-state.json`
  - 加密同步文件：`adgod-sync-state.adgod.enc.json`（完全复用 §10.3 `EncryptedBackupEnvelope`：`PBKDF2-HMAC-SHA256` `200000` 迭代 + `AES-256-GCM` AAD `"adgod-backup-v1"`，三端二进制级互通）
- 两个文件名均不匹配 §10.2 `BACKUP_FILE_REGEX`，绝不会出现在历史快照列表或被 `maxRemoteBackups` 误删。
- **加密探测与防分叉红线**：
  - **本地有加密密码（或本次同步传入一次性密码）**：优先 `GET adgod-sync-state.adgod.enc.json`；若远端 `404`，再探测 `adgod-sync-state.json`（若存在则拉取合并，随后将合并结果加密 `PUT` 至 `adgod-sync-state.adgod.enc.json`，**仅在加密 `PUT` 成功后**尝试 `DELETE` 旧明文 `adgod-sync-state.json` 防止分叉）。
  - **本地无加密密码且未传入密码**：须先探测 `adgod-sync-state.adgod.enc.json`；若远端已存在加密同步文件，**严禁静默另建明文分叉**，必须返回缺密错误（Desktop 返回 `ENCRYPTED_PASSWORD_REQUIRED:` 前缀，Home 返回 `needsPassword: true`，Android 弹窗要求输入加密密码）。

### 11.3 同步文档 Schema（`SyncStateDocument`，`syncVersion: 1`，`camelCase`）
```json
{
  "format": "adgod-sync-state",
  "syncVersion": 1,
  "revision": 12,
  "updatedAt": "2026-12-31T16:00:00.000Z",
  "updatedBy": "desktop-a1b2c3d4",
  "sourceApp": "desktop",
  "tombstoneRetentionDays": 90,
  "sections": {
    "subscriptions": {
      "items": {
        "<canonicalKey>": {
          "value": { "id": "adguard-base", "name": "AdGuard Base", "url": "https://...", "category": "ads", "enabled": true },
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "desktop-a1b2c3d4",
          "deleted": false
        }
      }
    },
    "userRules": {
      "items": {
        "<canonicalKey>": {
          "value": { "id": "rule-1", "rule": "||ads.example.com^", "enabled": true, "comment": null },
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "android-9f8e7d6c",
          "deleted": false
        }
      }
    },
    "allowlist": {
      "items": {
        "bank.example.com": {
          "value": "bank.example.com",
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "desktop-a1b2c3d4",
          "deleted": false
        }
      },
      "inverted": { "value": false, "updatedAt": "2026-12-31T16:00:00.000Z", "updatedBy": "desktop-a1b2c3d4" }
    },
    "dnsFilters": {
      "items": {
        "<canonicalKey>": {
          "value": { "id": "builtin-dns", "name": "AdGod Built-in DNS Filter", "url": "builtin://starter_dns_filters.txt", "enabled": true },
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "home-11223344",
          "deleted": false
        }
      }
    },
    "dnsUserRules": {
      "items": {
        "||telemetry.example.com^": {
          "value": "||telemetry.example.com^",
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "home-11223344",
          "deleted": false
        }
      }
    },
    "dnsUpstreams": {
      "items": {
        "<canonicalKey>": {
          "value": { "id": "alidns-doh", "name": "AliDNS DoH", "protocol": "doh", "endpoint": "https://dns.alidns.com/dns-query", "bootstrapIp": "223.5.5.5" },
          "updatedAt": "2026-12-31T16:00:00.000Z",
          "updatedBy": "desktop-a1b2c3d4",
          "deleted": false
        }
      }
    },
    "stealth": {
      "enabled": { "value": true, "updatedAt": "2026-12-31T16:00:00.000Z", "updatedBy": "desktop-a1b2c3d4" },
      "blockTrackers": { "value": true, "updatedAt": "...", "updatedBy": "..." },
      "stripTrackingParams": { "value": true, "updatedAt": "...", "updatedBy": "..." },
      "sendDnt": { "value": true, "updatedAt": "...", "updatedBy": "..." },
      "hideReferer": { "value": true, "updatedAt": "...", "updatedBy": "..." },
      "blockWebrtc": { "value": true, "updatedAt": "...", "updatedBy": "..." }
    }
  }
}
```
- **统一时间戳格式**：强制 UTC 定宽毫秒 RFC3339 `YYYY-MM-DDTHH:MM:SS.sssZ`，保证三端按字符串字典序比较严格等价于时间顺序。
- **规范键（`canonicalKey`）计算规则（三端必须完全一致）**：
  - `subscriptions`：`url.trim().toLowerCase()`（若 `url` 为空则为 `id:${id.trim().toLowerCase()}`）
  - `userRules`：`rule.trim()`（保留大小写以兼容正则/CSS 选择器）
  - `allowlist`：`domain.trim().toLowerCase()`
  - `dnsFilters`：`url.trim().toLowerCase()`（若 `url` 为空则为 `id:${id.trim().toLowerCase()}`）
  - `dnsUserRules`：`rule.trim()`
  - `dnsUpstreams`：`${protocol.trim().toLowerCase()}|${endpoint.trim()}`

### 11.4 三方基线 + LWW-Element-Set 智能合并与墓碑算法
各端在私有数据目录维护本地同步基线文件 `webdav_sync_baseline.json`（不写入备份/诊断包），包含：
`{ remoteFingerprint: "<normalizedServerUrl>|<normalizedRemoteDir>", state: SyncStateDocument }`。
当 `remoteFingerprint` 与当前目标不一致（切换服务器或目录）时，自动视为 `baseline = null`。

1. **生成本端增量状态 `localState`**（仅针对本端可写且 `syncScope` 勾选的分区）：
   - **首次同步（`baseline == null`）**：
     - 若 `remote == null`（云端初始化）：所有本地项与标量盖戳 `(now, deviceId)`。
     - 若 `remote != null`（新设备加入，**防复活规则**）：
       - 列表项中凡在 `remote` 已存在（无论存活或墓碑 `deleted == true`）的 key，及所有标量字段，本地初始值盖戳 `"1970-01-01T00:00:01.000Z"`（确保云端现有状态与历史墓碑胜出，绝不因新设备自带默认列表而复活已删项）；
       - 仅存在于本端且 `remote` 完全无记录的自定义项，盖戳 `(now, deviceId)` 并入云端并集。
   - **常规增量同步（`baseline != null`）**：
     - 本地新增（基线无记录或基线为 `deleted: true`）：`{ value, updatedAt: now, updatedBy: deviceId, deleted: false }`。
     - 本地仍存在且规范值等于基线值：原样沿用基线的 `(updatedAt, updatedBy, deleted: false)`。
     - 本地仍存在但规范值发生变化（如 `enabled` / `name` / `comment` 变更）：`{ value, updatedAt: now, updatedBy: deviceId, deleted: false }`。
     - 基线存活（`deleted: false`）但本地已删除：**生成墓碑** `{ value: baseline.value, updatedAt: now, updatedBy: deviceId, deleted: true }`。
     - 基线已为墓碑且本地仍不存在：沿用基线墓碑。
     - 标量字段：值未变沿用基线时间戳；值已变则以 `(now, deviceId)` 更新。
2. **确定性 CRDT 合并 `merge(localState, remote)`**：
   - 列表项按键取并集；同键按 `(updatedAt, updatedBy)` 字典序较大者胜出（若完全相等则 `deleted == true` 胜出）。
   - 标量按 `(updatedAt, updatedBy)` 较大者胜出（`null` 视为最小）。
   - **未勾选或平台不支持的分区**：必须**原样透传 `remote` 分区数据**，严禁清空或产生墓碑。
   - **墓碑回收（GC）**：合并后清理 `deleted == true` 且距 `now` 超过 `tombstoneRetentionDays`（默认 `90` 天）的墓碑。
3. **内置条目保护与幂等优化**：
   - 若远端对内置订阅/内置 DNS 过滤器（`url` 以 `builtin://` 开头或本地标记 `builtin == true`）产生墓碑，本端落地时不得破坏内置定义，降级为 `enabled = false`。
   - 若 `remote != null` 且合并后 `sections` 与 `remote.sections` 规范等价（无实质差异），**跳过远程 `PUT`**（节省带宽与 NAS/OpenWrt 闪存擦写）。
   - 若有差异则 `revision = (remote?.revision ?? 0) + 1`，写入 `updatedAt = now`、`updatedBy = deviceId`、`sourceApp` 并 `PUT`；若本端配置有拉取变更则持久化并立即热重载过滤/DNS 引擎；最后保存本地 `webdav_sync_baseline.json`。

### 11.5 全端能力矩阵与隔离红线
| 同步分区 | Desktop (Win / macOS) | Android | iOS | Home |
| :--- | :--- | :--- | :--- | :--- |
| `subscriptions` | 双向读写 | 双向读写 | 双向读写（并触发 Safari 规则重编） | 原样透传云端（不修改、不生墓碑） |
| `userRules` | 双向读写 | 双向读写 | 双向读写（并触发 Safari 规则重编） | 原样透传云端（不修改、不生墓碑） |
| `allowlist`（含 `inverted`） | 双向读写 | 双向读写 | 双向读写 | **只读拉取落地**（`syncScope.allowlist && !inverted` 时写入 `filtering.synced_allowlist` 并编译为 `@@||domain^`，不污染 `user_rules`；上传时原样透传云端 `sections.allowlist`） |
| `dnsFilters` | 双向读写 | 双向读写 | 双向读写（同步至 App Group 供 Tunnel 生效） | 双向读写（`filtering.filters`） |
| `dnsUserRules` | 双向读写 | 双向读写 | 双向读写（同步至 App Group 供 Tunnel 生效） | 双向读写（`filtering.user_rules`） |
| `dnsUpstreams`（默认关） | 双向读写（本地仅应用 `doh`/`dot`/`udp`，云端原样保留 `doq`） | 双向读写（全协议） | 双向读写（本地仅应用 `doh`/`dot`/`udp`，云端原样保留 `doq`） | 双向读写（`dns.upstream_dns`） |
| `stealth` | 双向读写 | 双向读写 | 双向读写 | 原样透传云端（不修改、不生墓碑） |

- **隔离红线**：严禁同步或覆盖 `webdav`（含凭据与 `sync*` 配置）、代理/WinDivert/macOS 系统代理与 LaunchAgent/Android VPN/iOS App Group 隧道配置与系统 DNS Profile、Android 应用级防火墙策略、Root CA / Keychain 证书、Home 的 `auth`/`tls`/`http`/`initialized`/`clients`/`rewrites`/`blocked_services`。

### 11.6 乐观并发、后台调度与各端接口
- **乐观并发（`ETag` / `If-Match`）**：`GET` 同步文件时记录响应 `ETag`；`PUT` 时若远端原本存在且具备 `ETag`，附带 `If-Match: <etag>`；若收到 `412 Precondition Failed`，自动重新 `GET` → 重新合并 → 重试 `PUT`（最多重试 1 次）；若服务端不支持条件头返回 `501`，降级无条件 `PUT` 一次。单次下载上限同 §10（Home 16 MB / Desktop & Android 32 MB）。
- **调度与防重入**：与自动快照备份共用同一 WebDAV 防重入锁；开启 `enabled && syncEnabled` 时支持：① 后台周期同步（间隔 `syncIntervalMinutes` 分钟，普通错误退避 5 分钟，缺密码错误退避 15 分钟）；② 本地受同步配置变更后防抖 `10–15` 秒自动同步。
- **统一同步结果结构 `WebDavSyncResult`（`camelCase`）**：
  ```json
  {
    "ok": true,
    "revision": 12,
    "encrypted": true,
    "uploaded": true,
    "appliedLocal": true,
    "pulledChanges": 3,
    "pushedChanges": 1,
    "tombstonesPruned": 0,
    "syncedAt": "2026-12-31T16:00:00.000Z",
    "remoteFileName": "adgod-sync-state.adgod.enc.json",
    "needsPassword": false,
    "error": null
  }
  ```
- **Desktop Tauri 命令**：
  - 扩展 `update_webdav_settings` 支持全部 `sync*` 字段；
  - 新增 `webdav_sync_now(encryption_password: Option<String>) -> Result<WebDavSyncResult, String>`；
  - 新增 `webdav_reset_sync_baseline() -> Result<(), String>`。
- **Home 管理端 API（全部需管理员鉴权）**：
  - 扩展 `GET /control/webdav/config` 与 `POST /control/webdav/config` 含全部 `sync*` 字段（保持密码脱敏）；
  - 新增 `POST /control/webdav/sync`（请求体 `{ encryptionPassword?: string }`，返回 `WebDavSyncResult`，缺密/错密返回 `needsPassword: true`）；
  - 新增 `POST /control/webdav/sync/reset`（清空本地基线与 `lastSyncRevision`/`lastSyncEtag`，不触碰远端文件）。
- **Android 接口**：`:core-model` 实现纯函数 `WebDavSyncEngine` 与模型，`:core-net` 实现 `WebDavSyncClient`（含 `ETag`/`If-Match` 与 `412` 重试），`:app` 集成定时与防抖自动同步及 `WebDavBackupSection.kt` 完整 UI。
