# AdGod

参考 **AdGuard for Windows v8.0** 界面与功能设计的全平台系统级广告拦截与隐私防护套件（当前版本 **`1.0.2`**）。

## 支持平台（v1.0.2）

| 平台 | 技术栈 | 说明 |
| :--- | :--- | :--- |
| **AdGod for Windows** | Tauri v2 + Rust + React 19 | 系统代理 / WinDivert 增强接管、HTTPS MITM、加密 DNS、WebDAV 备份与双向同步 |
| **AdGod for macOS** | Tauri v2 + Rust + React 19 | 原生 `networksetup` 系统代理与 DNS、LaunchAgent 自启、Keychain 根证书、`adgod://home` 深链、毛玻璃窗口 |
| **浏览器扩展（Chrome / Edge / Firefox）** | Manifest V3 + React + esbuild | 支持与桌面端一体联动或独立运行、元素选择器与主动 DOM 防护 |
| **AdGod for Android** | Kotlin + Jetpack Compose + VpnService | 本机 VPN DNS/HTTP 过滤、WebDAV 备份与双向同步 |
| **AdGod for iOS** | Swift + SwiftUI + NetworkExtension | DNS Proxy / Safari 内容拦截与五端 WebDAV 兼容 |
| **AdGod Home** | Rust + Web UI（Docker / OpenWrt / Linux） | 局域网 DNS/DoH/DoT/DoQ 广告拦截服务器与一键导入 |

---

## 核心特性

### 1. 系统级广告拦截、Scriptlets、`$redirect` 空桩与 `$$` HTML 过滤
- 基于 `adblock-rust` 0.13 多线程无锁热重载引擎，兼容 AdGuard / EasyList 过滤语法、用户自定义规则、可视化建规向导与白名单（支持反向白名单模式）。
- **内置常用 `$redirect` 空桩与 Scriptlets**：自动将 AdGuard `#%#//scriptlet(...)` / `#@%#//scriptlet(...)` 转为引擎原生注入，并支持 `#$#` CSS 注入、`$$` / `$@$` HTML 服务端节点预过滤（UTF-8 安全扫描，支持 `[tag-content]`/`[wildcard]`/`[min-length]`），兼容反广告拦截与视频站。
- 内置离线基础规则集，并支持订阅第三方过滤列表（启动秒开、后台异步编译规则，并按周期静默自动更新：关闭 / 6h / 12h / 24h / 48h）。
- **主动 DOM 防护（`AdGod DOM Shield` / `cosmetic.ts`）**：通过 `MutationObserver` + 内联 `!important` 覆盖（兼容 `HTMLElement` 与 `SVGElement`），支持过程式规则动作（`has-text` / `remove` / `remove-attr` / `remove-class`），有效拦截对抗普通 CSS 规则的动态弹窗、`html > iframe` 全屏插屏、高层级悬浮广告、警示装饰框与 SVG 流光边框。

### 2. 跟踪保护（隐身模式）
- 拦截统计与追踪器脚本，自动剥离 URL 追踪参数（`utm_*`、`fbclid`、`gclid`、`spm`、`vd_source` 等）。
- 隐藏搜索查询来源、发送 `DNT` / `Sec-GPC` 隐私头、精简第三方 `Referer`、移除 `X-Client-Data`、可选伪装 `User-Agent`。
- 自动清理/缩短第三方 Cookie 有效期，并注入 WebRTC IP 泄漏防护脚本。

### 3. 加密 DNS 保护
- 内置本地 DNS 代理（默认 `127.0.0.1:5353`，无需管理员权限），支持 **DoH**、**DoT**、**UDP** 上游（默认阿里公共 DoH，内置 AdGuard、DNSPod、Cloudflare、Quad9、Google 等预设及自定义服务器）。
- 支持 `0.0.0.0 / ::` 与 `NXDOMAIN` 拦截模式、后缀树规则匹配、TTL 缓存及延迟测速，并可选接管系统网卡 DNS（Port 53）。

