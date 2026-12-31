# AdGod Home — OpenWrt 部署与 PassWall / OpenClash 共存指南

`adgod-home` 采用 **Rust** 编写，无 GC 堆翻倍峰值，低闪存构建（`--no-default-features --profile openwrt`）可关闭 DoQ（QUIC）以进一步压缩体积，非常适合 128MB / 256MB 内存路由器。

## 1. 编译 `.ipk`

将 `home/openwrt` 放入 OpenWrt SDK 的 `package/adgod-home` 目录后执行：

```bash
make package/adgod-home/compile V=s
```

产物位于 `bin/packages/<arch>/base/adgod-home_1.0.1-1_<arch>.ipk`。

## 2. 安装与启动

```sh
opkg install adgod-home_1.0.1-1_*.ipk
/etc/init.d/adgod-home enable
/etc/init.d/adgod-home start
```

首次启动打开 `http://<路由器IP>:3000` 完成安装向导（推荐将 DNS 端口设为 `5353` 以便与 `dnsmasq` 安全串联）。

## 3. 接管 / 串联 `dnsmasq`

- **串联模式（推荐，兼容 PassWall / OpenClash）**：
  `dnsmasq` 保留 `:53` 处理局域网 DHCP 主机名解析，将外网 DNS 转发到 AdGod Home `:5353`：
  ```sh
  sh /usr/share/adgod-home/setup-dnsmasq.sh --mode chain --port 5353
  ```
- **主接管模式**：
  `dnsmasq` 移至 `:5353`，AdGod Home 直接监听 `:53`（可识别局域网真实客户端 IP）：
  ```sh
  sh /usr/share/adgod-home/setup-dnsmasq.sh --mode primary --port 5353
  ```
  并在 AdGod Home 上游 DNS 中添加：`[/lan/]127.0.0.1:5353`。
- **一键回滚**：
  ```sh
  sh /usr/share/adgod-home/setup-dnsmasq.sh --mode restore
  ```

## 4. 与 PassWall / OpenClash 共存建议

- 在 AdGod Home **DNS 设置** 中点击 **OpenWrt 分流模板**，将国内域名分流至 `223.5.5.5`：
  ```text
  [/cn/taobao.com/qq.com/bilibili.com/baidu.com/]223.5.5.5
  [/lan/local/]127.0.0.1:5353
  ```
- 若需将 DoH 请求经过代理软件出站，可在 **上游代理** 中填写 `socks5://127.0.0.1:1080` 或 `http://127.0.0.1:7890`。

## 5. 低内存路由器优化建议

- `querylog.size_memory` 建议保持 `500–2000`，`work_dir` 可挂载在 `/tmp/adgod-home` 或外置 U 盘以减少路由器 Flash 擦写。
- 内置 SQLite 统计与查询日志默认每 5 秒内存聚合批量刷盘，不会在每次 DNS 查询时直接写闪存。
