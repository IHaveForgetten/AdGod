# AdGod Home — Docker / NAS 部署指南

支持 `linux/amd64` 与 `linux/arm64`，运行期为极简 Alpine + 静态 Rust 单二进制（常驻内存约 12–28 MB）。

## 1. 快速启动（推荐 Host 网络）

```bash
cd home/docker
docker compose up -d
```

首次启动请访问 `http://<NAS-IP>:3000` 完成安装向导（监听网卡、端口、管理员账号密码），配置与数据将持久化至：
- `/opt/adgod-home/conf/AdGodHome.yaml`
- `/opt/adgod-home/work/`（SQLite `stats.db`、查询日志 `querylog.jsonl`、缓存规则清单 `filters/`）

## 2. 构建多架构镜像（linux/amd64 + linux/arm64）

```bash
cd home
docker buildx build \
  --platform linux/amd64,linux/arm64 \
  -f docker/Dockerfile \
  -t adgod/adgod-home:1.0.1 \
  -t adgod/adgod-home:latest \
  .
```

## 3. 常见 NAS 注意事项

- **群晖 (Synology DSM)** / **威联通 (QNAP)** / **飞牛 OS (fnOS)** / **Unraid**：
  - 若宿主机 `53` 端口被 `systemd-resolved` 或内置 DNS 占用，可在 Debian/Ubuntu 上关闭 stub listener，或在 AdGod Home 安装向导中改为自定义端口（如 `5353`）配合软路由转发。
  - 若 `80/443` 端口已被 NAS 反代占用，向导中将 Web 管理端口设为 `3080`、HTTPS/DoH 端口设为 `3443` 即可。
  - **推荐 `network_mode: host`**，以便在统计与客户端策略中准确识别每个局域网设备的真实 IP。
