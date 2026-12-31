import { apiFetch, esc, fmtTimeShort, openDialog, toast } from "../api";
import { isZh, t } from "../i18n";
import type { QueryLogEntry } from "../types";

let autoTimer: number | null = null;
let lastSearch = "";
let lastStatus = "all";
let lastClient = "";
let lastOffset = 0;
let autoRefresh = false;

export function stopQueryLogPolling(): void {
  if (autoTimer !== null) {
    window.clearInterval(autoTimer);
    autoTimer = null;
  }
}

function statusBadge(status: string): string {
  if (status === "blocked_safebrowsing") return `<span class="badge badge-threat">${isZh() ? "安全拦截" : "SafeBrowsing"}</span>`;
  if (status === "blocked_parental") return `<span class="badge badge-threat">${isZh() ? "家长控制" : "Parental"}</span>`;
  if (status === "blocked_service") return `<span class="badge badge-danger">${isZh() ? "服务禁用" : "Service"}</span>`;
  if (status.startsWith("filtered_") || status.startsWith("blocked_")) return `<span class="badge badge-danger">${isZh() ? "已拦截" : "Blocked"}</span>`;
  if (status.startsWith("rewritten")) return `<span class="badge badge-warning">${isZh() ? "已重写" : "Rewritten"}</span>`;
  if (status === "allowed_whitelist") return `<span class="badge badge-ok">${isZh() ? "白名单" : "Allowlisted"}</span>`;
  if (status === "error") return `<span class="badge badge-danger">SERVFAIL</span>`;
  return `<span class="badge badge-muted">${isZh() ? "放行" : "Allowed"}</span>`;
}

