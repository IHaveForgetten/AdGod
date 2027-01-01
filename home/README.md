# AdGod Home 部署速查指南（v1.0.2）

**AdGod Home** 是 AdGod 生态的 **NAS / Docker / OpenWrt 局域网 DNS 广告拦截与隐私保护服务端**（Rust 静态单二进制 + 内嵌零 CDN Web 管理控制台），与 **AdGod** 桌面端、**AdGod for Android** 共享统计口径、规则语法、配置 Schema v1、一键深链导入与 WebDAV 备份/双向智能同步。

---

## 核心特性

- **多协议 DNS 内核**：UDP / TCP（默认 `53`，OpenWrt 共存推荐 `5353`）、DoH（RFC 8484 GET/POST，支持 `/dns-query/{client_id}`）、DoT（TLS `853`）、可选 DoQ（QUIC `853`，`--no-default-features` 可裁剪）。
- **智能上游与防冲突分流**：负载均衡 / 并行竞速 / 最快 IP、`[/cn/]223.5.5.5` 域名分流、Bootstrap / Fallback DNS、HTTP/SOCKS5 上游代理、乐观缓存 + ECS、每客户端速率限制。
- **完整规则引擎与家长控制**：`||domain^`、`@@||domain^`、hosts 格式、`/regex/`、`$important` / `$client` / `$dnstype` / `$dnsrewrite` / `$denyallow`；精确与 `*.wildcard` DNS 重写；浏览安全、家长控制、安全搜索强制、33 个常见服务一键禁用；按 IP / CIDR / MAC / ClientID 独立策略。
- **闪存友好存储**：SQLite WAL 内存聚合每 5 秒批量刷盘，统计口径对齐 `PROTOCOL.md` 第 5 节（`24h`/`7d`/`30d`/`all`）。
- **跨端生态联动**：内嵌 Web 控制台（`#67B279`、中英双语、深浅色、零外部 CDN）内置 `adgod://home` 一键导入与离线 SVG 二维码、WebDAV 加密历史快照备份/恢复（`PBKDF2-HMAC-SHA256 + AES-256-GCM`）及三端双向智能同步（`adgod-sync-state[.adgod.enc].json`）。

---

## 1. OpenWrt Docker 一键本地构建启动（串联防 `:53` 冲突）

将部署包解压至路由器（如 `/opt/adgod-home`）后执行：

```sh
cd /opt/adgod-home/docker
docker compose up -d --build
```

- `docker/Dockerfile` 采用三阶段构建（Stage 1 `alpine:3.21` 打包 Web UI → Stage 2 `rust:alpine` 结合 `Cargo.lock --locked` 编译静态 musl 二进制 → Stage 3 极简 Alpine 运行时），支持 `linux/amd64` 与 `linux/arm64`。
- `home/.dockerignore` 已排除宿主 `target/`、`data/`、`docker/conf/`、`docker/work/`、`*.db*`、`*.log` 与 `web/dist/`，避免污染构建上下文。
- 首次启动访问 `http://<路由器IP>:3000` 完成安装向导；与 `dnsmasq` / PassWall / OpenClash 共存时，**推荐将 DNS 端口设为 `5353`** 并执行串联脚本：

```sh
# 串联模式（推荐）：dnsmasq 保留 :53 处理 DHCP 本地域名，外网查询转发至 AdGod Home :5353
sh /opt/adgod-home/openwrt/scripts/setup-dnsmasq.sh --mode chain --port 5353

# 如需回滚 dnsmasq 默认配置
sh /opt/adgod-home/openwrt/scripts/setup-dnsmasq.sh --mode restore
```

---

## 2. 使用预编译镜像 `docker load -i` 快速启动（免路由器编译）

低性能或小闪存路由器无需本地编译 Rust，直接导入预编译镜像包（如 `docker-image-linux-amd64.tar.gz` 或 `docker-image-linux-arm64.tar.gz`）：

```sh
# 1. 导入预编译镜像（自动加载为 adgod/adgod-home:1.0.2）
docker load -i docker-image-linux-amd64.tar.gz

# 2. 跳过构建直接启动
cd /opt/adgod-home/docker
docker compose up -d --no-build
```

---

## 3. NAS（群晖 / 威联通 / 飞牛 OS / Unraid）Docker Compose 部署

```bash
cd home/docker
docker compose up -d --build
# 若已通过 docker load 导入镜像，改用：docker compose up -d --no-build
```

- **推荐使用 `network_mode: host`**，以便统计面板与客户端策略准确识别局域网设备的真实 IP。
- 数据持久化路径：
  - `./conf` → `/opt/adgod-home/conf`（`AdGodHome.yaml`）
  - `./work` → `/opt/adgod-home/work`（`stats.db`、`querylog.jsonl`、`filters/`、`webdav_sync_baseline.json`）
- **端口冲突处理**：
  - 若宿主机 `53` 端口被 `systemd-resolved` 或系统 DNS 占用，可在安装向导改为 `5353` 或参考 `docker/docker-compose.yml` 末尾的 Bridge 端口映射示例。
  - 若 `80` / `443` 已被 NAS 反向代理占用，在安装向导将 Web 管理端口设为 `3080`、HTTPS/DoH 端口设为 `3443` 即可。

---

## 4. OpenWrt 原生 `.ipk` 编译与 `procd` 启停

1. 将 `home/openwrt` 复制到 OpenWrt SDK 的 `package/adgod-home` 目录（保留同级 `home/` 源码与 `Cargo.lock`）。
2. 执行编译（`openwrt/Makefile` 已锁定 `Cargo.lock` 并启用 `--no-default-features --profile openwrt` 低闪存裁剪）：

```sh
make package/adgod-home/compile V=s
```

3. 安装与 `procd` 服务管理：

```sh
opkg install adgod-home_1.0.2-1_*.ipk
/etc/init.d/adgod-home enable
/etc/init.d/adgod-home start
/etc/init.d/adgod-home status
/etc/init.d/adgod-home restart
/etc/init.d/adgod-home stop
```

4. 配置与 `dnsmasq` 串联：

```sh
sh /usr/share/adgod-home/setup-dnsmasq.sh --mode chain --port 5353
# 回滚
sh /usr/share/adgod-home/setup-dnsmasq.sh --mode restore
```

---

## 本地构建与 CLI 参数

```powershell
# 1. 打包内嵌前端（复用仓库根 node_modules\@esbuild\win32-x64\esbuild.exe）
python web/build.py

# 2. 构建完整单二进制（含 DoQ）
cargo build --release --locked

# 3. OpenWrt 低闪存裁剪检查（不含 DoQ）
cargo check --release --locked --no-default-features

# 4. 启动（首次运行自动在 :3000 打开安装向导）
./target/release/adgod-home --config AdGodHome.yaml --work-dir work
```

- `--config <path>`：YAML 配置文件路径（默认 `AdGodHome.yaml`）
- `--work-dir <path>`：运行数据目录（默认 `work`）
- `--web-addr <host:port>`：覆盖 Web 控制台监听地址（如 `0.0.0.0:3000`）
- `--pidfile <path>`：可选 PID 文件路径（供 OpenWrt `procd` / init 脚本使用）

更多细节见：[docker/README.md](./docker/README.md) ｜ [openwrt/README.md](./openwrt/README.md)
