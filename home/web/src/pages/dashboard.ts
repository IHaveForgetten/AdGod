import { apiFetch, esc, fmtNum, fmtPct, toast } from "../api";
import { mountTimelineChart, renderSparkline } from "../charts";
import { isZh, t } from "../i18n";
import type { ServerStatus, StatisticsBundle } from "../types";

let selectedRange: "24h" | "7d" | "30d" | "all" = "24h";

export async function renderDashboardPage(
  container: HTMLElement,
  status: ServerStatus,
  onStatusChanged: () => void,
  onOpenImport?: () => void
): Promise<void> {
  container.innerHTML = `<div class="muted">${isZh() ? "正在加载统计数据..." : "Loading statistics..."}</div>`;

  let stats: StatisticsBundle;
  try {
    stats = await apiFetch<StatisticsBundle>(`/control/stats?range=${selectedRange}`);
  } catch (e: any) {
    container.innerHTML = `<div class="notice err">${esc(e.message)}</div>`;
    return;
  }

  const ov = stats.overview;
  const totalBlocked = ov.adsBlocked + ov.trackersBlocked + ov.dnsBlocked;
  const threatsBlocked = ov.threatsBlocked;
  const allBlocked = totalBlocked + threatsBlocked;
  const tl = ov.timeline;

  const sparkTotal = tl.map((p) => p.totalRequests);
  const sparkBlocked = tl.map((p) => p.adsBlocked + p.trackersBlocked + p.dnsBlocked);
  const sparkThreats = tl.map((p) => p.threatsBlocked);
  const sparkCache = tl.map((p) => (p.totalRequests > 0 ? p.totalRequests - (p.adsBlocked + p.trackersBlocked + p.threatsBlocked + p.dnsBlocked) : 0));

  const renderBarTable = (
    title: string,
    rows: { label: string; sub?: string; count: number; total: number; color: string; actionHtml?: string }[]
  ): string => {
    const max = Math.max(...rows.map((r) => r.count), 1);
    return `
      <div class="card">
        <div class="card-header"><h3 class="card-title">${esc(title)}</h3></div>
        ${
          rows.length === 0
            ? `<div class="muted small" style="padding:18px 0;text-align:center;">${esc(t("noData"))}</div>`
            : `<div class="table-wrap"><table>
                <tbody>
                  ${rows
                    .slice(0, 8)
                    .map(
                      (r) => `
                    <tr>
                      <td style="max-width:210px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">
                        <div class="mono" title="${esc(r.label)}">${esc(r.label)}</div>
                        ${r.sub ? `<div class="muted small">${esc(r.sub)}</div>` : ""}
                      </td>
                      <td style="width:96px;">
                        <div class="bar-track"><div class="bar-fill" style="width:${Math.min(100, (r.count / max) * 100)}%;background:${r.color};"></div></div>
                      </td>
                      <td style="text-align:right;white-space:nowrap;width:82px;">
                        <b>${fmtNum(r.count)}</b>
                        <div class="muted small">${fmtPct(r.count, r.total)}</div>
                      </td>
                      ${r.actionHtml ? `<td style="width:60px;text-align:right;">${r.actionHtml}</td>` : ""}
                    </tr>`
                    )
                    .join("")}
                </tbody>
              </table></div>`
        }
      </div>
    `;
  };

  container.innerHTML = `
    <div class="status-bar mb-3">
      <div class="row" style="gap:16px;">
        <span class="status-pill">
          <span class="dot ${status.protectionEnabled ? "ok" : "paused"}"></span>
          ${esc(status.protectionEnabled ? t("running") : t("paused"))}
        </span>
        <span class="badge badge-muted">DNS :${status.dnsPort}</span>
        <span class="badge badge-ok">${esc(t("rulesCount"))}: ${fmtNum(status.rulesCount)}</span>
        <span class="badge badge-info">${esc(t("cacheHitRate"))}: ${status.cache.hitRate}%</span>
        ${status.tlsEnabled ? `<span class="badge badge-threat">DoH/DoT${status.doqSupported ? "/DoQ" : ""}</span>` : ""}
      </div>
      <div class="row">
        <label class="switch">
          <input type="checkbox" id="dash-prot-toggle" ${status.protectionEnabled ? "checked" : ""} />
          <span class="small fw-600">${esc(t("toggleProtection"))}</span>
        </label>
        <div class="tabs" role="tablist">
          ${(["24h", "7d", "30d", "all"] as const)
            .map(
              (r) =>
                `<button class="tab-btn ${selectedRange === r ? "active" : ""}" data-range="${r}">${esc(
                  t(r === "24h" ? "range24h" : r === "7d" ? "range7d" : r === "30d" ? "range30d" : "rangeAll")
                )}</button>`
            )
            .join("")}
        </div>
        <button class="btn btn-sm btn-primary" id="dash-connect">${esc(t("connectClients"))}</button>
        <button class="btn btn-sm" id="dash-refresh">${esc(t("refresh"))}</button>
        <button class="btn btn-sm btn-ghost" id="dash-reset">${esc(t("resetStats"))}</button>
      </div>
    </div>

    <div class="grid-4 mb-3">
      <div class="kpi-card">
        <div class="kpi-label"><span>${esc(t("totalQueries"))}</span></div>
        <div class="kpi-value" style="color:#67B279;">${fmtNum(ov.totalRequests)}</div>
        <div class="kpi-sub">${isZh() ? "缓存条目" : "Cache entries"}: ${status.cache.entries} / ${status.cache.size}</div>
        ${renderSparkline(sparkTotal, "#67B279")}
      </div>
      <div class="kpi-card">
        <div class="kpi-label"><span>${esc(t("blockedQueries"))}</span><span class="badge badge-danger">${fmtPct(allBlocked, ov.totalRequests)}</span></div>
        <div class="kpi-value text-danger">${fmtNum(allBlocked)}</div>
        <div class="kpi-sub">${isZh() ? `广告 ${ov.adsBlocked} · 追踪 ${ov.trackersBlocked} · DNS ${ov.dnsBlocked}` : `Ads ${ov.adsBlocked} · Trackers ${ov.trackersBlocked} · DNS ${ov.dnsBlocked}`}</div>
        ${renderSparkline(sparkBlocked, "#E05A47")}
      </div>
      <div class="kpi-card">
        <div class="kpi-label"><span>${esc(t("threatsBlocked"))}</span></div>
        <div class="kpi-value text-threat">${fmtNum(threatsBlocked)}</div>
        <div class="kpi-sub">${isZh() ? "浏览安全 & 家长控制拦截" : "Safe Browsing & Parental"}</div>
        ${renderSparkline(sparkThreats, "#A78BFA")}
      </div>
      <div class="kpi-card">
        <div class="kpi-label"><span>${esc(t("avgTime"))}</span></div>
        <div class="kpi-value">${stats.avgProcessingMs.toFixed(2)} <span style="font-size:14px;font-weight:500;">ms</span></div>
        <div class="kpi-sub">${isZh() ? `乐观命中 ${status.cache.optimisticHits}` : `Optimistic hits: ${status.cache.optimisticHits}`}</div>
        ${renderSparkline(sparkCache, "#E59A38")}
      </div>
    </div>

    <div class="card mb-3">
      <div class="card-header">
        <h3 class="card-title">${isZh() ? "查询与拦截趋势" : "Query & Blocking Timeline"}</h3>
        <div class="chart-legend">
          <span class="legend-item"><span class="legend-swatch" style="background:#67B279;"></span>${isZh() ? "总查询" : "Total"}</span>
          <span class="legend-item"><span class="legend-swatch" style="background:#E05A47;"></span>${isZh() ? "广告/追踪/DNS 拦截" : "Blocked"}</span>
          <span class="legend-item"><span class="legend-swatch" style="background:#A78BFA;"></span>${isZh() ? "威胁与家长" : "Threats"}</span>
        </div>
      </div>
      <div id="dash-chart"></div>
    </div>

    <div class="grid-2 mb-3">
      ${renderBarTable(
        t("topClients"),
        stats.clients.map((c) => ({
          label: c.appName,
          sub: c.appPath && c.appPath !== c.appName ? c.appPath : undefined,
          count: c.totalRequests,
          total: ov.totalRequests,
          color: "#67B279",
        }))
      )}
      ${renderBarTable(
        t("topCompanies"),
        stats.companies.map((c) => ({
          label: c.company,
          sub: c.category,
          count: c.blockedRequests > 0 ? c.blockedRequests : c.totalRequests,
          total: c.blockedRequests > 0 ? allBlocked : ov.totalRequests,
          color: "#E59A38",
        }))
      )}
    </div>

    <div class="grid-2">
      ${renderBarTable(
        t("topQueried"),
        stats.topQueriedDomains.map((d) => ({
          label: d.domain,
          count: d.totalRequests,
          total: ov.totalRequests,
          color: "#67B279",
        }))
      )}
      ${renderBarTable(
        t("topBlocked"),
        stats.topBlockedDomains.map((d) => ({
          label: d.domain,
          count: d.blockedRequests,
          total: allBlocked,
          color: "#E05A47",
          actionHtml: `<button class="btn btn-sm btn-ghost" data-allow-domain="${esc(d.domain)}">${esc(t("unblock"))}</button>`,
        }))
      )}
    </div>
  `;

  const chartHost = container.querySelector("#dash-chart") as HTMLElement;
  mountTimelineChart(chartHost, tl, selectedRange);

  container.querySelector("#dash-prot-toggle")?.addEventListener("change", async (e) => {
    const enabled = (e.target as HTMLInputElement).checked;
    try {
      await apiFetch("/control/protection", { method: "POST", body: JSON.stringify({ enabled }) });
      toast(enabled ? t("running") : t("paused"));
      onStatusChanged();
    } catch (err: any) {
      toast(err.message, true);
    }
  });

  container.querySelectorAll("[data-range]").forEach((btn) => {
    btn.addEventListener("click", () => {
      selectedRange = (btn as HTMLElement).dataset.range as any;
      renderDashboardPage(container, status, onStatusChanged, onOpenImport);
    });
  });

  container.querySelector("#dash-connect")?.addEventListener("click", () => {
    if (onOpenImport) onOpenImport();
  });

  container.querySelector("#dash-refresh")?.addEventListener("click", () => {
    onStatusChanged();
  });

  container.querySelector("#dash-reset")?.addEventListener("click", async () => {
    if (!confirm(isZh() ? "确定清空全部统计数据吗？" : "Reset all statistics?")) return;
    try {
      await apiFetch("/control/stats_reset", { method: "POST" });
      toast(t("cleared"));
      renderDashboardPage(container, status, onStatusChanged, onOpenImport);
    } catch (err: any) {
      toast(err.message, true);
    }
  });

  container.querySelectorAll("[data-allow-domain]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const dom = (btn as HTMLElement).dataset.allowDomain!;
      try {
        await apiFetch("/control/filtering/quick_rule", {
          method: "POST",
          body: JSON.stringify({ rule: `@@||${dom}^` }),
        });
        toast(`${t("unblock")}: ${dom}`);
      } catch (err: any) {
        toast(err.message, true);
      }
    });
  });
}