### 4. 浏览安全
- 内置本地威胁库并支持远程更新，拦截钓鱼、恶意软件与挖矿域名。
- 拦截时展示警告页面并支持 15 分钟临时放行（可随时撤销）。

### 5. 安全 HTTPS 过滤（消除“连接不安全”提示）
- 动态签发基于 **SNI + CONNECT IP 双 SAN** 的叶子证书（根证书为 `AdGod Personal Root CA`，安装于 `CurrentUser\ROOT`）。
- **默认仅对主流浏览器解密 HTTPS**：微信、Steam、Discord、Git、VS Code、Python 等桌面应用默认安全透传，保留域名级拦截且不弹证书警告。
- 内置银行、支付、登录、OS 更新、OCSP/CRL 等 50+ 排除域名，强制排除局域网/回环地址。
- TLS 握手失败自动学习并持久化写入 `%APPDATA%\AdGod\pinned_bypass.json`，同一应用连续失败 2 次自动切换透传。
- 支持一键写入当前用户策略 `ImportEnterpriseRoots` 让 Firefox 自动信任 Windows 根证书（免管理员权限）。

### 6. 代理软件防冲突（自动串联）、流式转发与 WebSocket 透传
- 专注广告拦截与隐私防护，不内置翻墙节点/订阅或代理内核；与 **Clash / FlClash / v2rayN / Shadowrocket** 等代理软件零冲突共存。
- 启动及后台每 5 秒只读感知本机运行中的上游代理（覆盖原 Windows 系统代理与常见端口 `7890 / 7897 / 7891 / 10809 / 10808 / 1080 / 1087 / 2080 / 1081`），并校验端口存活状态，开启保护时自动链式转发。
- **HTTP/2 → HTTP/1.1 同代理自动降级重试**：针对部分站点（如 `gemini.google.com/app`）拒绝 `hyper`/`h2` 请求帧的 `PROTOCOL_ERROR`，自动在**同一上游代理**上回退 HTTP/1.1 重试，不误切直连。
- **真流式转发与 WebSocket（`ws://` / `wss://`）透传**：非 HTML、SSE 与大文件响应基于有界通道直接分块透传（零整包缓冲），超过 2 MB 的上传自动流式转发；支持 `Upgrade: websocket` 双向隧道透传（含 HTTPS MITM 内部 `wss://`）。
- 支持可选的 **WinDivert 增强接管模式**（基于官方签名的 `WinDivert 2.2.2`，需管理员权限，在「设置 → 网络与 HTTPS」中切换）：可不改 Windows 系统代理透明反射接管 TCP 80/443，并阻断非代理应用的 UDP 443 (QUIC) 强制 HTTP/3 回落 HTTPS 过滤；自动排除本机进程、局域网与 Clash/FlClash/Mihomo/Xray 等代理内核。
- `*.chatgpt.com`、`*.openai.com`、`*.claude.ai`、`gemini.google.com` 等流式/AI 站点自动绕过 MITM 整包缓冲（仍经上游代理转发并保留 DNS 拦截）。

### 7. 首次启动配置引导、应用管理、实时过滤日志、统计与用户脚本
- **5 步首次启动配置引导**：欢迎与外观偏好（语言/主题/开机自启）→ HTTPS 根证书一键信任（含 Firefox 策略开关）→ 防护强度预设（标准推荐 / 强力净化 / 轻量模式）与 DNS 选择 → 自动检测本机代理防冲突与接管模式选择（系统代理 / WinDivert）→ 配套浏览器扩展快捷安装与总览收尾；随时可跳过，也可在「设置 → 应用设置」中重新运行。
- 基于 Windows IPHelper 自动识别联网进程，可按应用独立配置流量过滤与 HTTPS 解密。
- 实时 HTTP/HTTPS/WS/WSS/SOCKS5/DNS 过滤日志，点击条目可查看 **概览、完整请求头与响应头**（支持一键复制）、溯源命中规则与一键屏蔽/放行。
- SQLite 持久化统计（24h / 7d / 30d / 全部），按趋势、公司、应用与域名汇总。
- 内置 `.user.js` 扩展脚本管理器（支持在线安装、本地导入与代码编辑）。
- 完整支持浅色 / 深色 / 跟随系统主题、简体中文 / English 界面与系统托盘控制。

