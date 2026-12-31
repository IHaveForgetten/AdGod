# AdGod Home

**AdGod Home** 是 AdGod 生态的 **NAS / Docker / OpenWrt 局域网 DNS 广告拦截与隐私保护服务端**（Rust 单二进制，内嵌 Web 管理控制台），在架构、核心能力与界面布局上对齐官方 **AdGuard Home**，并与 AdGod 桌面端 / Android 端共享统计口径、规则语法与配置 Schema v1。

## 核心特性

- **多协议 DNS 内核**：UDP / TCP（默认 `53` 或 OpenWrt `5353`）、DoH（RFC 8484 GET/POST，支持 `/dns-query/{client_id}`）、DoT（TLS `853`）、可选 DoQ（QUIC `853`，`--no-default-features` 可裁剪）。
- **智能上游与防冲突分流**：负载均衡 / 并行请求 / 最快 IP、`[/cn/]223.5.5.5` 域名分流、Bootstrap DNS、Fallback DNS、HTTP/SOCKS5 上游代理、乐观缓存 + ECS、每客户端速率限制。
- **完整规则引擎与家长控制**：`||domain^`、`@@||domain^`、hosts 格式、`/regex/`、`$important`/`$client`/`$dnstype`/`$dnsrewrite`/`$denyallow`；精确与 `*.wildcard` DNS 重写；浏览安全、成人内容拦截、安全搜索强制、33 个常见服务一键禁用；按 IP/CIDR/MAC/ClientID 独立策略。
- **闪存友好存储**：SQLite WAL 内存聚合定时批量刷盘（5s 周期），兼容 `PROTOCOL.md` 第 5 节统计口径（`24h`/`7d`/`30d`/`all`）。
- **内嵌 Web 管理控制台**：零外部 CDN 依赖（约 100 KB 打包嵌入单二进制），含首次安装向导、仪表盘（连续 SVG 时间线图）、实时查询日志（一键屏蔽/放行）、过滤器/重写/服务、DNS 设置、客户端、TLS 证书与一键自签、API Token 与 Schema v1 互导。

## 本地构建与运行

```powershell
# 1. 打包内嵌前端（使用仓库内置 esbuild.exe + Python，无需修改根 package.json）
python web/build.py

# 2. 构建完整单二进制（含 DoQ）
cargo build --release

# 3. OpenWrt 低闪存裁剪构建检查（不含 DoQ）
cargo check --release --no-default-features

# 4. 启动（首次运行自动在 :3000 打开安装向导）
./target/release/adgod-home --config AdGodHome.yaml --work-dir work
```

## CLI 参数

- `--config <path>`：YAML 配置文件路径（默认 `AdGodHome.yaml`）
- `--work-dir <path>`：运行数据目录（`stats.db`、`querylog.jsonl`、`filters/`，默认 `work`）
- `--web-addr <host:port>`：覆盖 Web 控制台监听地址（如 `0.0.0.0:3000`）
- `--pidfile <path>`：可选 PID 文件路径

## 部署文档

- Docker / 群晖 / 威联通 / 飞牛 OS：[docker/README.md](./docker/README.md)
- OpenWrt / PassWall / OpenClash 共存：[openwrt/README.md](./openwrt/README.md)
