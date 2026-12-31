import { apiFetch, esc, openDialog, toast } from "../api";
import { isZh, t } from "../i18n";
import type { PersistentClient, RuntimeClientInfo } from "../types";

export async function renderClientsPage(
  container: HTMLElement,
  onOpenImport?: () => void
): Promise<void> {
  let data: {
    clients: PersistentClient[];
    runtime: RuntimeClientInfo[];
    allowedClients: string[];
    disallowedClients: string[];
  };
  try {
    data = await apiFetch("/control/clients");
  } catch (e: any) {
    container.innerHTML = `<div class="notice err">${esc(e.message)}</div>`;
    return;
  }

  const openEditor = (existing?: Partial<PersistentClient>) => {
    const c: PersistentClient = {
      name: existing?.name || "",
      ids: existing?.ids || [],
      tags: existing?.tags || [],
      use_global_settings: existing?.use_global_settings ?? true,
      filtering_enabled: existing?.filtering_enabled ?? true,
      safe_browsing_enabled: existing?.safe_browsing_enabled ?? true,
      parental_enabled: existing?.parental_enabled ?? false,
      safe_search: existing?.safe_search || {
        enabled: false, bing: true, duckduckgo: true, ecosia: true, google: true, pixabay: true, yandex: true, youtube: true,
      },
      use_global_blocked_services: existing?.use_global_blocked_services ?? true,
      blocked_services: existing?.blocked_services || [],
      upstreams: existing?.upstreams || [],
      ignore_querylog: existing?.ignore_querylog ?? false,
      ignore_statistics: existing?.ignore_statistics ?? false,
    };

    openDialog(
      existing?.name ? `${t("edit")}: ${existing.name}` : isZh() ? "添加客户端策略" : "Add Client Policy",
      `
      <form id="cli-form">
        <div class="field"><label>${isZh() ? "名称" : "Name"}</label><input class="input" id="cf-name" value="${esc(c.name)}" required /></div>
        <div class="field"><label>${isZh() ? "标识（IP / CIDR / MAC / ClientID，每行一个）" : "Identifiers (IP / CIDR / MAC / ClientID)"}</label><textarea class="textarea" id="cf-ids" style="min-height:74px;" required>${esc(c.ids.join("\n"))}</textarea></div>
        <div class="field"><label><input type="checkbox" id="cf-global" ${c.use_global_settings ? "checked" : ""} /> ${isZh() ? "使用全局过滤设置" : "Use global filtering settings"}</label></div>
        <div class="row mb-2">
          <label class="small"><input type="checkbox" id="cf-flt" ${c.filtering_enabled ? "checked" : ""} /> ${isZh() ? "过滤" : "Filtering"}</label>
          <label class="small"><input type="checkbox" id="cf-sb" ${c.safe_browsing_enabled ? "checked" : ""} /> ${isZh() ? "浏览安全" : "SafeBrowsing"}</label>
          <label class="small"><input type="checkbox" id="cf-par" ${c.parental_enabled ? "checked" : ""} /> ${isZh() ? "家长控制" : "Parental"}</label>
          <label class="small"><input type="checkbox" id="cf-ign-log" ${c.ignore_querylog ? "checked" : ""} /> ${isZh() ? "忽略日志" : "Ignore Log"}</label>
        </div>
        <div class="field"><label>${isZh() ? "禁用服务 ID（逗号分隔，如 tiktok,bilibili）" : "Blocked service IDs (comma-separated)"}</label><input class="input mono" id="cf-svcs" value="${esc(c.blocked_services.join(", "))}" /></div>
        <div class="field"><label>${isZh() ? "独立上游 DNS（留空则用全局）" : "Custom Upstreams (optional)"}</label><textarea class="textarea" id="cf-ups" style="min-height:60px;">${esc(c.upstreams.join("\n"))}</textarea></div>
        <div class="row" style="justify-content:flex-end;">
          <button class="btn btn-primary" type="submit">${esc(t("save"))}</button>
        </div>
      </form>
      `,
      (dlg) => {
        dlg.querySelector("#cli-form")?.addEventListener("submit", async (e) => {
          e.preventDefault();
          const svcs = (dlg.querySelector("#cf-svcs") as HTMLInputElement).value.split(",").map((s) => s.trim()).filter(Boolean);
          const payload: PersistentClient = {
            ...c,
            name: (dlg.querySelector("#cf-name") as HTMLInputElement).value.trim(),
            ids: (dlg.querySelector("#cf-ids") as HTMLTextAreaElement).value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean),
            use_global_settings: (dlg.querySelector("#cf-global") as HTMLInputElement).checked,
            filtering_enabled: (dlg.querySelector("#cf-flt") as HTMLInputElement).checked,
            safe_browsing_enabled: (dlg.querySelector("#cf-sb") as HTMLInputElement).checked,
            parental_enabled: (dlg.querySelector("#cf-par") as HTMLInputElement).checked,
            use_global_blocked_services: svcs.length === 0,
            blocked_services: svcs,
            upstreams: (dlg.querySelector("#cf-ups") as HTMLTextAreaElement).value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean),
            ignore_querylog: (dlg.querySelector("#cf-ign-log") as HTMLInputElement).checked,
          };
          try {
            await apiFetch("/control/clients/add", { method: "POST", body: JSON.stringify(payload) });
            dlg.close();
            toast(t("saved"));
            renderClientsPage(container, onOpenImport);
          } catch (err: any) {
            toast(err.message, true);
          }
        });
      }
    );
  };

  container.innerHTML = `
    <div class="card mb-3">
      <div class="card-header">
        <h3 class="card-title">${isZh() ? "已配置客户端策略" : "Persistent Clients"}</h3>
        <div class="row">
          <button class="btn btn-sm" id="cli-connect">${esc(t("connectClients"))}</button>
          <button class="btn btn-primary btn-sm" id="cli-add">+ ${esc(t("add"))}</button>
        </div>
      </div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>${isZh() ? "名称" : "Name"}</th><th>IDs</th><th>${isZh() ? "策略" : "Policy"}</th><th style="text-align:right;">${isZh() ? "操作" : "Action"}</th></tr></thead>
          <tbody>
            ${
              data.clients.length === 0
                ? `<tr><td colspan="4" class="muted" style="text-align:center;padding:18px;">${esc(t("noData"))}</td></tr>`
                : data.clients
                    .map(
                      (c, i) => `<tr>
                        <td class="fw-600">${esc(c.name)}</td>
                        <td class="mono small">${esc(c.ids.join(", "))}</td>
                        <td class="small">
                          ${c.use_global_settings ? `<span class="badge badge-muted">${isZh() ? "全局" : "Global"}</span>` : `<span class="badge badge-info">${isZh() ? "独立" : "Custom"}</span>`}
                          ${c.parental_enabled && !c.use_global_settings ? `<span class="badge badge-threat">${isZh() ? "家长" : "Parental"}</span>` : ""}
                          ${c.blocked_services.length ? `<span class="badge badge-danger">${c.blocked_services.length} svc</span>` : ""}
                        </td>
                        <td style="text-align:right;">
                          <button class="btn btn-sm" data-edit-cli="${i}">${esc(t("edit"))}</button>
                          <button class="btn btn-sm btn-danger" data-del-cli="${esc(c.name)}">${esc(t("delete"))}</button>
                        </td>
                      </tr>`
                    )
                    .join("")
            }
          </tbody>
        </table>
      </div>
    </div>

    <div class="card mb-3">
      <h3 class="card-title mb-2">${isZh() ? "活跃运行时客户端" : "Active Runtime Clients"}</h3>
      <div class="table-wrap">
        <table>
          <thead><tr><th>${isZh() ? "客户端" : "Client"}</th><th>IP / MAC</th><th>${isZh() ? "来源" : "Source"}</th><th>${isZh() ? "查询 / 拦截" : "Queries / Blocked"}</th><th style="text-align:right;"></th></tr></thead>
          <tbody>
            ${
              data.runtime.length === 0
                ? `<tr><td colspan="5" class="muted" style="text-align:center;padding:18px;">${esc(t("noData"))}</td></tr>`
                : data.runtime
                    .map(
                      (r) => `<tr>
                        <td class="fw-600">${esc(r.name)}</td>
                        <td class="mono small">${esc(r.ip)}${r.mac ? `<div class="muted">${esc(r.mac)}</div>` : ""}</td>
                        <td><span class="badge badge-muted">${esc(r.source)}</span></td>
                        <td class="mono">${r.queries} / <span class="text-danger">${r.blocked}</span></td>
                        <td style="text-align:right;"><button class="btn btn-sm" data-quick-cli="${esc(r.ip)}">${isZh() ? "添加策略" : "Configure"}</button></td>
                      </tr>`
                    )
                    .join("")
            }
          </tbody>
        </table>
      </div>
    </div>

    <div class="card">
      <h3 class="card-title mb-2">${isZh() ? "访问控制列表 (ACL)" : "Access Control Lists"}</h3>
      <div class="grid-2">
        <div class="field">
          <label>${isZh() ? "仅允许的客户端（留空表示全部允许）" : "Allowed Clients (empty = allow all)"}</label>
          <textarea class="textarea" id="acl-allow" style="min-height:80px;">${esc(data.allowedClients.join("\n"))}</textarea>
        </div>
        <div class="field">
          <label>${isZh() ? "拒绝访问的客户端 (IP/CIDR/ClientID)" : "Disallowed Clients"}</label>
          <textarea class="textarea" id="acl-deny" style="min-height:80px;">${esc(data.disallowedClients.join("\n"))}</textarea>
        </div>
      </div>
      <button class="btn btn-primary btn-sm" id="acl-save">${esc(t("save"))}</button>
    </div>
  `;

  container.querySelector("#cli-connect")?.addEventListener("click", () => {
    if (onOpenImport) onOpenImport();
  });
  container.querySelector("#cli-add")?.addEventListener("click", () => openEditor());
  container.querySelectorAll("[data-edit-cli]").forEach((btn) => {
    btn.addEventListener("click", () => openEditor(data.clients[parseInt((btn as HTMLElement).dataset.editCli!, 10)]));
  });
  container.querySelectorAll("[data-del-cli]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await apiFetch("/control/clients/delete", { method: "POST", body: JSON.stringify({ name: (btn as HTMLElement).dataset.delCli }) });
      toast(t("deleted"));
      renderClientsPage(container, onOpenImport);
    });
  });
  container.querySelectorAll("[data-quick-cli]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const ip = (btn as HTMLElement).dataset.quickCli!;
      openEditor({ name: `Device-${ip}`, ids: [ip] });
    });
  });
  container.querySelector("#acl-save")?.addEventListener("click", async () => {
    const allowedClients = (container.querySelector("#acl-allow") as HTMLTextAreaElement).value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
    const disallowedClients = (container.querySelector("#acl-deny") as HTMLTextAreaElement).value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
    await apiFetch("/control/access/set", { method: "POST", body: JSON.stringify({ allowedClients, disallowedClients }) });
    toast(t("saved"));
  });
}
