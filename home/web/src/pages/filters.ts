import { apiFetch, esc, fmtNum, toast } from "../api";
import { isZh, t } from "../i18n";
import type { DnsRewrite, FilterListEntry, SafeSearchConfig, ServiceDef } from "../types";

let activeTab: "blocklists" | "allowlists" | "rewrites" | "services" | "rules" = "blocklists";

interface FilteringData {
  enabled: boolean;
  intervalHours: number;
  filters: FilterListEntry[];
  whitelistFilters: FilterListEntry[];
  userRules: string[];
  rewrites: DnsRewrite[];
  safeBrowsingEnabled: boolean;
  parentalEnabled: boolean;
  safeSearch: SafeSearchConfig;
  blockedServices: string[];
  servicesCatalog: ServiceDef[];
  totalRules: number;
}

export async function renderFiltersPage(container: HTMLElement): Promise<void> {
  let data: FilteringData;
  try {
    data = await apiFetch<FilteringData>("/control/filtering/status");
  } catch (e: any) {
    container.innerHTML = `<div class="notice err">${esc(e.message)}</div>`;
    return;
  }

  const renderListSection = (lists: FilterListEntry[], isWhitelist: boolean): string => `
    <div class="space-between mb-2">
      <div class="small muted">${isZh() ? `当前总生效规则：${fmtNum(data.totalRules)}` : `Total compiled rules: ${fmtNum(data.totalRules)}`}</div>
      <div class="row">
        <button class="btn btn-sm" id="fl-refresh">${esc(t("checkUpdates"))}</button>
      </div>
    </div>
    <div class="table-wrap mb-3">
      <table>
        <thead>
          <tr>
            <th style="width:60px;">${isZh() ? "启用" : "On"}</th>
            <th>${isZh() ? "名称 / URL" : "Name / URL"}</th>
            <th>${isZh() ? "规则数" : "Rules"}</th>
            <th>${isZh() ? "上次更新" : "Updated"}</th>
            <th style="text-align:right;">${isZh() ? "操作" : "Action"}</th>
          </tr>
        </thead>
        <tbody>
          ${
            lists.length === 0
              ? `<tr><td colspan="5" class="muted" style="text-align:center;padding:20px;">${esc(t("noData"))}</td></tr>`
              : lists
                  .map(
                    (f) => `
                  <tr>
                    <td><input type="checkbox" data-toggle-list="${esc(f.id)}" ${f.enabled ? "checked" : ""} /></td>
                    <td>
                      <div class="fw-600">${esc(f.name)} ${f.builtin ? `<span class="badge badge-ok">Built-in</span>` : ""}</div>
                      <div class="mono small muted" style="word-break:break-all;">${esc(f.url)}</div>
                      ${f.last_error ? `<div class="small text-danger">${esc(f.last_error)}</div>` : ""}
                    </td>
                    <td class="mono">${fmtNum(f.rules_count)}</td>
                    <td class="small muted">${esc(f.last_updated || "-")}</td>
                    <td style="text-align:right;">
                      ${f.builtin ? "" : `<button class="btn btn-sm btn-danger" data-del-list="${esc(f.id)}">${esc(t("delete"))}</button>`}
                    </td>
                  </tr>`
                  )
                  .join("")
          }
        </tbody>
      </table>
    </div>
    <form class="row" id="fl-add-form" style="align-items:flex-end;">
      <div class="field" style="flex:1;min-width:160px;margin:0;">
        <label>${isZh() ? "清单名称" : "List Name"}</label>
        <input class="input" id="fl-name" placeholder="My Filter List" />
      </div>
      <div class="field" style="flex:2;min-width:240px;margin:0;">
        <label>URL</label>
        <input class="input" id="fl-url" placeholder="https://example.com/dns-rules.txt" required />
      </div>
      <button class="btn btn-primary" type="submit">${esc(t("add"))}</button>
    </form>
  `;

  let bodyHtml = "";
  if (activeTab === "blocklists") {
    bodyHtml = renderListSection(data.filters, false);
  } else if (activeTab === "allowlists") {
    bodyHtml = renderListSection(data.whitelistFilters, true);
  } else if (activeTab === "rewrites") {
    bodyHtml = `
      <p class="muted small" style="margin:0 0 12px;">${isZh() ? "支持精确域名与泛域名（如 <code>*.lan</code>）重写为 IPv4、IPv6 或 CNAME 目标域名。" : "Exact and wildcard (e.g. <code>*.lan</code>) rewrites to IPv4, IPv6, or CNAME."}</p>
      <div class="table-wrap mb-3">
        <table>
          <thead><tr><th>${isZh() ? "域名 / 泛域名" : "Domain"}</th><th>${isZh() ? "目标地址 (IP/CNAME)" : "Answer"}</th><th style="text-align:right;">${isZh() ? "操作" : "Action"}</th></tr></thead>
          <tbody>
            ${
              data.rewrites.length === 0
                ? `<tr><td colspan="3" class="muted" style="text-align:center;padding:20px;">${esc(t("noData"))}</td></tr>`
                : data.rewrites
                    .map(
                      (r, i) => `<tr>
                        <td class="mono fw-600">${esc(r.domain)}</td>
                        <td class="mono">${esc(r.answer)}</td>
                        <td style="text-align:right;"><button class="btn btn-sm btn-danger" data-del-rw="${i}">${esc(t("delete"))}</button></td>
                      </tr>`
                    )
                    .join("")
            }
          </tbody>
        </table>
      </div>
      <form class="row" id="rw-form" style="align-items:flex-end;">
        <div class="field" style="flex:1;min-width:180px;margin:0;"><label>${isZh() ? "域名" : "Domain"}</label><input class="input mono" id="rw-dom" placeholder="*.home.lan" required /></div>
        <div class="field" style="flex:1;min-width:180px;margin:0;"><label>${isZh() ? "目标 IP 或域名" : "Answer"}</label><input class="input mono" id="rw-ans" placeholder="192.168.1.10" required /></div>
        <button class="btn btn-primary" type="submit">${esc(t("add"))}</button>
      </form>
    `;
  } else if (activeTab === "services") {
    const blockedSet = new Set(data.blockedServices);
    bodyHtml = `
      <div class="space-between mb-2">
        <span class="small muted">${isZh() ? `已禁用 ${blockedSet.size} / ${data.servicesCatalog.length} 个常见服务` : `${blockedSet.size} / ${data.servicesCatalog.length} services blocked`}</span>
        <button class="btn btn-primary btn-sm" id="svc-save">${esc(t("save"))}</button>
      </div>
      <div class="service-grid">
        ${data.servicesCatalog
          .map((s) => {
            const on = blockedSet.has(s.id);
            return `<label class="service-tile ${on ? "blocked" : ""}">
              <div>
                <div class="fw-600 small">${esc(s.name)}</div>
                <div class="muted" style="font-size:11px;">${esc(s.category)}</div>
              </div>
              <input type="checkbox" data-svc="${esc(s.id)}" ${on ? "checked" : ""} />
            </label>`;
          })
          .join("")}
      </div>
    `;
  } else {
    bodyHtml = `
      <div class="field">
        <label>${isZh() ? "自定义 DNS 过滤规则（每行一条）" : "Custom DNS Filtering Rules (one per line)"}</label>
        <textarea class="textarea" id="cr-text" style="min-height:220px;" placeholder="||ads.example.com^&#10;@@||ok.example.com^&#10;0.0.0.0 tracker.example&#10;/^ad-\d+\.example\.net$/&#10;||only-kids.example^$client='192.168.1.50'&#10;||app.lan^$dnsrewrite=NOERROR;A;192.168.1.20">${esc(data.userRules.join("\n"))}</textarea>
      </div>
      <div class="row mb-3">
        <button class="btn btn-primary" id="cr-save">${esc(t("save"))}</button>
        <span class="small muted">${isZh() ? "支持 ||domain^、@@||domain^、hosts、/regex/、$important、$client、$dnstype、$dnsrewrite、$denyallow" : "Supports ||domain^, @@||domain^, hosts, /regex/, $important, $client, $dnstype, $dnsrewrite, $denyallow"}</span>
      </div>
      <div class="card" style="background:var(--bg-subtle);">
        <h4 style="margin:0 0 8px;">${esc(t("checkDomain"))}</h4>
        <div class="row">
          <input class="input mono" id="chk-dom" style="max-width:260px;" placeholder="doubleclick.net" />
          <select class="select" id="chk-type" style="max-width:100px;">
            <option>A</option><option>AAAA</option><option>CNAME</option><option>HTTPS</option><option>TXT</option>
          </select>
          <input class="input mono" id="chk-client" style="max-width:160px;" placeholder="192.168.1.50" />
          <button class="btn" id="chk-run">${isZh() ? "检测" : "Check"}</button>
        </div>
        <div id="chk-result" class="mt-2 small"></div>
      </div>
    `;
  }

  container.innerHTML = `
    <div class="card mb-3">
      <div class="row" style="gap:20px;flex-wrap:wrap;">
        <label class="switch"><input type="checkbox" id="flt-enabled" ${data.enabled ? "checked" : ""} /><span>${isZh() ? "DNS 广告过滤" : "DNS Filtering"}</span></label>
        <label class="switch"><input type="checkbox" id="flt-sb" ${data.safeBrowsingEnabled ? "checked" : ""} /><span>${isZh() ? "浏览安全" : "Safe Browsing"}</span></label>
        <label class="switch"><input type="checkbox" id="flt-parental" ${data.parentalEnabled ? "checked" : ""} /><span>${isZh() ? "家长控制（成人拦截）" : "Parental Control"}</span></label>
        <label class="switch"><input type="checkbox" id="flt-ss" ${data.safeSearch.enabled ? "checked" : ""} /><span>${isZh() ? "安全搜索强制" : "Safe Search"}</span></label>
      </div>
    </div>

    <div class="card">
      <div class="card-header">
        <div class="tabs">
          ${(
            [
              ["blocklists", t("tabBlocklists")],
              ["allowlists", t("tabAllowlists")],
              ["rewrites", t("tabRewrites")],
              ["services", t("tabServices")],
              ["rules", t("tabCustomRules")],
            ] as const
          )
            .map(([k, lbl]) => `<button class="tab-btn ${activeTab === k ? "active" : ""}" data-tab="${k}">${esc(lbl)}</button>`)
            .join("")}
        </div>
      </div>
      ${bodyHtml}
    </div>
  `;

  // Global protection quick switches
  const saveQuickFlags = async (patch: Record<string, any>) => {
    try {
      await apiFetch("/control/filtering/config", { method: "POST", body: JSON.stringify(patch) });
      toast(t("saved"));
    } catch (e: any) {
      toast(e.message, true);
    }
  };
  container.querySelector("#flt-enabled")?.addEventListener("change", (e) => saveQuickFlags({ enabled: (e.target as HTMLInputElement).checked }));
  container.querySelector("#flt-sb")?.addEventListener("change", (e) => saveQuickFlags({ safeBrowsingEnabled: (e.target as HTMLInputElement).checked }));
  container.querySelector("#flt-parental")?.addEventListener("change", (e) => saveQuickFlags({ parentalEnabled: (e.target as HTMLInputElement).checked }));
  container.querySelector("#flt-ss")?.addEventListener("change", (e) => saveQuickFlags({ safeSearch: { ...data.safeSearch, enabled: (e.target as HTMLInputElement).checked } }));

  container.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeTab = (btn as HTMLElement).dataset.tab as any;
      renderFiltersPage(container);
    });
  });

  const isWl = activeTab === "allowlists";
  container.querySelector("#fl-refresh")?.addEventListener("click", async () => {
    toast(isZh() ? "正在更新订阅清单..." : "Updating filter lists...");
    try {
      const res = await apiFetch("/control/filtering/refresh", { method: "POST", body: JSON.stringify({ whitelist: isWl }) });
      toast(isZh() ? `已更新 ${res.updated} 个列表，总规则 ${res.totalRules}` : `Updated ${res.updated} lists (${res.totalRules} rules)`);
      renderFiltersPage(container);
    } catch (e: any) {
      toast(e.message, true);
    }
  });
  container.querySelectorAll("[data-toggle-list]").forEach((cb) => {
    cb.addEventListener("change", async () => {
      const id = (cb as HTMLElement).dataset.toggleList!;
      await apiFetch("/control/filtering/set_url", { method: "POST", body: JSON.stringify({ id, enabled: (cb as HTMLInputElement).checked, whitelist: isWl }) });
      toast(t("saved"));
      renderFiltersPage(container);
    });
  });
  container.querySelectorAll("[data-del-list]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = (btn as HTMLElement).dataset.delList!;
      await apiFetch("/control/filtering/remove_url", { method: "POST", body: JSON.stringify({ id, whitelist: isWl }) });
      toast(t("deleted"));
      renderFiltersPage(container);
    });
  });
  container.querySelector("#fl-add-form")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const name = (container.querySelector("#fl-name") as HTMLInputElement).value.trim();
    const url = (container.querySelector("#fl-url") as HTMLInputElement).value.trim();
    try {
      await apiFetch("/control/filtering/add_url", { method: "POST", body: JSON.stringify({ name, url, whitelist: isWl }) });
      toast(t("saved"));
      renderFiltersPage(container);
    } catch (err: any) {
      toast(err.message, true);
    }
  });

  // Rewrites
  container.querySelector("#rw-form")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const domain = (container.querySelector("#rw-dom") as HTMLInputElement).value.trim();
    const answer = (container.querySelector("#rw-ans") as HTMLInputElement).value.trim();
    try {
      await apiFetch("/control/rewrite/add", { method: "POST", body: JSON.stringify({ domain, answer, enabled: true }) });
      toast(t("saved"));
      renderFiltersPage(container);
    } catch (err: any) {
      toast(err.message, true);
    }
  });
  container.querySelectorAll("[data-del-rw]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const rw = data.rewrites[parseInt((btn as HTMLElement).dataset.delRw!, 10)];
      await apiFetch("/control/rewrite/delete", { method: "POST", body: JSON.stringify(rw) });
      toast(t("saved"));
      renderFiltersPage(container);
    });
  });

  // Blocked services
  container.querySelector("#svc-save")?.addEventListener("click", async () => {
    const blockedServices: string[] = [];
    container.querySelectorAll("[data-svc]").forEach((cb) => {
      if ((cb as HTMLInputElement).checked) blockedServices.push((cb as HTMLElement).dataset.svc!);
    });
    await apiFetch("/control/filtering/config", { method: "POST", body: JSON.stringify({ blockedServices }) });
    toast(t("saved"));
    renderFiltersPage(container);
  });

  // Custom rules & checker
  container.querySelector("#cr-save")?.addEventListener("click", async () => {
    const text = (container.querySelector("#cr-text") as HTMLTextAreaElement).value;
    const rules = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
    const res = await apiFetch("/control/filtering/set_rules", { method: "POST", body: JSON.stringify({ rules }) });
    toast(isZh() ? `已保存，总规则 ${res.totalRules}` : `Saved (${res.totalRules} rules)`);
  });
  container.querySelector("#chk-run")?.addEventListener("click", async () => {
    const name = (container.querySelector("#chk-dom") as HTMLInputElement).value.trim();
    const qtype = (container.querySelector("#chk-type") as HTMLSelectElement).value;
    const client = (container.querySelector("#chk-client") as HTMLInputElement).value.trim();
    const out = container.querySelector("#chk-result") as HTMLElement;
    if (!name) return;
    try {
      const qs = new URLSearchParams({ name, qtype });
      if (client) qs.set("client", client);
      const res = await apiFetch(`/control/filtering/check_host?${qs.toString()}`);
      out.innerHTML = `<div class="notice ${res.status === "allowed" || res.status === "allowed_whitelist" ? "ok" : "err"}">
        <b>${esc(res.reason)}</b> (${esc(res.status)})${res.rule ? ` — <span class="mono">${esc(res.rule)}</span>` : ""}${res.listId ? ` <span class="badge badge-muted">${esc(res.listId)}</span>` : ""}
      </div>`;
    } catch (err: any) {
      out.innerHTML = `<div class="notice err">${esc(err.message)}</div>`;
    }
  });
}