### 8. 配套浏览器扩展与客户端一体联动（Chrome / Edge / Firefox MV3）
- **双模无缝切换（一体联动 ↔ 独立运行）**：
  - **自动联动模式（默认）**：桌面端内置仅绑定本机的 **Desktop Bridge API**（默认 `127.0.0.1:18081`，严格校验扩展 `Origin` 与 `X-AdGod-Client`，拒绝普通网页访问）。检测到桌面端开启保护后，扩展会自动暂停重复的 DNR 网络规则（避免双重统计），保留元素选择器与主动 DOM 防护；在浏览器弹窗中即可直接开关桌面端全局保护、控制站点白名单、以及一键打开桌面端过滤日志。
  - **独立运行模式**：桌面端未安装、已退出、保护已暂停，或手动切到「仅独立运行」时，扩展自动恢复 5 大静态 DNR 规则集与动态规则，**100% 独立使用**。
- **规则与白名单双向同步**：连接桌面端时自动合并同步用户规则与白名单（也支持弹窗/设置页手动「双向同步」）；通过元素选择器或右键菜单新增的规则会同时持久化到扩展本地并热推送至桌面端引擎。
- **统一安装包内置**：Windows NSIS 安装包已内置 Chrome/Edge 解压目录（`$INSTDIR\extensions\chrome\`）与 Firefox 扩展包（`$INSTDIR\extensions\adgod-firefox.xpi`）；桌面端 **保护 → 在浏览器中控制 AdGod** 弹窗实时展示联动服务状态、已连接的浏览器列表及真实路径，并提供一键打开目录 / 定位 `.xpi` / 复制路径。
- 静态 DNR 规则集编译自桌面端同一份 `starter_filters.txt`（支持 `$script`、`$xmlhttprequest`、`$third-party`、`domain=...` 选项）。
- **增强元素选择器**：Shadow DOM 全屏捕获层（防止 `iframe` 吞没鼠标事件）、Open Shadow DOM 穿透、`pointer-events: none` 与 SVG 图层几何命中检测，支持**滚轮、`↑`/`↓` 键及「上一层 / 下一层」按钮**穿透切换重叠元素，并提供可编辑选择器与第三方 `iframe` 来源域名一键屏蔽。
- 更多扩展细节请见 [extension/README.md](extension/README.md)。

---

## 目录结构

```text
.
├── src/                        # 桌面端 React 19 + TypeScript 前端界面
│   ├── components/             # 侧边栏、标题栏、开关、Toast 等公共组件
│   ├── hooks/                  # useAdGod IPC 状态管理、useTheme
│   ├── i18n/                   # 简体中文 / English 词典
│   ├── pages/                  # 主页、保护、统计、应用管理、过滤日志、广告拦截、DNS、设置等
│   ├── styles/                 # AdGuard v8.0 风格设计令牌与组件样式
│   └── types/                  # TypeScript IPC 类型定义
├── src-tauri/                  # Tauri v2 + Rust 后端
│   ├── assets/                 # 内置广告规则、DNS 规则、威胁库与示例用户脚本
│   └── src/
│       ├── config/             # 配置模型与持久化存储
│       ├── dns/                # DoH / DoT / UDP DNS 代理、缓存与过滤
│       ├── engine/             # adblock-rust、浏览安全、隐身模式、HTML 注入与 DOM Shield
│       ├── proxy/              # MITM/SOCKS5 代理、CA 签发、上游代理自动串联防冲突
│       ├── system/             # Windows 系统代理、根证书、网卡 DNS 与窗口材质集成
│       └── telemetry/          # 实时日志总线与 SQLite 统计
└── extension/                  # Chrome / Edge / Firefox Manifest V3 浏览器扩展
    ├── scripts/                # 规则集生成、双端构建、Firefox XPI 打包与校验脚本
    └── src/                    # background、content（cosmetic + 增强选择器）、popup、options 等
