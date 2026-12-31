#!/bin/sh
# Configure OpenWrt dnsmasq integration for AdGod Home.
# Modes:
#   --mode chain   (RECOMMENDED with PassWall / OpenClash): dnsmasq stays on :53,
#                  forwards queries to AdGod Home on :5353 (or --port <N>).
#   --mode primary (AdGod Home listens on :53): moves dnsmasq to :5353 for LAN DHCP PTR.
#   --mode restore : rolls back dnsmasq settings to default.

set -e

MODE=""
PORT="5353"

while [ $# -gt 0 ]; do
  case "$1" in
    --mode)
      MODE="$2"
      shift 2
      ;;
    --port)
      PORT="$2"
      shift 2
      ;;
    *)
      echo "Unknown argument: $1"
      echo "Usage: $0 --mode <chain|primary|restore> [--port 5353]"
      exit 1
      ;;
  esac
done

case "$MODE" in
  chain)
    echo "[AdGod Home] Configuring dnsmasq chain mode -> 127.0.0.1#${PORT}"
    uci -q set dhcp.@dnsmasq[0].noresolv='1'
    uci -q delete dhcp.@dnsmasq[0].server || true
    uci add_list dhcp.@dnsmasq[0].server="127.0.0.1#${PORT}"
    uci -q set dhcp.@dnsmasq[0].cachesize='0'
    uci commit dhcp
    /etc/init.d/dnsmasq restart
    echo "[AdGod Home] Done. Make sure AdGod Home DNS port is set to ${PORT}."
    ;;
  primary)
    echo "[AdGod Home] Moving dnsmasq to port ${PORT} so AdGod Home can bind :53"
    uci -q set dhcp.@dnsmasq[0].port="${PORT}"
    uci -q set dhcp.@dnsmasq[0].noresolv='0'
    uci commit dhcp
    /etc/init.d/dnsmasq restart
    echo "[AdGod Home] Done. Set AdGod Home DNS port to 53 and add [/lan/]127.0.0.1:${PORT} as local upstream."
    ;;
  restore)
    echo "[AdGod Home] Restoring dnsmasq defaults"
    uci -q set dhcp.@dnsmasq[0].port='53'
    uci -q set dhcp.@dnsmasq[0].noresolv='0'
    uci -q delete dhcp.@dnsmasq[0].server || true
    uci -q delete dhcp.@dnsmasq[0].cachesize || true
    uci commit dhcp
    /etc/init.d/dnsmasq restart
    echo "[AdGod Home] dnsmasq restored."
    ;;
  *)
    echo "Usage: $0 --mode <chain|primary|restore> [--port 5353]"
    exit 1
    ;;
esac