export async function renderQueryLogPage(container: HTMLElement): Promise<void> {
  stopQueryLogPolling();

  const limit = 80;
  const load = async () => {
    const params = new URLSearchParams({
      limit: String(limit),
      offset: String(lastOffset),
      response_status: lastStatus,
    });
    if (lastSearch.trim()) params.set("search", lastSearch.trim());
    if (lastClient.trim()) params.set("client", lastClient.trim());

    let res: { total: number; data: QueryLogEntry[] };
    try {
      res = await apiFetch(`/control/querylog?${params.toString()}`);
    } catch (e: any) {
      toast(e.message, true);
      return;
    }

    const tbody = container.querySelector("#ql-tbody") as HTMLElement | null;
    const summary = container.querySelector("#ql-summary") as HTMLElement | null;
    if (!tbody || !summary) return;

    summary.textContent = isZh()
      ? `共 ${res.total} 条记录（显示 ${res.data.length} 条）`
      : `${res.total} total (showing ${res.data.length})`;

    if (!res.data.length) {
      tbody.innerHTML = `<tr><td colspan="6" class="muted" style="text-align:center;padding:28px;">${esc(t("noData"))}</td></tr>`;
      return;
    }

    tbody.innerHTML = res.data
      .map((row, idx) => {
        const isBlocked = row.status.startsWith("blocked_") || row.status.startsWith("filtered_");
        return `
        <tr>
          <td class="mono muted" style="white-space:nowrap;">${esc(fmtTimeShort(row.time))}</td>
          <td>
            <div class="mono fw-600" style="word-break:break-all;">${esc(row.domain)}</div>
            <div class="small muted">
              ${esc(row.qtype)} · ${esc(row.clientProto)}${row.cached ? " · cached" : ""}${row.rule ? ` · <span class="mono">${esc(row.rule)}</span>` : ""}
            </div>
          </td>
          <td>${statusBadge(row.status)}</td>
          <td>
            <div>${esc(row.clientName || row.client)}</div>
            <div class="small muted mono">${esc(row.client)}</div>
          </td>
          <td class="muted small" style="white-space:nowrap;">${row.elapsedMs.toFixed(2)} ms</td>
          <td style="text-align:right;white-space:nowrap;">
            <button class="btn btn-sm ${isBlocked ? "" : "btn-danger"}" data-qact="${isBlocked ? "allow" : "block"}" data-dom="${esc(row.domain)}">
              ${esc(isBlocked ? t("unblock") : t("block"))}
            </button>
            <button class="btn btn-sm btn-ghost" data-qdetail="${idx}">${esc(t("detail"))}</button>
          </td>
        </tr>`;
      })
      .join("");

    tbody.querySelectorAll("[data-qact]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const act = (btn as HTMLElement).dataset.qact!;
        const dom = (btn as HTMLElement).dataset.dom!;
        const rule = act === "allow" ? `@@||${dom}^` : `||${dom}^`;
        try {
          await apiFetch("/control/filtering/quick_rule", {
            method: "POST",
            body: JSON.stringify({ rule }),
          });
          toast(`${isZh() ? "已添加规则" : "Rule added"}: ${rule}`);
        } catch (err: any) {
          toast(err.message, true);
        }
      });
    });

    tbody.querySelectorAll("[data-qdetail]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const item = res.data[parseInt((btn as HTMLElement).dataset.qdetail!, 10)];
        if (!item) return;
        openDialog(
          item.domain,
          `
          <table style="font-size:12.5px;">
            <tr><th style="width:120px;">Time</th><td class="mono">${esc(item.time)}</td></tr>
            <tr><th>Status</th><td>${statusBadge(item.status)} <span class="muted">${esc(item.reason)}</span></td></tr>
            <tr><th>Protocol</th><td class="mono">${esc(item.clientProto)} / ${esc(item.qtype)}</td></tr>
            <tr><th>Client</th><td class="mono">${esc(item.clientName ? `${item.clientName} (${item.client})` : item.client)}${item.clientId ? ` [id:${esc(item.clientId)}]` : ""}</td></tr>
            <tr><th>Company</th><td>${esc(item.company)} (${esc(item.category)})</td></tr>
            <tr><th>Rule</th><td class="mono">${esc(item.rule || "-")}</td></tr>
            <tr><th>Filter / Source</th><td class="mono">${esc(item.filterId || item.upstream || "-")}</td></tr>
            <tr><th>Latency</th><td class="mono">${item.elapsedMs.toFixed(2)} ms ${item.cached ? "(cached)" : ""}</td></tr>
            <tr><th>Answers</th><td class="mono">${item.answer.length ? item.answer.map(esc).join("<br/>") : "-"}</td></tr>
          </table>
          `
        );
      });
    });
  };

  container.innerHTML = `
    <div class="card">
      <div class="space-between mb-2">
        <div class="row" style="flex:1;min-width:260px;">
          <input class="input" id="ql-search" style="max-width:300px;" placeholder="${esc(t("search"))}" value="${esc(lastSearch)}" />
          <input class="input" id="ql-client" style="max-width:170px;" placeholder="${isZh() ? "筛选客户端..." : "Filter client..."}" value="${esc(lastClient)}" />
          <div class="tabs">
            ${(
              [
                ["all", t("statusAll")],
                ["blocked", t("statusBlocked")],
                ["allowed", t("statusAllowed")],
                ["rewritten", t("statusRewritten")],
                ["cached", t("statusCached")],
              ] as const
            )
              .map(
                ([k, label]) =>
                  `<button class="tab-btn ${lastStatus === k ? "active" : ""}" data-status="${k}">${esc(label)}</button>`
              )
              .join("")}
          </div>
        </div>
        <div class="row">
          <label class="switch small">
            <input type="checkbox" id="ql-auto" ${autoRefresh ? "checked" : ""} />
            <span>${esc(t("autoRefresh"))}</span>
          </label>
          <button class="btn btn-sm" id="ql-refresh">${esc(t("refresh"))}</button>
          <button class="btn btn-sm btn-danger" id="ql-clear">${esc(t("clear"))}</button>
        </div>
      </div>

      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>${isZh() ? "时间" : "Time"}</th>
              <th>${isZh() ? "请求域名 / 类型" : "Domain / Type"}</th>
              <th>${isZh() ? "状态" : "Status"}</th>
              <th>${isZh() ? "客户端" : "Client"}</th>
              <th>${isZh() ? "耗时" : "Time"}</th>
              <th style="text-align:right;">${isZh() ? "操作" : "Action"}</th>
            </tr>
          </thead>
          <tbody id="ql-tbody"></tbody>
        </table>
      </div>

      <div class="space-between mt-2">
        <span class="small muted" id="ql-summary"></span>
        <div class="row">
          <button class="btn btn-sm" id="ql-prev">&laquo; ${isZh() ? "上一页" : "Prev"}</button>
          <button class="btn btn-sm" id="ql-next">${isZh() ? "下一页" : "Next"} &raquo;</button>
        </div>
      </div>
    </div>
  `;

  let debounce: number | null = null;
  container.querySelector("#ql-search")?.addEventListener("input", (e) => {
    lastSearch = (e.target as HTMLInputElement).value;
    lastOffset = 0;
    if (debounce) window.clearTimeout(debounce);
    debounce = window.setTimeout(load, 220);
  });
  container.querySelector("#ql-client")?.addEventListener("input", (e) => {
    lastClient = (e.target as HTMLInputElement).value;
    lastOffset = 0;
    if (debounce) window.clearTimeout(debounce);
    debounce = window.setTimeout(load, 220);
  });
  container.querySelectorAll("[data-status]").forEach((btn) => {
    btn.addEventListener("click", () => {
      container.querySelectorAll("[data-status]").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      lastStatus = (btn as HTMLElement).dataset.status!;
      lastOffset = 0;
      load();
    });
  });
  container.querySelector("#ql-refresh")?.addEventListener("click", load);
  container.querySelector("#ql-prev")?.addEventListener("click", () => {
    lastOffset = Math.max(0, lastOffset - limit);
    load();
  });
  container.querySelector("#ql-next")?.addEventListener("click", () => {
    lastOffset += limit;
    load();
  });
  container.querySelector("#ql-clear")?.addEventListener("click", async () => {
    if (!confirm(isZh() ? "确定清空全部查询日志吗？" : "Clear query log?")) return;
    await apiFetch("/control/querylog_clear", { method: "POST" });
    toast(t("cleared"));
    lastOffset = 0;
    load();
  });
  container.querySelector("#ql-auto")?.addEventListener("change", (e) => {
    autoRefresh = (e.target as HTMLInputElement).checked;
    stopQueryLogPolling();
    if (autoRefresh) {
      autoTimer = window.setInterval(load, 3000);
    }
  });

  if (autoRefresh) {
    autoTimer = window.setInterval(load, 3000);
  }
  await load();
}