```

---

## 环境要求

- **操作系统**：Windows 10 / 11（桌面端依赖 WinINet、CryptoAPI、IPHelper 与 WebView2）
- **Node.js**：18+（建议 20 LTS）与 npm
- **Rust**：Stable 工具链与 Cargo
- **Python 3**（可选）：用于打包 Firefox `.xpi` 归档（`extension/scripts/pack_xpi.py`）

---

## 快速开始

### 安装依赖

```powershell
npm install
```

### 桌面端开发与构建

```powershell
# 仅构建桌面端前端 (tsc && vite build)
npm run build

# 启动 Tauri 开发模式
npm run tauri dev

# 构建 Release 安装包
npm run tauri build
```

> **提示**：如遇 `rustc 1.100.0` 增量编译 ICE，请先设置 `$env:CARGO_INCREMENTAL = "0"` 再执行 Cargo 相关命令。

### 浏览器扩展构建

```powershell
npm run ext:build           # 构建 Chrome / Edge 扩展 -> extension/dist
npm run ext:build:firefox   # 构建 Firefox 扩展 -> extension/dist-firefox 与 extension/adgod-firefox.xpi
npm run ext:build:all       # 同时构建双端扩展
```

#### 加载到 Chrome / Edge
1. 打开 `chrome://extensions` 或 `edge://extensions`。
2. 开启 **开发者模式**。
3. 点击 **加载已解压的扩展程序**，选择 `extension/dist` 目录。
4. *(可选，用于用户脚本)* 在 Chrome 138+ 中打开扩展 **详情**，开启 **允许用户脚本**。

#### 加载到 Firefox
1. 标准版 Firefox：打开 `about:debugging#/runtime/this-firefox` → **临时载入附加组件** → 选择 `extension/dist-firefox/manifest.json`，并按提示授予站点访问权限。
2. Developer Edition / Nightly（设置 `xpinstall.signatures.required = false`）：直接将 `extension/adgod-firefox.xpi` 拖入 Firefox 安装。
3. *(可选)* 在 `about:config` 中将 `extensions.dnr.feedback` 设为 `true`，可在过滤日志中查看精确匹配的 DNR 规则 ID。

---

## 测试与校验

```powershell
# 运行 Rust 单元与集成测试
$env:CARGO_INCREMENTAL = "0"
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture

# 检查 Release 配置编译
$env:CARGO_INCREMENTAL = "0"
cargo check --manifest-path src-tauri/Cargo.toml --release

# 校验 Chrome / Edge 与 Firefox 扩展产物及规则集
npm run ext:test
npm run ext:test:firefox
```

---

## 数据目录与代理安全恢复

- **配置与数据目录**：`%APPDATA%\AdGod\`
  - `settings.json`：主配置文件
  - `certs\adgod-ca.crt` / `adgod-ca.key`：个人根 CA 证书与私钥
  - `pinned_bypass.json`：自动学习的证书锁定透传域名列表
  - `filters\`：下载的第三方过滤规则缓存
  - `stats.db`：SQLite 统计数据库
  - `proxy_backup.json`：启用系统代理前保存的原 Windows 代理快照（退出或崩溃恢复后自动还原并清理）
  - `bin\WinDivert.dll` / `bin\WinDivert64.sys`：官方签名 WinDivert 2.2.2 增强接管驱动（安装包已内置于 `$INSTDIR\bin\`，也支持在设置中一键下载）
- **异常恢复**：若强杀进程或断电导致 Windows 系统代理未还原，重新启动 AdGod 会自动检测 `proxy_backup.json` 并恢复；也可在 **设置 → 支持与关于** 中点击 **「紧急重置系统代理」** 一键恢复直连。

---

## 技术栈

- **桌面框架**：Tauri v2、React 19、TypeScript 5.7、Vite 6、Lucide Icons
- **后端网络与过滤**：Rust、`tokio`、`hyper`、`reqwest`、`rustls`、`rcgen`、`adblock` 0.13、`hickory-proto`、`rusqlite`、`dashmap`、`arc-swap`
- **浏览器扩展**：Manifest V3、`declarativeNetRequest`、Shadow DOM、Vite、`esbuild`
