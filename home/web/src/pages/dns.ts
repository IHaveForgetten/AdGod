import { apiFetch, esc, toast } from "../api";
import { isZh, t } from "../i18n";

export async function renderDnsPage(container: HTMLElement): Promise<void> {
  let info: any;
  try {
    info = await apiFetch("/control/dns_info");
  } catch (e: any) {
    container.innerHTML = `<div class="notice err">${esc(e.message)}</div>`;
    return;
  }
  const c = info.config;
  const cache = info.cache;

  container.innerHTML = `
    <div class="grid-2 mb-3">
      <div class="card">
        <div class="card-header">
          <h3 class="card-title">${isZh() ? "上游 DNS 服务器" : "Upstream DNS Servers"}</h3>
          <div class="row">
            <button class="btn btn-sm" id="dns-tpl-cn">${isZh() ? "OpenWrt 分流模板" : "China Split Template"}</button>
            <button class="btn btn-sm" id="dns-test">${esc(t("testUpstreams"))}</button>
          </div>
        </div>
        <div class="field">
          <textarea class="textarea" id="d-upstreams" style="min-height:150px;">${esc((c.upstream_dns || []).join("\n"))}</textarea>
          <span class="muted small">${isZh() ? "支持 udp/tcp/https/tls/quic 以及域名分流（如 <code>[/cn/]223.5.5.5</code>、<code>[/lan/]127.0.0.1:5353</code>）。" : "Supports udp/tcp/https/tls/quic and split routing like <code>[/cn/]223.5.5.5</code>."}</span>
        </div>
        <div id="dns-test-out" class="mb-2"></div>
        <div class="field">
          <label>${isZh() ? "查询策略" : "Upstream Mode"}</label>
          <select class="select" id="d-mode">
            <option value="load_balance" ${c.upstream_mode === "load_balance" ? "selected" : ""}>${isZh() ? "负载均衡（优先低延迟）" : "Load-balancing (lowest RTT)"}</option>
            <option value="parallel" ${c.upstream_mode === "parallel" ? "selected" : ""}>${isZh() ? "并行请求（最快响应）" : "Parallel requests"}</option>
            <option value="fastest_addr" ${c.upstream_mode === "fastest_addr" ? "selected" : ""}>${isZh() ? "最快 IP 地址" : "Fastest IP address"}</option>
          </select>
        </div>
        <div class="grid-2">
          <div class="field">
            <label>Bootstrap DNS</label>
            <textarea class="textarea" id="d-bootstrap" style="min-height:76px;">${esc((c.bootstrap_dns || []).join("\n"))}</textarea>
          </div>
          <div class="field">
            <label>${isZh() ? "后备 DNS (Fallback)" : "Fallback DNS"}</label>
            <textarea class="textarea" id="d-fallback" style="min-height:76px;">${esc((c.fallback_dns || []).join("\n"))}</textarea>
          </div>
        </div>
        <div class="field">
          <label>${isZh() ? "上游代理（可选，支持 DoH）" : "Upstream Proxy (optional, for DoH)"}</label>
          <input class="input mono" id="d-proxy" value="${esc(c.upstream_proxy || "")}" placeholder="socks5://127.0.0.1:1080 / http://127.0.0.1:7890" />
        </div>
      </div>

      <div class="card">
        <h3 class="card-title mb-2">${isZh() ? "监听、拦截模式与安全" : "Listen, Blocking Mode & Safety"}</h3>
        <div class="grid-2">
          <div class="field">
            <label>${isZh() ? "DNS 端口（OpenWrt 推荐 5353）" : "DNS Port"}</label>
            <input class="input mono" id="d-port" type="number" min="1" max="65535" value="${c.port}" />
          </div>
          <div class="field">
            <label>${isZh() ? "速率限制 (QPS/客户端, 0关闭)" : "Rate limit (QPS/client, 0=off)"}</label>
            <input class="input mono" id="d-rl" type="number" min="0" value="${c.ratelimit}" />
          </div>
        </div>
        <div class="field">
          <label>${isZh() ? "速率限制白名单 (IP/CIDR，逗号分隔)" : "Rate Limit Whitelist"}</label>
          <input class="input mono" id="d-rl-wl" value="${esc((c.ratelimit_whitelist || []).join(", "))}" placeholder="192.168.1.0/24" />
        </div>
        <div class="field">
          <label>${isZh() ? "拦截模式" : "Blocking Mode"}</label>
          <select class="select" id="d-bmode">
            <option value="default" ${c.blocking_mode === "default" ? "selected" : ""}>${isZh() ? "默认 (0.0.0.0 / ::)" : "Default (0.0.0.0 / ::)"}</option>
            <option value="nxdomain" ${c.blocking_mode === "nxdomain" ? "selected" : ""}>NXDOMAIN</option>
            <option value="null_ip" ${c.blocking_mode === "null_ip" ? "selected" : ""}>NULL IP (0.0.0.0 / ::)</option>
            <option value="custom_ip" ${c.blocking_mode === "custom_ip" ? "selected" : ""}>${isZh() ? "自定义 IP" : "Custom IP"}</option>
          </select>
        </div>
        <div class="grid-2">
          <div class="field"><label>${isZh() ? "自定义 IPv4" : "Custom IPv4"}</label><input class="input mono" id="d-bip4" value="${esc(c.blocking_ipv4 || "")}" placeholder="192.168.1.2" /></div>
          <div class="field"><label>${isZh() ? "自定义 IPv6" : "Custom IPv6"}</label><input class="input mono" id="d-bip6" value="${esc(c.blocking_ipv6 || "")}" placeholder="::1" /></div>
        </div>
        <div class="grid-2 mt-1">
          <label class="switch small"><input type="checkbox" id="d-refuse-any" ${c.refuse_any ? "checked" : ""} /><span>${isZh() ? "拒绝 ANY 查询" : "Refuse ANY"}</span></label>
          <label class="switch small"><input type="checkbox" id="d-dnssec" ${c.enable_dnssec ? "checked" : ""} /><span>${isZh() ? "启用 DNSSEC" : "Enable DNSSEC"}</span></label>
          <label class="switch small"><input type="checkbox" id="d-no6" ${c.disable_ipv6 ? "checked" : ""} /><span>${isZh() ? "禁用 IPv6 (AAAA)" : "Disable IPv6"}</span></label>
          <label class="switch small"><input type="checkbox" id="d-ecs" ${c.edns_client_subnet_enabled ? "checked" : ""} /><span>EDNS Client Subnet</span></label>
        </div>
        <div class="field mt-2">
          <label>${isZh() ? "自定义 ECS IP（留空则使用客户端公网 IP）" : "Custom ECS IP (optional)"}</label>
          <input class="input mono" id="d-ecs-ip" value="${esc(c.edns_client_subnet_custom_ip || "")}" />
        </div>
      </div>
    </div>

    <div class="card mb-3">
      <div class="card-header">
        <h3 class="card-title">${isZh() ? "DNS 缓存与乐观缓存" : "DNS Cache & Optimistic Caching"}</h3>
        <div class="row">
          <span class="badge badge-info">${cache.entries}/${cache.size} · ${cache.hitRate}% (${isZh() ? "乐观命中" : "optimistic"}: ${cache.optimisticHits})</span>
          <button class="btn btn-sm" id="dns-clear-cache">${esc(t("clearCache"))}</button>
        </div>
      </div>
      <div class="grid-4">
        <div class="field" style="justify-content:center;">
          <label class="switch"><input type="checkbox" id="d-cache-on" ${c.cache_enabled ? "checked" : ""} /><span>${isZh() ? "启用缓存" : "Cache Enabled"}</span></label>
          <label class="switch mt-1"><input type="checkbox" id="d-cache-opt" ${c.cache_optimistic ? "checked" : ""} /><span>${isZh() ? "乐观缓存" : "Optimistic Cache"}</span></label>
        </div>
        <div class="field"><label>${isZh() ? "缓存容量（条）" : "Cache Size"}</label><input class="input mono" id="d-cache-size" type="number" value="${c.cache_size}" /></div>
        <div class="field"><label>${isZh() ? "最小 TTL (秒)" : "Min TTL (s)"}</label><input class="input mono" id="d-ttl-min" type="number" value="${c.cache_ttl_min}" /></div>
        <div class="field"><label>${isZh() ? "最大 TTL (秒)" : "Max TTL (s)"}</label><input class="input mono" id="d-ttl-max" type="number" value="${c.cache_ttl_max}" /></div>
      </div>
    </div>

    <div class="row" style="justify-content:flex-end;">
      <button class="btn btn-primary" id="dns-save">${esc(t("save"))}</button>
    </div>
  `;

  const lines = (sel: string) =>
    (container.querySelector(sel) as HTMLTextAreaElement).value
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);

  container.querySelector("#dns-tpl-cn")?.addEventListener("click", () => {
    const ta = container.querySelector("#d-upstreams") as HTMLTextAreaElement;
    ta.value = [
      "https://dns.alidns.com/dns-query",
      "https://doh.pub/dns-query",
      "[/cn/taobao.com/qq.com/bilibili.com/baidu.com/]223.5.5.5",
      "[/lan/local/]127.0.0.1:5353",
    ].join("\n");
    toast(isZh() ? "已填入分流模板，记得点击保存" : "Split routing template applied");
  });

  container.querySelector("#dns-test")?.addEventListener("click", async () => {
    const out = container.querySelector("#dns-test-out") as HTMLElement;
    out.innerHTML = `<span class="small muted">${isZh() ? "正在探测..." : "Testing..."}</span>`;
    try {
      const res = await apiFetch("/control/test_upstream_dns", {
        method: "POST",
        body: JSON.stringify({ upstream_dns: lines("#d-upstreams") }),
      });
      out.innerHTML = (res.results || [])
        .map(
          (r: any) =>
            `<div class="small ${r.ok ? "text-accent" : "text-danger"} mono">${r.ok ? "OK" : "ERR"} ${esc(r.upstream)} ${r.latencyMs != null ? `(${r.latencyMs}ms)` : esc(r.error || "")}</div>`
        )
        .join("");
    } catch (e: any) {
      out.innerHTML = `<div class="small text-danger">${esc(e.message)}</div>`;
    }
  });

  container.querySelector("#dns-clear-cache")?.addEventListener("click", async () => {
    await apiFetch("/control/cache_clear", { method: "POST" });
    toast(t("cleared"));
    renderDnsPage(container);
  });

  container.querySelector("#dns-save")?.addEventListener("click", async () => {
    const payload = {
      upstreamDns: lines("#d-upstreams"),
      upstreamMode: (container.querySelector("#d-mode") as HTMLSelectElement).value,
      bootstrapDns: lines("#d-bootstrap"),
      fallbackDns: lines("#d-fallback"),
      upstreamProxy: (container.querySelector("#d-proxy") as HTMLInputElement).value.trim(),
      port: parseInt((container.querySelector("#d-port") as HTMLInputElement).value, 10) || 53,
      ratelimit: parseInt((container.querySelector("#d-rl") as HTMLInputElement).value, 10) || 0,
      ratelimitWhitelist: (container.querySelector("#d-rl-wl") as HTMLInputElement).value
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      blockingMode: (container.querySelector("#d-bmode") as HTMLSelectElement).value,
      blockingIpv4: (container.querySelector("#d-bip4") as HTMLInputElement).value.trim(),
      blockingIpv6: (container.querySelector("#d-bip6") as HTMLInputElement).value.trim(),
      refuseAny: (container.querySelector("#d-refuse-any") as HTMLInputElement).checked,
      enableDnssec: (container.querySelector("#d-dnssec") as HTMLInputElement).checked,
      disableIpv6: (container.querySelector("#d-no6") as HTMLInputElement).checked,
      ednsClientSubnetEnabled: (container.querySelector("#d-ecs") as HTMLInputElement).checked,
      ednsClientSubnetCustomIp: (container.querySelector("#d-ecs-ip") as HTMLInputElement).value.trim(),
      cacheEnabled: (container.querySelector("#d-cache-on") as HTMLInputElement).checked,
      cacheOptimistic: (container.querySelector("#d-cache-opt") as HTMLInputElement).checked,
      cacheSize: parseInt((container.querySelector("#d-cache-size") as HTMLInputElement).value, 10) || 4096,
      cacheTtlMin: parseInt((container.querySelector("#d-ttl-min") as HTMLInputElement).value, 10) || 0,
      cacheTtlMax: parseInt((container.querySelector("#d-ttl-max") as HTMLInputElement).value, 10) || 86400,
    };
    try {
      await apiFetch("/control/dns_config", { method: "POST", body: JSON.stringify(payload) });
      toast(t("saved"));
      renderDnsPage(container);
    } catch (e: any) {
      toast(e.message, true);
    }
  });
}
