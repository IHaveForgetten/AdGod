# AdGod

参考 **AdGuard for Windows v8.0** 界面与功能设计的系统级广告拦截与隐私防护套件，包含 **Windows 桌面客户端**（Tauri v2 + Rust + React 19 / TypeScript）以及配套的 **Chrome / Edge / Firefox Manifest V3 浏览器扩展**。

---

## 核心特性

### 1. 系统级广告拦截与主动 DOM 防护
- 基于 `adblock-rust` 多线程无锁热重载引擎，兼容 AdGuard / EasyList 过滤语法、用户自定义规则、可视化建规向导与白名单（支持反向白名单模式）。
- 内置离线基础规则集，并支持订阅第三方过滤列表（启动秒开、后台异步编译规则）。
- **主动 DOM 防护（`AdGod DOM Shield` / `cosmetic.ts`）**：通过 `MutationObserver` + 内联 `!important` 覆盖（兼容 `HTMLElement` 与 `SVGElement`），有效拦截对抗普通 CSS 规则的动态弹窗、`html > iframe` 全屏插屏、高层级悬浮广告、警示装饰框与 SVG 流光边框（如 Monetag / PropellerAds 与 `pan.huang1111.cn` 定制广告）。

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

### 6. 内置代理与独立开关
- **独立代理开关**：可与广告保护完全解耦运行（保护+代理 / 仅保护 / 仅代理 / 全部暂停），支持主页底部胶囊、保护页列表、代理页主开关及系统托盘菜单多入口切换。
- **全格式订阅与节点管理**：
  - 支持最多 2 层 Base64 预解码、**Clash / Mihomo YAML**（含 `&anchor` / `<<: *anchor` 展开、重复键容错回退、并发拉取 `proxy-providers`、`use` / `include-all` / `filter` 分组解析及端口跳跃）、**Sing-box JSON**、**SIP008 JSON** 与 Clash JSON。
  - 支持 VMess（v2rayN / Shadowrocket / URL）、VLESS（含 Reality）、Trojan / Trojan-Go、SS（含 `plugin`）、SSR、Hysteria / Hysteria2（含端口跳跃）、TUIC（v4/v5）、WireGuard、AnyTLS、Snell、Juicity、SSH、SOCKS5、HTTP/HTTPS、Surge 及 Quantumult X 单行格式。
  - 内置 `auto` / `mihomo` / `v2ray` / `clash` / `shadowrocket` User-Agent 预设与自动回退、节点重名去重、地区筛选、搜索、延迟测速排序。
- **外部控制器 & 托管内核**：支持联动运行中的 **Clash / Mihomo External Controller API**，也支持托管本地 `mihomo.exe` 自动生成隔离配置运行。
- **防冲突链式代理**：自动检测本机已有代理（如 `127.0.0.1:7890`），支持智能串联、规则分流、全局代理、直连四模式以及局域网/国内 `.cn` 绕过与失败回退直连。

### 7. 应用管理、实时过滤日志、统计与用户脚本
- 基于 Windows IPHelper 自动识别联网进程，可按应用独立配置流量过滤与 HTTPS 解密。
- 实时 HTTP/HTTPS/SOCKS5/DNS 过滤日志，支持溯源命中规则与一键屏蔽/放行。
- SQLite 持久化统计（24h / 7d / 30d / 全部），按趋势、公司、应用与域名汇总。
- 内置 `.user.js` 扩展脚本管理器（支持在线安装、本地导入与代码编辑）。
- 完整支持浅色 / 深色 / 跟随系统主题、简体中文 / English 界面与系统托盘控制。

### 8. 配套浏览器扩展（Chrome / Edge / Firefox MV3）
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
│   ├── pages/                  # 主页、保护、代理节点、统计、应用管理、过滤日志、设置等
│   ├── styles/                 # AdGuard v8.0 风格设计令牌与组件样式
│   └── types/                  # TypeScript IPC 类型定义
├── src-tauri/                  # Tauri v2 + Rust 后端
│   ├── assets/                 # 内置广告规则、DNS 规则、威胁库与示例用户脚本
│   └── src/
│       ├── config/             # 配置模型与持久化存储
│       ├── dns/                # DoH / DoT / UDP DNS 代理、缓存与过滤
│       ├── engine/             # adblock-rust、浏览安全、隐身模式、HTML 注入与 DOM Shield
│       ├── proxy/              # MITM/SOCKS5 代理、CA 签发、订阅解析、Clash API、托管内核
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
  - `bin\mihomo.exe`：可选的托管 Mihomo 内核默认搜索路径
- **异常恢复**：若强杀进程或断电导致 Windows 系统代理未还原，重新启动 AdGod 会自动检测 `proxy_backup.json` 并恢复；也可在 **设置 → 支持与关于** 中点击 **「紧急重置系统代理」** 一键恢复直连。

---

## 技术栈

- **桌面框架**：Tauri v2、React 19、TypeScript 5.7、Vite 6、Lucide Icons
- **后端网络与过滤**：Rust、`tokio`、`hyper`、`reqwest`、`rustls`、`rcgen`、`adblock` 0.13、`hickory-proto`、`rusqlite`、`serde_yaml`、`dashmap`、`arc-swap`
- **浏览器扩展**：Manifest V3、`declarativeNetRequest`、Shadow DOM、Vite、`esbuild`
