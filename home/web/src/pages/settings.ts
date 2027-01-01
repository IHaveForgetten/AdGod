import { apiFetch, copyText, esc, openDialog, toast } from "../api";
import { isZh, t } from "../i18n";
import { renderQrSvg } from "../qr";
import type { ServerStatus } from "../types";

interface V1Info {
  name: string;
  version: string;
  initialized: boolean;
  protectionEnabled: boolean;
  dnsAddresses: {
    udp: string;
    tcp: string;
    doh?: string | null;
    dot?: string | null;
    doq?: string | null;
  };
  authRequiredForStats: boolean;
  doqSupported: boolean;
}

interface ClientImportProfileResp {
  ok: boolean;
  deepLink: string;
  profile: Record<string, any>;
  tokenCreated?: { id: string; name: string; prefix: string; readOnly: boolean } | null;
  clientRegistered: boolean;
}

interface WebDavSyncScope {
  subscriptions: boolean;
  userRules: boolean;
  allowlist: boolean;
  dnsFilters: boolean;
  dnsUserRules: boolean;
  dnsUpstreams: boolean;
  stealth: boolean;
}

interface WebDavConfigView {
  enabled: boolean;
  serverUrl: string;
  username: string;
  hasPassword: boolean;
  remoteDir: string;
  allowInsecureTls: boolean;
  hasEncryptionPassword: boolean;
  autoBackupEnabled: boolean;
  autoBackupIntervalHours: number;
  maxRemoteBackups: number;
  lastBackupAt?: string | null;
  lastBackupStatus?: string | null;
  lastBackupError?: string | null;
  syncEnabled: boolean;
  syncIntervalMinutes: number;
  syncDeviceId?: string;
  syncScope: WebDavSyncScope;
  lastSyncAt?: string | null;
  lastSyncStatus?: string | null;
  lastSyncError?: string | null;
  lastSyncRevision: number;
}

interface WebDavSyncResult {
  ok: boolean;
  revision: number;
  encrypted: boolean;
  uploaded: boolean;
  appliedLocal: boolean;
  pulledChanges: number;
  pushedChanges: number;
  tombstonesPruned: number;
  syncedAt: string;
  remoteFileName: string;
  needsPassword: boolean;
  error?: string | null;
}

interface WebDavBackupEntry {
  fileName: string;
  sourceApp: "desktop" | "macos" | "android" | "ios" | "home" | string;
  encrypted: boolean;
  sizeBytes: number;
  lastModified?: string | null;
}

type ImportTarget = "desktop" | "macos" | "android" | "ios";

function formatSourceAppLabel(sourceApp: string): string {
  switch (sourceApp) {
    case "desktop":
      return "Windows";
    case "macos":
      return "macOS";
    case "android":
      return "Android";
    case "ios":
      return "iOS";
    case "home":
      return "Home";
    default:
      return sourceApp;
  }
}

function formatSourceAppBadgeClass(sourceApp: string): string {
  switch (sourceApp) {
    case "home":
    case "desktop":
    case "macos":
    case "android":
    case "ios":
      return `badge-src-${sourceApp}`;
    default:
      return "badge-muted";
  }
}

function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function fmtDateTimeLocal(raw?: string | null): string {
  if (!raw) return "—";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleString();
}

function isLoopbackHost(h: string): boolean {
  const clean = h.trim().replace(/^\[|\]$/g, "").toLowerCase();
  return clean === "127.0.0.1" || clean === "localhost" || clean === "::1" || clean === "0.0.0.0";
}

function isValidClientId(cid: string): boolean {
  if (!cid) return true;
  return cid.length <= 64 && /^[A-Za-z0-9._-]+$/.test(cid);
}

function isValidHost(h: string): boolean {
  const clean = h.trim().replace(/^\[|\]$/g, "");
  if (!clean || clean.length > 253) return false;
  if (/^(javascript|file|data|http|https):/i.test(clean)) return false;
  return !/[\s/?#@\\]/.test(clean);
}

function fmtUrlHost(h: string): string {
  const clean = h.trim();
  return clean.includes(":") && !clean.startsWith("[") ? `[${clean}]` : clean;
}

function buildPreviewEndpoints(host: string, status: ServerStatus, info: V1Info | null) {
  const uh = fmtUrlHost(host);
  const httpPort = status.httpAddress.split(":").pop() || "3000";
  const hasHttps = Boolean(info?.dnsAddresses.doh?.startsWith("https://"));
  const httpsPortMatch = info?.dnsAddresses.doh?.match(/^https:\/\/(?:\[[^\]]+\]|[^:/]+):(\d+)\//);
  const httpsPort = httpsPortMatch ? httpsPortMatch[1] : "443";
  const dotPortMatch = info?.dnsAddresses.dot?.match(/:(\d+)$/);
  const dotPort = dotPortMatch ? dotPortMatch[1] : "853";
  const doqPortMatch = info?.dnsAddresses.doq?.match(/:(\d+)$/);
  const doqPort = doqPortMatch ? doqPortMatch[1] : "853";

  const apiUrl = hasHttps
    ? httpsPort === "443"
      ? `https://${uh}`
      : `https://${uh}:${httpsPort}`
    : httpPort === "80"
    ? `http://${uh}`
    : `http://${uh}:${httpPort}`;

  const doh = info?.dnsAddresses.doh
    ? hasHttps
      ? httpsPort === "443"
        ? `https://${uh}/dns-query`
        : `https://${uh}:${httpsPort}/dns-query`
      : `http://${uh}:${httpPort}/dns-query`
    : null;
  const dot = info?.dnsAddresses.dot ? `tls://${uh}:${dotPort}` : null;
  const doq = info?.dnsAddresses.doq ? `quic://${uh}:${doqPort}` : null;
  const udp = `${uh}:${status.dnsPort}`;

  return { apiUrl, doh, dot, doq, udp };
}

function buildPreviewDeepLink(
  host: string,
  proto: string,
  cid: string,
  insecure: boolean,
  sync: boolean,
  target: ImportTarget,
  status: ServerStatus,
  info: V1Info | null
): string {
  const ep = buildPreviewEndpoints(host, status, info);
  const q = new URLSearchParams();
  q.set("v", "1");
  q.set("host", host);
  q.set("api", ep.apiUrl);
  q.set("proto", proto);
  if (ep.doh) q.set("doh", ep.doh);
  if (ep.dot) q.set("dot", ep.dot);
  if (ep.doq) q.set("doq", ep.doq);
  q.set("udp", ep.udp);
  if (cid) q.set("cid", cid);
  q.set("name", "AdGod Home");
  q.set("insecure", insecure ? "1" : "0");
  q.set("sync", sync ? "1" : "0");
  q.set("target", target);
  return `adgod://home?${q.toString()}`;
}

function isPrivateV4(ip: string): boolean {
  return /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(ip);
}

function pickInitialHost(status: ServerStatus): string {
  if (status.tlsServerName && !isLoopbackHost(status.tlsServerName)) {
    return status.tlsServerName;
  }
  const lanV4 = status.localIps.find((ip) => !ip.includes(":") && isPrivateV4(ip));
  if (lanV4) return lanV4;
  const anyV4 = status.localIps.find((ip) => !ip.includes(":") && !isLoopbackHost(ip));
  if (anyV4) return anyV4;
  if (location.hostname && !isLoopbackHost(location.hostname)) return location.hostname;
  return status.localIps[0] || location.hostname || "127.0.0.1";
}

function downloadJsonFile(data: Record<string, any>, filename: string): void {
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = filename;
  a.click();
  URL.revokeObjectURL(a.href);
}

export async function renderSettingsPage(
  container: HTMLElement,
  status: ServerStatus,
  onPrefChange: (lang: string, theme: string) => void,
  focusImport = false
): Promise<void> {
  const [settings, tokensData, v1Info, webdavInitial] = await Promise.all([
    apiFetch("/control/settings"),
    apiFetch("/control/tokens"),
    apiFetch<V1Info>("/api/v1/info").catch(() => null),
    apiFetch<WebDavConfigView>("/control/webdav/config").catch(() => ({
      enabled: false,
      serverUrl: "",
      username: "",
      hasPassword: false,
      remoteDir: "/AdGod",
      allowInsecureTls: false,
      hasEncryptionPassword: false,
      autoBackupEnabled: false,
      autoBackupIntervalHours: 24,
      maxRemoteBackups: 10,
      lastBackupAt: null,
      lastBackupStatus: null,
      lastBackupError: null,
      syncEnabled: false,
      syncIntervalMinutes: 15,
      syncDeviceId: "",
      syncScope: {
        subscriptions: true,
        userRules: true,
        allowlist: true,
        dnsFilters: true,
        dnsUserRules: true,
        dnsUpstreams: false,
        stealth: true,
      },
      lastSyncAt: null,
      lastSyncStatus: null,
      lastSyncError: null,
      lastSyncRevision: 0,
    })),
  ]);
  let tokens: any[] = tokensData.tokens || [];
  let wdCfg: WebDavConfigView = webdavInitial;
  let wdEntries: WebDavBackupEntry[] = [];
  let wdListError = "";
  let wdListLoaded = false;

  const hostCandidates = Array.from(
    new Set(
      [
        status.tlsServerName || "",
        ...status.localIps.filter((ip) => !ip.includes(":") && isPrivateV4(ip)),
        ...status.localIps.filter((ip) => !ip.includes(":") && !isPrivateV4(ip)),
        ...status.localIps.filter((ip) => ip.includes(":")),
        location.hostname || "",
      ]
        .map((s) => s.trim())
        .filter(Boolean)
    )
  );

  let selectedHost = pickInitialHost(status);
  const availDoh = Boolean(v1Info?.dnsAddresses.doh);
  const availDot = Boolean(v1Info?.dnsAddresses.dot);
  const availDoq = Boolean(v1Info?.dnsAddresses.doq);
  let selectedProto: "doh" | "dot" | "doq" | "udp" = availDoh ? "doh" : availDot ? "dot" : "udp";
  let desktopTarget: "desktop" | "macos" = "desktop";
  let mobileTarget: "android" | "ios" = "android";
  let desktopCid = "desktop-win";
  let androidCid = "android-phone";
  let registerClient = false;
  let includeReadOnlyToken = false;
  let syncConfig = false;
  let allowInsecureTls = Boolean(status.tlsSelfSigned);
  let mintedAndroid: ClientImportProfileResp | null = null;
  let mintedAndroidKey = "";

  const sampleHost = selectedHost;
  const httpPort = status.httpAddress.split(":").pop() || "3000";

  const renderTokensRows = () =>
    tokens.length === 0
      ? `<tr><td colspan="5" class="muted" style="text-align:center;padding:16px;">${esc(t("noData"))}</td></tr>`
      : tokens
          .map(
            (tk) => `<tr>
              <td class="fw-600">${esc(tk.name)}</td>
              <td class="mono">${esc(tk.prefix)}…</td>
              <td><span class="badge ${tk.readOnly ? "badge-info" : "badge-warning"}">${tk.readOnly ? "Read-only" : "Admin"}</span></td>
              <td class="small muted">${esc(tk.createdAt)}</td>
              <td style="text-align:right;"><button class="btn btn-sm btn-danger" data-del-tok="${esc(tk.id)}">${esc(t("delete"))}</button></td>
            </tr>`
          )
          .join("");

  container.innerHTML = `
    <div class="grid-2 mb-3">
      <div class="card">
        <h3 class="card-title mb-2">${isZh() ? "常规设置与跨端 API" : "General & Cross-App API"}</h3>
        <div class="grid-2">
          <div class="field">
            <label>${esc(t("langLabel"))}</label>
            <select class="select" id="st-lang">
              <option value="zh-CN" ${settings.language === "zh-CN" ? "selected" : ""}>简体中文</option>
              <option value="en-US" ${settings.language === "en-US" ? "selected" : ""}>English</option>
            </select>
          </div>
          <div class="field">
            <label>${isZh() ? "外观主题" : "Theme"}</label>
            <select class="select" id="st-theme">
              <option value="system" ${settings.theme === "system" ? "selected" : ""}>${esc(t("themeSystem"))}</option>
              <option value="light" ${settings.theme === "light" ? "selected" : ""}>${esc(t("themeLight"))}</option>
              <option value="dark" ${settings.theme === "dark" ? "selected" : ""}>${esc(t("themeDark"))}</option>
            </select>
          </div>
          <div class="field">
            <label>${isZh() ? "日志保留 (小时)" : "Log Retention (hours)"}</label>
            <input class="input mono" id="st-log-h" type="number" value="${settings.querylogIntervalHours}" />
          </div>
          <div class="field">
            <label>${isZh() ? "统计保留 (天)" : "Stats Retention (days)"}</label>
            <input class="input mono" id="st-stat-d" type="number" value="${settings.statsIntervalDays}" />
          </div>
        </div>
        <div class="row mb-2" style="gap:16px;">
          <label class="switch small"><input type="checkbox" id="st-log-on" ${settings.querylogEnabled ? "checked" : ""} /><span>${isZh() ? "记录查询日志" : "Query Log"}</span></label>
          <label class="switch small"><input type="checkbox" id="st-log-anon" ${settings.querylogAnonymizeIp ? "checked" : ""} /><span>${isZh() ? "匿名化客户端 IP" : "Anonymize IP"}</span></label>
          <label class="switch small"><input type="checkbox" id="st-lan-info" ${settings.lanInfoPublic ? "checked" : ""} /><span>${isZh() ? "局域网免密探测 /api/v1/info" : "Public LAN /api/v1/info"}</span></label>
          <label class="switch small"><input type="checkbox" id="st-lan-stats" ${settings.lanStatsPublic ? "checked" : ""} /><span>${isZh() ? "局域网免密读取 /api/v1/stats" : "Public LAN /api/v1/stats"}</span></label>
        </div>
        <button class="btn btn-primary btn-sm" id="st-save">${esc(t("save"))}</button>
      </div>

      <div class="card">
        <h3 class="card-title mb-2">${isZh() ? "修改管理员密码" : "Change Admin Password"}</h3>
        <div class="field"><label>${isZh() ? "当前密码" : "Current Password"}</label><input class="input" id="pw-old" type="password" /></div>
        <div class="field"><label>${isZh() ? "新密码（至少 6 位）" : "New Password (min 6)"}</label><input class="input" id="pw-new" type="password" /></div>
        <button class="btn btn-sm" id="pw-save">${isZh() ? "更新密码" : "Update Password"}</button>
      </div>
    </div>

    <div class="card mb-3">
      <div class="card-header">
        <h3 class="card-title">API Tokens (${isZh() ? "供 AdGod / AdGod for Android 同步" : "for AdGod Desktop & Android"})</h3>
        <button class="btn btn-primary btn-sm" id="tok-create">+ ${isZh() ? "新建 Token" : "Create Token"}</button>
      </div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>${isZh() ? "名称" : "Name"}</th><th>Prefix</th><th>${isZh() ? "权限" : "Scope"}</th><th>${isZh() ? "创建时间" : "Created"}</th><th style="text-align:right;"></th></tr></thead>
          <tbody id="tok-tbody">${renderTokensRows()}</tbody>
        </table>
      </div>
    </div>

    <div class="card mb-3">
      <h3 class="card-title mb-2">${isZh() ? "配置备份、恢复与跨端 Schema v1 互导" : "Backup, Restore & Cross-App Schema v1"}</h3>
      <div class="row">
        <button class="btn btn-sm" id="bk-export-yaml">${isZh() ? "导出完整 YAML" : "Export YAML"}</button>
        <button class="btn btn-sm" id="bk-export-v1">${isZh() ? "导出 AdGod Schema v1 JSON" : "Export Schema v1 JSON"}</button>
        <button class="btn btn-sm" id="bk-import-v1">${isZh() ? "导入 Schema v1 JSON" : "Import Schema v1 JSON"}</button>
        <button class="btn btn-sm" id="bk-import-yaml">${isZh() ? "恢复 YAML 备份" : "Restore YAML"}</button>
      </div>
    </div>

    <div class="card mb-3" id="webdav-backup-card">
      <div class="card-header">
        <div>
          <h3 class="card-title">${esc(t("wdTitle"))}</h3>
          <div class="muted small mt-1">${esc(t("wdSubtitle"))}</div>
        </div>
        <span class="badge ${wdCfg.enabled ? "badge-ok" : "badge-muted"}" id="wd-enabled-badge">${wdCfg.enabled ? (isZh() ? "已启用" : "Enabled") : (isZh() ? "未启用" : "Disabled")}</span>
      </div>

      <div class="webdav-status-bar mb-2" id="wd-status-bar"></div>

      <div class="grid-2">
        <div class="field">
          <label for="wd-server-url">${esc(t("wdServerUrl"))}</label>
          <input class="input mono" id="wd-server-url" type="url" autocomplete="off" value="${esc(wdCfg.serverUrl)}" placeholder="https://dav.jianguoyun.com/dav" />
        </div>
        <div class="field">
          <label for="wd-remote-dir">${esc(t("wdRemoteDir"))}</label>
          <input class="input mono" id="wd-remote-dir" type="text" autocomplete="off" value="${esc(wdCfg.remoteDir || "/AdGod")}" placeholder="/AdGod" />
        </div>
        <div class="field">
          <label for="wd-username">${esc(t("wdUsername"))}</label>
          <input class="input" id="wd-username" type="text" autocomplete="off" value="${esc(wdCfg.username)}" />
        </div>
        <div class="field">
          <div class="webdav-secret-row">
            <label for="wd-password">${esc(t("wdPassword"))}</label>
            <label class="webdav-check-inline" id="wd-clear-pw-wrap" style="display:${wdCfg.hasPassword ? "inline-flex" : "none"};">
              <input type="checkbox" id="wd-clear-pw" />
              <span>${esc(t("wdPasswordClear"))}</span>
            </label>
          </div>
          <input class="input" id="wd-password" type="password" autocomplete="new-password" placeholder="${esc(wdCfg.hasPassword ? t("wdPasswordSaved") : "")}" />
        </div>
        <div class="field">
          <div class="webdav-secret-row">
            <label for="wd-enc-password">${esc(t("wdEncPassword"))}</label>
            <label class="webdav-check-inline" id="wd-clear-enc-wrap" style="display:${wdCfg.hasEncryptionPassword ? "inline-flex" : "none"};">
              <input type="checkbox" id="wd-clear-enc" />
              <span>${esc(t("wdEncPasswordClear"))}</span>
            </label>
          </div>
          <input class="input" id="wd-enc-password" type="password" autocomplete="new-password" placeholder="${esc(wdCfg.hasEncryptionPassword ? t("wdEncPasswordSaved") : "")}" />
          <div class="small muted">${esc(t("wdEncPasswordHint"))}</div>
        </div>
        <div class="grid-2" style="gap:10px;">
          <div class="field">
            <label for="wd-interval-h">${esc(t("wdIntervalHours"))}</label>
            <input class="input mono" id="wd-interval-h" type="number" min="1" max="8760" value="${wdCfg.autoBackupIntervalHours || 24}" />
          </div>
          <div class="field">
            <label for="wd-max-backups">${esc(t("wdMaxBackups"))}</label>
            <input class="input mono" id="wd-max-backups" type="number" min="0" max="100" value="${wdCfg.maxRemoteBackups ?? 10}" />
          </div>
        </div>
      </div>

      <div class="small muted mb-2">${esc(t("wdMaxBackupsHint"))}</div>

      <div class="row mb-2" style="gap:18px;">
        <label class="switch small"><input type="checkbox" id="wd-enabled" ${wdCfg.enabled ? "checked" : ""} /><span>${esc(t("wdEnabled"))}</span></label>
        <label class="switch small"><input type="checkbox" id="wd-insecure-tls" ${wdCfg.allowInsecureTls ? "checked" : ""} /><span>${esc(t("wdAllowInsecureTls"))}</span></label>
        <label class="switch small"><input type="checkbox" id="wd-auto-enabled" ${wdCfg.autoBackupEnabled ? "checked" : ""} /><span>${esc(t("wdAutoBackup"))}</span></label>
      </div>

      <div class="row mb-2">
        <button type="button" class="btn btn-primary btn-sm" id="wd-save">${esc(t("wdSave"))}</button>
        <button type="button" class="btn btn-sm" id="wd-test">${esc(t("wdTest"))}</button>
        <button type="button" class="btn btn-sm" id="wd-backup-now">${esc(t("wdBackupNow"))}</button>
        <button type="button" class="btn btn-sm" id="wd-refresh-list">${esc(t("wdRefreshList"))}</button>
      </div>
      <div class="small muted mb-2">${esc(t("wdSaveFirstHint"))}</div>
      <div id="wd-feedback" class="notice mb-2" style="display:none;"></div>

      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>${esc(t("wdColFile"))}</th>
              <th>${esc(t("wdColSource"))}</th>
              <th>${esc(t("wdColEnc"))}</th>
              <th>${esc(t("wdColSize"))}</th>
              <th>${esc(t("wdColTime"))}</th>
              <th style="text-align:right;">${esc(t("wdColActions"))}</th>
            </tr>
          </thead>
          <tbody id="wd-tbody"></tbody>
        </table>
      </div>

      <div class="webdav-sync-section" id="webdav-sync-section">
        <div class="card-header" style="margin-bottom:10px;">
          <div>
            <h4 class="card-title">${esc(t("wdSyncTitle"))}</h4>
            <div class="muted small mt-1">${esc(t("wdSyncSubtitle"))}</div>
          </div>
          <span class="badge ${wdCfg.syncEnabled ? "badge-ok" : "badge-muted"}" id="wd-sync-badge">${esc(wdCfg.syncEnabled ? t("wdSyncAutoBadge") : t("wdSyncManualBadge"))}</span>
        </div>

        <div class="webdav-status-bar mb-2" id="wd-sync-status-bar"></div>

        <div class="grid-2 mb-2" style="align-items:center;">
          <label class="switch small"><input type="checkbox" id="wd-sync-enabled" ${wdCfg.syncEnabled ? "checked" : ""} /><span>${esc(t("wdSyncEnabled"))}</span></label>
          <div class="field" style="margin-bottom:0;">
            <label for="wd-sync-interval">${esc(t("wdSyncInterval"))}</label>
            <input class="input mono" id="wd-sync-interval" type="number" min="5" max="1440" value="${wdCfg.syncIntervalMinutes || 15}" />
          </div>
        </div>

        <div class="small fw-600 secondary mb-1">${esc(t("wdSyncScopeTitle"))}</div>
        <div class="webdav-scope-grid mb-2">
          <label class="webdav-scope-item"><input type="checkbox" id="wd-scope-dns-filters" ${wdCfg.syncScope?.dnsFilters !== false ? "checked" : ""} /><span>${esc(t("wdSyncScopeDnsFilters"))}</span></label>
          <label class="webdav-scope-item"><input type="checkbox" id="wd-scope-dns-rules" ${wdCfg.syncScope?.dnsUserRules !== false ? "checked" : ""} /><span>${esc(t("wdSyncScopeDnsRules"))}</span></label>
          <label class="webdav-scope-item"><input type="checkbox" id="wd-scope-allowlist" ${wdCfg.syncScope?.allowlist !== false ? "checked" : ""} /><span>${esc(t("wdSyncScopeAllowlist"))}</span></label>
          <label class="webdav-scope-item"><input type="checkbox" id="wd-scope-dns-upstreams" ${wdCfg.syncScope?.dnsUpstreams ? "checked" : ""} /><span>${esc(t("wdSyncScopeDnsUpstreams"))}</span></label>
        </div>

        <div class="notice small muted mb-2">${esc(t("wdSyncPassthroughNote"))}</div>

        <div class="row mb-1">
          <button type="button" class="btn btn-primary btn-sm" id="wd-sync-now">${esc(t("wdSyncNow"))}</button>
          <button type="button" class="btn btn-sm" id="wd-sync-reset">${esc(t("wdSyncReset"))}</button>
        </div>
        <div class="small muted mb-2">${esc(t("wdSyncSaveHint"))}</div>
        <div id="wd-sync-feedback" class="notice" style="display:none;"></div>
      </div>
    </div>

    <div class="card mb-3" id="one-click-import">
      <div class="card-header">
        <div>
          <h3 class="card-title">${esc(t("importTitle"))}</h3>
          <div class="muted small mt-1">${esc(t("importSubtitle"))}</div>
        </div>
        <span class="badge badge-ok">adgod://home · v1</span>
      </div>

      <div class="import-controls mb-3">
        <div class="grid-4">
          <div class="field" style="margin-bottom:6px;">
            <label>${esc(t("importHostPreset"))}</label>
            <select class="select mono" id="imp-host-sel">
              ${hostCandidates
                .map((h) => `<option value="${esc(h)}" ${h === selectedHost ? "selected" : ""}>${esc(h)}</option>`)
                .join("")}
            </select>
          </div>
          <div class="field" style="margin-bottom:6px;">
            <label>${esc(t("importHost"))}</label>
            <input class="input mono" id="imp-host" value="${esc(selectedHost)}" placeholder="192.168.1.7" />
          </div>
          <div class="field" style="margin-bottom:6px;">
            <label>${esc(t("importProtocol"))}</label>
            <select class="select" id="imp-proto">
              <option value="doh" ${selectedProto === "doh" ? "selected" : ""} ${availDoh ? "" : "disabled"}>DoH ${availDoh ? "" : `(${esc(t("importProtoUnavailable"))})`}</option>
              <option value="dot" ${selectedProto === "dot" ? "selected" : ""} ${availDot ? "" : "disabled"}>DoT ${availDot ? "" : `(${esc(t("importProtoUnavailable"))})`}</option>
              <option value="doq" ${selectedProto === "doq" ? "selected" : ""} ${availDoq ? "" : "disabled"}>DoQ ${availDoq ? "" : `(${esc(t("importProtoUnavailable"))})`}</option>
              <option value="udp" ${selectedProto === "udp" ? "selected" : ""}>UDP (:${status.dnsPort})</option>
            </select>
          </div>
          <div class="field" style="margin-bottom:6px;">
            <label>${isZh() ? "说明" : "Note"}</label>
            <div class="small muted">${esc(t("importProtoHint"))}</div>
          </div>
        </div>
        <div class="grid-2 mt-1">
          <div class="field" style="margin-bottom:6px;">
            <label>${esc(t("importClientIdDesktop"))}</label>
            <input class="input mono" id="imp-cid-desktop" value="${esc(desktopCid)}" maxlength="64" />
          </div>
          <div class="field" style="margin-bottom:6px;">
            <label>${esc(t("importClientIdAndroid"))}</label>
            <input class="input mono" id="imp-cid-android" value="${esc(androidCid)}" maxlength="64" />
          </div>
        </div>
        <div class="small muted mb-2">${esc(t("importClientIdHint"))}</div>
        <div class="row" style="gap:18px;">
          <label class="switch small"><input type="checkbox" id="imp-reg" /><span>${esc(t("importRegisterClient"))}</span></label>
          <label class="switch small"><input type="checkbox" id="imp-token" /><span>${esc(t("importIncludeToken"))}</span></label>
          <label class="switch small"><input type="checkbox" id="imp-sync" /><span>${esc(t("importSyncConfig"))}</span></label>
          <label class="switch small"><input type="checkbox" id="imp-insecure" ${allowInsecureTls ? "checked" : ""} /><span>${esc(t("importInsecureTls"))}</span></label>
        </div>
        <div id="imp-token-warn" class="notice warn mt-2" style="display:none;">${esc(t("importTokenWarn"))}</div>
        <div id="imp-err" class="notice err mt-2" style="display:none;"></div>
      </div>

      <div class="grid-2">
        <div class="import-target-card">
          <div class="space-between">
            <h4>${esc(t("importDesktopTitle"))}</h4>
            <div class="row" style="gap:6px;">
              <select class="select" id="imp-desktop-target" style="width:auto;padding:3px 8px;font-size:12px;">
                <option value="desktop" selected>Windows</option>
                <option value="macos">macOS</option>
              </select>
              <span class="badge badge-info" id="imp-desktop-proto-badge">DoH / DoT / UDP</span>
            </div>
          </div>
          <pre class="code-box" id="imp-desktop-preview"></pre>
          <div class="import-actions">
            <button class="btn btn-primary" id="imp-desktop-open">${esc(t("importDesktopBtn"))}</button>
            <button class="btn" id="imp-desktop-copy">${esc(t("importCopyLink"))}</button>
            <button class="btn" id="imp-desktop-dl">${esc(t("importDownloadJson"))}</button>
          </div>
        </div>

        <div class="import-target-card">
          <div class="space-between">
            <h4>${esc(t("importAndroidTitle"))}</h4>
            <div class="row" style="gap:6px;">
              <select class="select" id="imp-mobile-target" style="width:auto;padding:3px 8px;font-size:12px;">
                <option value="android" selected>Android</option>
                <option value="ios">iOS</option>
              </select>
              <span class="badge badge-ok" id="imp-android-proto-badge">DoH / DoT / DoQ / UDP</span>
            </div>
          </div>
          <div id="imp-android-loopback-warn" class="notice warn" style="display:none;">${esc(t("importHostLoopbackWarn"))}</div>
          <div class="qr-box">
            <div id="imp-qr-host"></div>
            <div style="flex:1;min-width:160px;">
              <div class="small secondary" id="imp-qr-caption">${esc(t("importQrHint"))}</div>
              <div id="imp-minted-badge" class="mt-2" style="display:none;"></div>
              <pre class="code-box mt-2" id="imp-android-preview" style="max-height:92px;"></pre>
            </div>
          </div>
          <div class="import-actions">
            <button class="btn btn-primary" id="imp-android-open">${esc(t("importAndroidBtn"))}</button>
            <button class="btn" id="imp-android-copy">${esc(t("importCopyLink"))}</button>
            <button class="btn" id="imp-android-dl">${esc(t("importDownloadJson"))}</button>
          </div>
        </div>
      </div>
    </div>

    <div class="card">
      <h3 class="card-title mb-2">${isZh() ? "OpenWrt / 路由器命令行指引" : "OpenWrt / Router CLI Guide"}</h3>
      <div class="grid-2">
        <div>
          <div class="space-between mb-1"><b class="small">AdGod Home API (${isZh() ? "只读参考" : "reference"})</b><button class="btn btn-sm btn-ghost" data-copy="http://${esc(sampleHost)}:${esc(httpPort)}/api/v1/info">${isZh() ? "复制" : "Copy"}</button></div>
          <pre class="code-box">DNS UDP/TCP: ${esc(sampleHost)}:${status.dnsPort}
Info API   : http://${esc(sampleHost)}:${esc(httpPort)}/api/v1/info
Stats API  : http://${esc(sampleHost)}:${esc(httpPort)}/api/v1/stats?range=24h</pre>
        </div>
        <div>
          <div class="space-between mb-1"><b class="small">OpenWrt dnsmasq (5353 ${isZh() ? "串联防冲突" : "chain"})</b><button class="btn btn-sm btn-ghost" data-copy="/usr/share/adgod-home/setup-dnsmasq.sh --mode chain --port 5353">${isZh() ? "复制" : "Copy"}</button></div>
          <pre class="code-box"># OpenWrt 与 PassWall / OpenClash 共存推荐
sh setup-dnsmasq.sh --mode chain --port 5353
# 恢复默认 dnsmasq
sh setup-dnsmasq.sh --mode restore</pre>
        </div>
      </div>
    </div>
  `;

  const bindTokenDeleteButtons = () => {
    container.querySelectorAll("[data-del-tok]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const id = (btn as HTMLElement).dataset.delTok!;
        await apiFetch(`/control/tokens/${encodeURIComponent(id)}`, { method: "DELETE" });
        toast(t("deleted"));
        tokens = tokens.filter((tk) => tk.id !== id);
        const tb = container.querySelector("#tok-tbody");
        if (tb) {
          tb.innerHTML = renderTokensRows();
          bindTokenDeleteButtons();
        }
      });
    });
  };
  bindTokenDeleteButtons();

  const refreshTokensTable = async () => {
    try {
      const td = await apiFetch("/control/tokens");
      tokens = td.tokens || [];
      const tb = container.querySelector("#tok-tbody");
      if (tb) {
        tb.innerHTML = renderTokensRows();
        bindTokenDeleteButtons();
      }
    } catch {
      // ignore
    }
  };

  // ── One-Click Import State & Rendering ────────────────────────────────────
  const hostSel = container.querySelector("#imp-host-sel") as HTMLSelectElement;
  const hostInp = container.querySelector("#imp-host") as HTMLInputElement;
  const protoSel = container.querySelector("#imp-proto") as HTMLSelectElement;
  const dCidInp = container.querySelector("#imp-cid-desktop") as HTMLInputElement;
  const aCidInp = container.querySelector("#imp-cid-android") as HTMLInputElement;
  const regCb = container.querySelector("#imp-reg") as HTMLInputElement;
  const tokCb = container.querySelector("#imp-token") as HTMLInputElement;
  const syncCb = container.querySelector("#imp-sync") as HTMLInputElement;
  const insecCb = container.querySelector("#imp-insecure") as HTMLInputElement;
  const errBox = container.querySelector("#imp-err") as HTMLElement;
  const tokWarn = container.querySelector("#imp-token-warn") as HTMLElement;
  const loopWarn = container.querySelector("#imp-android-loopback-warn") as HTMLElement;
  const qrHost = container.querySelector("#imp-qr-host") as HTMLElement;
  const mintedBadge = container.querySelector("#imp-minted-badge") as HTMLElement;
  const dPrev = container.querySelector("#imp-desktop-preview") as HTMLElement;
  const aPrev = container.querySelector("#imp-android-preview") as HTMLElement;
  const dProtoBadge = container.querySelector("#imp-desktop-proto-badge") as HTMLElement;
  const aProtoBadge = container.querySelector("#imp-android-proto-badge") as HTMLElement;
  const dTargetSel = container.querySelector("#imp-desktop-target") as HTMLSelectElement;
  const mTargetSel = container.querySelector("#imp-mobile-target") as HTMLSelectElement;

  const currentKey = () =>
    JSON.stringify([selectedHost, selectedProto, mobileTarget, androidCid, registerClient, includeReadOnlyToken, syncConfig, allowInsecureTls]);

  const readControls = () => {
    selectedHost = hostInp.value.trim();
    selectedProto = (protoSel.value as any) || "udp";
    desktopTarget = dTargetSel.value === "macos" ? "macos" : "desktop";
    mobileTarget = mTargetSel.value === "ios" ? "ios" : "android";
    desktopCid = dCidInp.value.trim();
    androidCid = aCidInp.value.trim();
    registerClient = regCb.checked;
    includeReadOnlyToken = tokCb.checked;
    syncConfig = syncCb.checked;
    allowInsecureTls = insecCb.checked;
  };

  const renderImportPreview = () => {
    readControls();
    tokWarn.style.display = includeReadOnlyToken ? "block" : "none";
    loopWarn.style.display = isLoopbackHost(selectedHost) ? "block" : "none";

    const errMsg = !isValidHost(selectedHost)
      ? t("importInvalidHost")
      : !isValidClientId(desktopCid) || !isValidClientId(androidCid)
      ? t("importInvalidCid")
      : "";
    if (errMsg) {
      errBox.textContent = errMsg;
      errBox.style.display = "block";
      qrHost.innerHTML = `<div class="qr-placeholder">${esc(errMsg)}</div>`;
      return;
    }
    errBox.style.display = "none";

    const ep = buildPreviewEndpoints(selectedHost, status, v1Info);
    const deskProtoNote =
      selectedProto === "doq"
        ? isZh()
          ? "DoQ -> 自动回退 DoH/DoT/UDP"
          : "DoQ -> fallback DoH/DoT/UDP"
        : selectedProto.toUpperCase();
    dProtoBadge.textContent = deskProtoNote;

    const mobProtoNote =
      mobileTarget === "ios" && selectedProto === "doq"
        ? isZh()
          ? "DoQ -> 自动回退 DoH/DoT/UDP"
          : "DoQ -> fallback DoH/DoT/UDP"
        : mobileTarget === "ios"
        ? "DoH / DoT / UDP"
        : "DoH / DoT / DoQ / UDP";
    aProtoBadge.textContent = mobProtoNote;

    dPrev.textContent =
      `Target: ${desktopTarget === "macos" ? "macOS" : "Windows"} | API: ${ep.apiUrl}\n` +
      `DNS: ${selectedProto === "doh" ? ep.doh || ep.udp : selectedProto === "dot" ? ep.dot || ep.udp : selectedProto === "doq" ? ep.doq || ep.doh || ep.udp : "udp://" + ep.udp}\n` +
      `ClientID: ${desktopCid || "(none)"}`;

    aPrev.textContent =
      `Target: ${mobileTarget === "ios" ? "iOS" : "Android"} | API: ${ep.apiUrl}\n` +
      `Proto: ${selectedProto.toUpperCase()} | ClientID: ${androidCid || "(none)"}`;

    const key = currentKey();
    if (includeReadOnlyToken) {
      if (mintedAndroid && mintedAndroidKey === key) {
        try {
          qrHost.innerHTML = `<div class="qr-svg-wrap">${renderQrSvg(mintedAndroid.deepLink, { ecc: "M" })}</div>`;
        } catch {
          qrHost.innerHTML = `<div class="qr-svg-wrap">${renderQrSvg(mintedAndroid.deepLink, { ecc: "L" })}</div>`;
        }
        mintedBadge.style.display = "block";
        mintedBadge.innerHTML = mintedAndroid.tokenCreated
          ? `<span class="badge badge-warning">${esc(t("importTokenMinted"))}: ${esc(mintedAndroid.tokenCreated.prefix)}… (Read-only)</span>`
          : "";
      } else {
        mintedBadge.style.display = "none";
        qrHost.innerHTML = `<div class="qr-placeholder"><div>${esc(t("importQrNeedClick"))}</div><button type="button" class="btn btn-primary btn-sm" id="imp-gen-qr">${esc(t("importGenTokenQr"))}</button></div>`;
        qrHost.querySelector("#imp-gen-qr")?.addEventListener("click", async () => {
          const res = await requestProfile(mobileTarget);
          if (res) {
            mintedAndroid = res;
            mintedAndroidKey = currentKey();
            renderImportPreview();
          }
        });
      }
    } else {
      mintedBadge.style.display = "none";
      const link = buildPreviewDeepLink(
        selectedHost,
        selectedProto,
        androidCid,
        allowInsecureTls,
        syncConfig,
        mobileTarget,
        status,
        v1Info
      );
      try {
        qrHost.innerHTML = `<div class="qr-svg-wrap">${renderQrSvg(link, { ecc: "M" })}</div>`;
      } catch (e: any) {
        qrHost.innerHTML = `<div class="qr-placeholder">${esc(e.message)}</div>`;
      }
    }
  };

  const requestProfile = async (target: ImportTarget): Promise<ClientImportProfileResp | null> => {
    readControls();
    const isMobile = target === "android" || target === "ios";
    const cid = isMobile ? androidCid : desktopCid;
    if (!isValidHost(selectedHost)) {
      toast(t("importInvalidHost"), true);
      return null;
    }
    if (!isValidClientId(cid)) {
      toast(t("importInvalidCid"), true);
      return null;
    }
    if (registerClient && !cid) {
      toast(isZh() ? "登记客户端策略时 ClientID 不能为空" : "ClientID is required to register client", true);
      return null;
    }

    // Reuse already-minted mobile profile when settings unchanged so we don't issue duplicate tokens
    if (isMobile && includeReadOnlyToken && mintedAndroid && mintedAndroidKey === currentKey()) {
      return mintedAndroid;
    }

    try {
      const res = await apiFetch<ClientImportProfileResp>("/control/client-import-profile", {
        method: "POST",
        body: JSON.stringify({
          target,
          host: selectedHost,
          preferredProtocol: selectedProto,
          clientId: cid || undefined,
          registerClient,
          includeReadOnlyToken,
          allowInsecureTls,
          syncConfig,
        }),
      });
      if (isMobile && includeReadOnlyToken) {
        mintedAndroid = res;
        mintedAndroidKey = currentKey();
        renderImportPreview();
      }
      if (res.tokenCreated) {
        toast(`${t("importTokenMinted")}: ${res.tokenCreated.prefix}…`);
        await refreshTokensTable();
      }
      if (res.clientRegistered) {
        toast(`${t("importClientRegistered")}: ${cid}`);
      }
      return res;
    } catch (e: any) {
      toast(e.message, true);
      return null;
    }
  };

  dTargetSel.addEventListener("change", () => {
    const next = dTargetSel.value === "macos" ? "macos" : "desktop";
    if (next === "macos" && dCidInp.value.trim() === "desktop-win") {
      dCidInp.value = "macos-mac";
    } else if (next === "desktop" && dCidInp.value.trim() === "macos-mac") {
      dCidInp.value = "desktop-win";
    }
    renderImportPreview();
  });
  mTargetSel.addEventListener("change", () => {
    const next = mTargetSel.value === "ios" ? "ios" : "android";
    if (next === "ios" && aCidInp.value.trim() === "android-phone") {
      aCidInp.value = "ios-iphone";
    } else if (next === "android" && aCidInp.value.trim() === "ios-iphone") {
      aCidInp.value = "android-phone";
    }
    renderImportPreview();
  });
  hostSel.addEventListener("change", () => {
    hostInp.value = hostSel.value;
    renderImportPreview();
  });
  [hostInp, dCidInp, aCidInp].forEach((el) => el.addEventListener("input", renderImportPreview));
  [protoSel, regCb, tokCb, syncCb, insecCb].forEach((el) => el.addEventListener("change", renderImportPreview));

  container.querySelector("#imp-desktop-open")?.addEventListener("click", async () => {
    const res = await requestProfile(desktopTarget);
    if (res) window.location.href = res.deepLink;
  });
  container.querySelector("#imp-desktop-copy")?.addEventListener("click", async () => {
    const res = await requestProfile(desktopTarget);
    if (res) await copyText(res.deepLink, t("copied"));
  });
  container.querySelector("#imp-desktop-dl")?.addEventListener("click", async () => {
    const res = await requestProfile(desktopTarget);
    if (res) downloadJsonFile(res.profile, `adgod-home-${desktopTarget}.adgod-home.json`);
  });

  container.querySelector("#imp-android-open")?.addEventListener("click", async () => {
    const res = await requestProfile(mobileTarget);
    if (res) window.location.href = res.deepLink;
  });
  container.querySelector("#imp-android-copy")?.addEventListener("click", async () => {
    const res = await requestProfile(mobileTarget);
    if (res) await copyText(res.deepLink, t("copied"));
  });
  container.querySelector("#imp-android-dl")?.addEventListener("click", async () => {
    const res = await requestProfile(mobileTarget);
    if (res) downloadJsonFile(res.profile, `adgod-home-${mobileTarget}.adgod-home.json`);
  });

  renderImportPreview();
  if (focusImport) {
    setTimeout(() => {
      container.querySelector("#one-click-import")?.scrollIntoView({ behavior: "smooth", block: "start" });
    }, 60);
  }

  // ── Existing Settings Handlers ────────────────────────────────────────────
  container.querySelector("#st-save")?.addEventListener("click", async () => {
    const language = (container.querySelector("#st-lang") as HTMLSelectElement).value;
    const theme = (container.querySelector("#st-theme") as HTMLSelectElement).value;
    await apiFetch("/control/settings", {
      method: "POST",
      body: JSON.stringify({
        language,
        theme,
        querylogEnabled: (container.querySelector("#st-log-on") as HTMLInputElement).checked,
        querylogIntervalHours: parseInt((container.querySelector("#st-log-h") as HTMLInputElement).value, 10) || 168,
        querylogAnonymizeIp: (container.querySelector("#st-log-anon") as HTMLInputElement).checked,
        statsIntervalDays: parseInt((container.querySelector("#st-stat-d") as HTMLInputElement).value, 10) || 30,
        lanInfoPublic: (container.querySelector("#st-lan-info") as HTMLInputElement).checked,
        lanStatsPublic: (container.querySelector("#st-lan-stats") as HTMLInputElement).checked,
      }),
    });
    onPrefChange(language, theme);
    toast(t("saved"));
  });

  container.querySelector("#pw-save")?.addEventListener("click", async () => {
    const old_password = (container.querySelector("#pw-old") as HTMLInputElement).value;
    const new_password = (container.querySelector("#pw-new") as HTMLInputElement).value;
    try {
      await apiFetch("/control/password", { method: "POST", body: JSON.stringify({ old_password, new_password }) });
      toast(t("saved"));
      (container.querySelector("#pw-old") as HTMLInputElement).value = "";
      (container.querySelector("#pw-new") as HTMLInputElement).value = "";
    } catch (e: any) {
      toast(e.message, true);
    }
  });

  container.querySelector("#tok-create")?.addEventListener("click", () => {
    openDialog(
      isZh() ? "创建 API Token" : "Create API Token",
      `
      <div class="field"><label>${isZh() ? "名称" : "Name"}</label><input class="input" id="nt-name" placeholder="Desktop / Android" /></div>
      <div class="field"><label><input type="checkbox" id="nt-ro" checked /> ${isZh() ? "仅只读（仅读取统计与配置）" : "Read-only scope"} </label></div>
      <div class="row" style="justify-content:flex-end;"><button class="btn btn-primary" id="nt-go">${isZh() ? "生成" : "Generate"}</button></div>
      `,
      (dlg) => {
        dlg.querySelector("#nt-go")?.addEventListener("click", async () => {
          const name = (dlg.querySelector("#nt-name") as HTMLInputElement).value.trim();
          const readOnly = (dlg.querySelector("#nt-ro") as HTMLInputElement).checked;
          try {
            const res = await apiFetch("/control/tokens", { method: "POST", body: JSON.stringify({ name, readOnly }) });
            dlg.close();
            openDialog(
              isZh() ? "请立即保存此 Token" : "Save Your Token Now",
              `<p class="small muted">${isZh() ? "Token 仅显示一次，之后无法再次查看。" : "This token will only be shown once."}</p>
               <pre class="code-box">${esc(res.token)}</pre>
               <div class="row mt-2" style="justify-content:flex-end;"><button class="btn btn-primary" id="tk-cp">${isZh() ? "复制" : "Copy"}</button></div>`,
              (d2) => {
                d2.querySelector("#tk-cp")?.addEventListener("click", () => copyText(res.token, t("copied")));
              }
            );
            await refreshTokensTable();
          } catch (e: any) {
            toast(e.message, true);
          }
        });
      }
    );
  });

  container.querySelector("#bk-export-yaml")?.addEventListener("click", () => {
    window.open("/control/backup/export", "_blank");
  });

  container.querySelector("#bk-export-v1")?.addEventListener("click", async () => {
    const data = await apiFetch("/api/v1/config/export");
    downloadJsonFile(data, "adgod-home-schema-v1.json");
  });

  container.querySelector("#bk-import-v1")?.addEventListener("click", () => {
    openDialog(
      isZh() ? "导入 AdGod Schema v1 JSON" : "Import Schema v1 JSON",
      `<textarea class="textarea" id="imp-json" style="min-height:180px;"></textarea>
       <div class="row mt-2" style="justify-content:flex-end;"><button class="btn btn-primary" id="imp-go">${isZh() ? "导入" : "Import"}</button></div>`,
      (dlg) => {
        dlg.querySelector("#imp-go")?.addEventListener("click", async () => {
          try {
            const parsed = JSON.parse((dlg.querySelector("#imp-json") as HTMLTextAreaElement).value);
            await apiFetch("/api/v1/config/import", { method: "POST", body: JSON.stringify(parsed) });
            dlg.close();
            toast(t("saved"));
          } catch (e: any) {
            toast(e.message, true);
          }
        });
      }
    );
  });

  container.querySelector("#bk-import-yaml")?.addEventListener("click", () => {
    openDialog(
      isZh() ? "恢复 YAML 备份" : "Restore YAML Backup",
      `<textarea class="textarea" id="imp-yaml" style="min-height:180px;"></textarea>
       <div class="row mt-2" style="justify-content:flex-end;"><button class="btn btn-primary" id="imp-y-go">${isZh() ? "恢复" : "Restore"}</button></div>`,
      (dlg) => {
        dlg.querySelector("#imp-y-go")?.addEventListener("click", async () => {
          try {
            const yaml = (dlg.querySelector("#imp-yaml") as HTMLTextAreaElement).value;
            await apiFetch("/control/backup/restore", { method: "POST", body: JSON.stringify({ yaml }) });
            dlg.close();
            toast(t("saved"));
          } catch (e: any) {
            toast(e.message, true);
          }
        });
      }
    );
  });

  container.querySelectorAll("[data-copy]").forEach((btn) => {
    btn.addEventListener("click", () => copyText((btn as HTMLElement).dataset.copy!, t("copied")));
  });

  // ── WebDAV Cloud Backup & Restore Handlers ────────────────────────────────
  const wdEnabledBadge = container.querySelector("#wd-enabled-badge") as HTMLElement;
  const wdStatusBar = container.querySelector("#wd-status-bar") as HTMLElement;
  const wdFeedback = container.querySelector("#wd-feedback") as HTMLElement;
  const wdTbody = container.querySelector("#wd-tbody") as HTMLElement;
  const wdEnabledInp = container.querySelector("#wd-enabled") as HTMLInputElement;
  const wdUrlInp = container.querySelector("#wd-server-url") as HTMLInputElement;
  const wdDirInp = container.querySelector("#wd-remote-dir") as HTMLInputElement;
  const wdUserInp = container.querySelector("#wd-username") as HTMLInputElement;
  const wdPwInp = container.querySelector("#wd-password") as HTMLInputElement;
  const wdClearPwWrap = container.querySelector("#wd-clear-pw-wrap") as HTMLElement;
  const wdClearPwCb = container.querySelector("#wd-clear-pw") as HTMLInputElement;
  const wdEncInp = container.querySelector("#wd-enc-password") as HTMLInputElement;
  const wdClearEncWrap = container.querySelector("#wd-clear-enc-wrap") as HTMLElement;
  const wdClearEncCb = container.querySelector("#wd-clear-enc") as HTMLInputElement;
  const wdInsecureCb = container.querySelector("#wd-insecure-tls") as HTMLInputElement;
  const wdAutoCb = container.querySelector("#wd-auto-enabled") as HTMLInputElement;
  const wdIntervalInp = container.querySelector("#wd-interval-h") as HTMLInputElement;
  const wdMaxInp = container.querySelector("#wd-max-backups") as HTMLInputElement;
  const wdSaveBtn = container.querySelector("#wd-save") as HTMLButtonElement;
  const wdTestBtn = container.querySelector("#wd-test") as HTMLButtonElement;
  const wdBackupBtn = container.querySelector("#wd-backup-now") as HTMLButtonElement;
  const wdRefreshBtn = container.querySelector("#wd-refresh-list") as HTMLButtonElement;
  const wdSyncBadge = container.querySelector("#wd-sync-badge") as HTMLElement;
  const wdSyncStatusBar = container.querySelector("#wd-sync-status-bar") as HTMLElement;
  const wdSyncEnabledCb = container.querySelector("#wd-sync-enabled") as HTMLInputElement;
  const wdSyncIntervalInp = container.querySelector("#wd-sync-interval") as HTMLInputElement;
  const wdScopeDnsFilters = container.querySelector("#wd-scope-dns-filters") as HTMLInputElement;
  const wdScopeDnsRules = container.querySelector("#wd-scope-dns-rules") as HTMLInputElement;
  const wdScopeAllowlist = container.querySelector("#wd-scope-allowlist") as HTMLInputElement;
  const wdScopeDnsUpstreams = container.querySelector("#wd-scope-dns-upstreams") as HTMLInputElement;
  const wdSyncNowBtn = container.querySelector("#wd-sync-now") as HTMLButtonElement;
  const wdSyncResetBtn = container.querySelector("#wd-sync-reset") as HTMLButtonElement;
  const wdSyncFeedback = container.querySelector("#wd-sync-feedback") as HTMLElement;

  const setWdSyncFeedback = (msg: string, kind: "ok" | "warn" | "err" | "") => {
    if (!msg) {
      wdSyncFeedback.style.display = "none";
      wdSyncFeedback.textContent = "";
      return;
    }
    wdSyncFeedback.className = `notice ${kind}`;
    wdSyncFeedback.textContent = msg;
    wdSyncFeedback.style.display = "block";
  };

  const setWdFeedback = (msg: string, kind: "ok" | "warn" | "err" | "") => {
    if (!msg) {
      wdFeedback.style.display = "none";
      wdFeedback.textContent = "";
      return;
    }
    wdFeedback.className = `notice ${kind} mb-2`;
    wdFeedback.textContent = msg;
    wdFeedback.style.display = "block";
  };

  const syncWdConfigUi = (cfg: WebDavConfigView) => {
    wdCfg = cfg;
    wdEnabledBadge.className = `badge ${cfg.enabled ? "badge-ok" : "badge-muted"}`;
    wdEnabledBadge.textContent = cfg.enabled ? (isZh() ? "已启用" : "Enabled") : (isZh() ? "未启用" : "Disabled");
    wdEnabledInp.checked = cfg.enabled;
    wdUrlInp.value = cfg.serverUrl || "";
    wdDirInp.value = cfg.remoteDir || "/AdGod";
    wdUserInp.value = cfg.username || "";
    wdInsecureCb.checked = cfg.allowInsecureTls;
    wdAutoCb.checked = cfg.autoBackupEnabled;
    wdIntervalInp.value = String(cfg.autoBackupIntervalHours || 24);
    wdMaxInp.value = String(cfg.maxRemoteBackups ?? 10);
    wdPwInp.value = "";
    wdPwInp.placeholder = cfg.hasPassword ? t("wdPasswordSaved") : "";
    wdClearPwCb.checked = false;
    wdClearPwWrap.style.display = cfg.hasPassword ? "inline-flex" : "none";
    wdEncInp.value = "";
    wdEncInp.placeholder = cfg.hasEncryptionPassword ? t("wdEncPasswordSaved") : "";
    wdClearEncCb.checked = false;
    wdClearEncWrap.style.display = cfg.hasEncryptionPassword ? "inline-flex" : "none";

    const stBadge =
      cfg.lastBackupStatus === "ok"
        ? `<span class="badge badge-ok">${esc(t("wdStatusOk"))}</span>`
        : cfg.lastBackupStatus === "error"
        ? `<span class="badge badge-danger">${esc(t("wdStatusError"))}</span>`
        : `<span class="badge badge-muted">—</span>`;
    const encBadge = cfg.hasEncryptionPassword
      ? `<span class="badge badge-ok">AES-256-GCM</span>`
      : `<span class="badge badge-muted">${esc(t("wdPlaintext"))}</span>`;
    const lastText = cfg.lastBackupAt ? fmtDateTimeLocal(cfg.lastBackupAt) : t("wdNeverBackedUp");
    const errHtml = cfg.lastBackupError
      ? `<div class="small text-danger" style="width:100%;word-break:break-word;">${esc(cfg.lastBackupError)}</div>`
      : "";
    wdStatusBar.innerHTML = `
      <div class="row" style="gap:10px;">
        <span class="secondary">${esc(t("wdLastBackup"))}:</span>
        <span class="mono fw-600">${esc(lastText)}</span>
        ${stBadge}
      </div>
      <div class="row" style="gap:8px;">
        ${encBadge}
        <span class="muted small mono">${esc(cfg.remoteDir || "/AdGod")}</span>
      </div>
      ${errHtml}
    `;

    const sc = cfg.syncScope || {
      subscriptions: true,
      userRules: true,
      allowlist: true,
      dnsFilters: true,
      dnsUserRules: true,
      dnsUpstreams: false,
      stealth: true,
    };
    wdSyncBadge.className = `badge ${cfg.syncEnabled ? "badge-ok" : "badge-muted"}`;
    wdSyncBadge.textContent = cfg.syncEnabled ? t("wdSyncAutoBadge") : t("wdSyncManualBadge");
    wdSyncEnabledCb.checked = Boolean(cfg.syncEnabled);
    wdSyncIntervalInp.value = String(cfg.syncIntervalMinutes || 15);
    wdScopeDnsFilters.checked = sc.dnsFilters !== false;
    wdScopeDnsRules.checked = sc.dnsUserRules !== false;
    wdScopeAllowlist.checked = sc.allowlist !== false;
    wdScopeDnsUpstreams.checked = Boolean(sc.dnsUpstreams);

    const syncStBadge =
      cfg.lastSyncStatus === "ok"
        ? `<span class="badge badge-ok">${esc(t("wdStatusOk"))}</span>`
        : cfg.lastSyncStatus === "error"
        ? `<span class="badge badge-danger">${esc(t("wdStatusError"))}</span>`
        : `<span class="badge badge-muted">—</span>`;
    const syncLastText = cfg.lastSyncAt ? fmtDateTimeLocal(cfg.lastSyncAt) : t("wdSyncNever");
    const syncErrHtml = cfg.lastSyncError
      ? `<div class="small text-danger" style="width:100%;word-break:break-word;">${esc(cfg.lastSyncError)}</div>`
      : "";
    wdSyncStatusBar.innerHTML = `
      <div class="row" style="gap:10px;">
        <span class="secondary">${esc(t("wdSyncLast"))}:</span>
        <span class="mono fw-600">${esc(syncLastText)}</span>
        ${syncStBadge}
      </div>
      <div class="row" style="gap:8px;">
        <span class="badge badge-info mono">${esc(t("wdSyncRevision"))} #${cfg.lastSyncRevision || 0}</span>
        ${cfg.syncDeviceId ? `<span class="muted small mono">${esc(cfg.syncDeviceId)}</span>` : ""}
      </div>
      ${syncErrHtml}
    `;
  };

  const buildWdPayload = () => {
    const rawInterval = parseInt(wdIntervalInp.value, 10);
    const rawMax = parseInt(wdMaxInp.value, 10);
    const rawSyncInt = parseInt(wdSyncIntervalInp.value, 10);
    const prevScope = wdCfg.syncScope || {
      subscriptions: true,
      userRules: true,
      allowlist: true,
      dnsFilters: true,
      dnsUserRules: true,
      dnsUpstreams: false,
      stealth: true,
    };
    const payload: Record<string, any> = {
      enabled: wdEnabledInp.checked,
      serverUrl: wdUrlInp.value.trim(),
      username: wdUserInp.value.trim(),
      remoteDir: wdDirInp.value.trim() || "/AdGod",
      allowInsecureTls: wdInsecureCb.checked,
      autoBackupEnabled: wdAutoCb.checked,
      autoBackupIntervalHours: Number.isNaN(rawInterval) ? 24 : rawInterval,
      maxRemoteBackups: Number.isNaN(rawMax) ? 10 : rawMax,
      clearPassword: wdClearPwCb.checked,
      clearEncryptionPassword: wdClearEncCb.checked,
      syncEnabled: wdSyncEnabledCb.checked,
      syncIntervalMinutes: Number.isNaN(rawSyncInt) ? 15 : rawSyncInt,
      syncScope: {
        subscriptions: prevScope.subscriptions !== false,
        userRules: prevScope.userRules !== false,
        allowlist: wdScopeAllowlist.checked,
        dnsFilters: wdScopeDnsFilters.checked,
        dnsUserRules: wdScopeDnsRules.checked,
        dnsUpstreams: wdScopeDnsUpstreams.checked,
        stealth: prevScope.stealth !== false,
      },
    };
    if (!wdClearPwCb.checked && wdPwInp.value.length > 0) {
      payload.password = wdPwInp.value;
    }
    if (!wdClearEncCb.checked && wdEncInp.value.length > 0) {
      payload.encryptionPassword = wdEncInp.value;
    }
    return payload;
  };

  const openRestoreDialog = (entry: WebDavBackupEntry) => {
    const isCrossApp = entry.sourceApp !== "home";
    const needReq = entry.encrypted && !wdCfg.hasEncryptionPassword;
    openDialog(
      t("wdRestoreTitle"),
      `
      <div class="notice warn mb-2">${esc(t("wdRestoreWarn"))}</div>
      ${isCrossApp ? `<div class="notice mb-2">${esc(t("wdRestoreCrossAppHint"))}</div>` : ""}
      <div class="mb-2">
        <div class="small muted">${esc(t("wdColFile"))}</div>
        <div class="mono fw-600" style="word-break:break-all;">${esc(entry.fileName)}</div>
        <div class="row mt-1" style="gap:6px;">
          <span class="badge ${esc(formatSourceAppBadgeClass(entry.sourceApp))}">${esc(formatSourceAppLabel(entry.sourceApp))}</span>
          <span class="badge ${entry.encrypted ? "badge-ok" : "badge-muted"}">${esc(entry.encrypted ? t("wdEncrypted") : t("wdPlaintext"))}</span>
          <span class="small muted mono">${esc(fmtBytes(entry.sizeBytes))}</span>
        </div>
      </div>
      ${
        entry.encrypted
          ? `<div class="field">
               <label for="wd-dlg-pwd">${esc(t("wdRestorePwdLabel"))}</label>
               <input class="input" id="wd-dlg-pwd" type="password" autocomplete="off" ${needReq ? "required" : ""} />
               <div class="small muted">${esc(needReq ? t("wdRestorePwdHintReq") : t("wdRestorePwdHintSaved"))}</div>
             </div>`
          : ""
      }
      <div id="wd-dlg-err" class="notice err mb-2" style="display:none;"></div>
      <div class="row" style="justify-content:flex-end;">
        <button type="button" class="btn" data-dlg-cancel>${esc(t("cancel"))}</button>
        <button type="button" class="btn btn-primary" id="wd-dlg-confirm">${esc(t("wdRestoreConfirm"))}</button>
      </div>
      `,
      (dlg) => {
        const errEl = dlg.querySelector("#wd-dlg-err") as HTMLElement;
        const pwdEl = dlg.querySelector("#wd-dlg-pwd") as HTMLInputElement | null;
        const goBtn = dlg.querySelector("#wd-dlg-confirm") as HTMLButtonElement;
        dlg.querySelector("[data-dlg-cancel]")?.addEventListener("click", () => dlg.close());
        if (needReq && pwdEl) pwdEl.focus();

        goBtn.addEventListener("click", async () => {
          errEl.style.display = "none";
          const pwd = pwdEl ? pwdEl.value : "";
          if (entry.encrypted && !wdCfg.hasEncryptionPassword && !pwd) {
            errEl.textContent = t("wdRestorePwdHintReq");
            errEl.style.display = "block";
            pwdEl?.focus();
            return;
          }
          goBtn.disabled = true;
          goBtn.textContent = t("wdBusy");
          try {
            const body: Record<string, any> = { fileName: entry.fileName };
            if (pwd) body.encryptionPassword = pwd;
            const res = await apiFetch("/control/webdav/restore", {
              method: "POST",
              body: JSON.stringify(body),
            });
            dlg.close();
            toast(`${t("wdRestoreDone")} (${res.rulesCount ?? 0})`);
            setWdFeedback(`${t("wdRestoreDone")}: ${entry.fileName}`, "ok");
          } catch (e: any) {
            errEl.textContent = e.message || "Restore failed";
            errEl.style.display = "block";
            pwdEl?.focus();
            goBtn.disabled = false;
            goBtn.textContent = t("wdRestoreConfirm");
          }
        });
      }
    );
  };

  const openDeleteDialog = (entry: WebDavBackupEntry) => {
    const isCrossApp = entry.sourceApp !== "home";
    openDialog(
      t("wdDeleteTitle"),
      `
      <p class="small secondary" style="margin-top:0;">${esc(t("wdDeleteWarn"))}</p>
      <pre class="code-box mb-2" style="white-space:pre-wrap;word-break:break-all;">${esc(entry.fileName)}</pre>
      ${isCrossApp ? `<div class="notice warn mb-2">${esc(t("wdDeleteOtherAppWarn"))}</div>` : ""}
      <div id="wd-del-err" class="notice err mb-2" style="display:none;"></div>
      <div class="row" style="justify-content:flex-end;">
        <button type="button" class="btn" data-dlg-cancel>${esc(t("cancel"))}</button>
        <button type="button" class="btn btn-danger" id="wd-del-confirm">${esc(t("wdDeleteConfirm"))}</button>
      </div>
      `,
      (dlg) => {
        const errEl = dlg.querySelector("#wd-del-err") as HTMLElement;
        const goBtn = dlg.querySelector("#wd-del-confirm") as HTMLButtonElement;
        dlg.querySelector("[data-dlg-cancel]")?.addEventListener("click", () => dlg.close());
        goBtn.addEventListener("click", async () => {
          errEl.style.display = "none";
          goBtn.disabled = true;
          goBtn.textContent = t("wdBusy");
          try {
            await apiFetch("/control/webdav/delete", {
              method: "POST",
              body: JSON.stringify({ fileName: entry.fileName }),
            });
            dlg.close();
            toast(t("deleted"));
            wdEntries = wdEntries.filter((x) => x.fileName !== entry.fileName);
            renderWdTable();
          } catch (e: any) {
            errEl.textContent = e.message || "Delete failed";
            errEl.style.display = "block";
            goBtn.disabled = false;
            goBtn.textContent = t("wdDeleteConfirm");
          }
        });
      }
    );
  };

  const renderWdTable = () => {
    if (wdListError) {
      wdTbody.innerHTML = `<tr><td colspan="6" class="text-danger small" style="text-align:center;padding:16px;">${esc(wdListError)}</td></tr>`;
      return;
    }
    if (!wdListLoaded) {
      const hint = wdCfg.serverUrl ? t("wdRefreshList") : t("wdNotConfigured");
      wdTbody.innerHTML = `<tr><td colspan="6" class="muted small" style="text-align:center;padding:16px;">${esc(hint)}</td></tr>`;
      return;
    }
    if (wdEntries.length === 0) {
      wdTbody.innerHTML = `<tr><td colspan="6" class="muted small" style="text-align:center;padding:16px;">${esc(t("wdListEmpty"))}</td></tr>`;
      return;
    }
    wdTbody.innerHTML = wdEntries
      .map(
        (entry, idx) => `<tr>
          <td class="mono webdav-file-cell">${esc(entry.fileName)}</td>
          <td><span class="badge ${esc(formatSourceAppBadgeClass(entry.sourceApp))}">${esc(formatSourceAppLabel(entry.sourceApp))}</span></td>
          <td><span class="badge ${entry.encrypted ? "badge-ok" : "badge-muted"}">${esc(entry.encrypted ? t("wdEncrypted") : t("wdPlaintext"))}</span></td>
          <td class="mono small">${esc(fmtBytes(entry.sizeBytes))}</td>
          <td class="small muted">${esc(entry.lastModified ? fmtDateTimeLocal(entry.lastModified) : "—")}</td>
          <td style="text-align:right;white-space:nowrap;">
            <button type="button" class="btn btn-sm" data-wd-restore="${idx}">${esc(t("wdRestore"))}</button>
            <button type="button" class="btn btn-sm btn-danger" data-wd-delete="${idx}">${esc(t("delete"))}</button>
          </td>
        </tr>`
      )
      .join("");

    wdTbody.querySelectorAll("[data-wd-restore]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const entry = wdEntries[Number((btn as HTMLElement).dataset.wdRestore)];
        if (entry) openRestoreDialog(entry);
      });
    });
    wdTbody.querySelectorAll("[data-wd-delete]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const entry = wdEntries[Number((btn as HTMLElement).dataset.wdDelete)];
        if (entry) openDeleteDialog(entry);
      });
    });
  };

  const refreshWdList = async (silent = false) => {
    if (!wdCfg.serverUrl) {
      wdListLoaded = false;
      wdListError = "";
      renderWdTable();
      if (!silent) toast(t("wdNotConfigured"), true);
      return;
    }
    wdRefreshBtn.disabled = true;
    try {
      const res = await apiFetch<{ ok: boolean; entries: WebDavBackupEntry[] }>("/control/webdav/list");
      wdEntries = res.entries || [];
      wdListError = "";
      wdListLoaded = true;
      renderWdTable();
    } catch (e: any) {
      wdEntries = [];
      wdListError = e.message || "List failed";
      wdListLoaded = true;
      renderWdTable();
      if (!silent) toast(wdListError, true);
    } finally {
      wdRefreshBtn.disabled = false;
    }
  };

  wdSaveBtn.addEventListener("click", async () => {
    wdSaveBtn.disabled = true;
    setWdFeedback("", "");
    try {
      const res = await apiFetch<{ ok: boolean; config: WebDavConfigView }>("/control/webdav/config", {
        method: "POST",
        body: JSON.stringify(buildWdPayload()),
      });
      syncWdConfigUi(res.config);
      toast(t("saved"));
      setWdFeedback(t("saved"), "ok");
    } catch (e: any) {
      setWdFeedback(e.message || "Save failed", "err");
      toast(e.message, true);
    } finally {
      wdSaveBtn.disabled = false;
    }
  });

  wdTestBtn.addEventListener("click", async () => {
    wdTestBtn.disabled = true;
    setWdFeedback(t("wdBusy"), "");
    try {
      const res = await apiFetch<{ ok: boolean; dirExists: boolean; message: string }>("/control/webdav/test", {
        method: "POST",
        body: JSON.stringify(buildWdPayload()),
      });
      setWdFeedback(res.message || "WebDAV connection verified", res.dirExists ? "ok" : "warn");
      toast(res.message || "OK");
    } catch (e: any) {
      setWdFeedback(e.message || "Connection test failed", "err");
      toast(e.message, true);
    } finally {
      wdTestBtn.disabled = false;
    }
  });

  wdBackupBtn.addEventListener("click", async () => {
    if (!wdCfg.serverUrl) {
      toast(t("wdNotConfigured"), true);
      setWdFeedback(t("wdNotConfigured"), "warn");
      return;
    }
    wdBackupBtn.disabled = true;
    setWdFeedback(t("wdBusy"), "");
    try {
      const res = await apiFetch<{
        ok: boolean;
        fileName: string;
        encrypted: boolean;
        sizeBytes: number;
        prunedCount: number;
        config: WebDavConfigView;
      }>("/control/webdav/backup", { method: "POST" });
      syncWdConfigUi(res.config);
      const summary = `${t("wdBackupDone")}: ${res.fileName} (${fmtBytes(res.sizeBytes)}${res.prunedCount > 0 ? `, pruned ${res.prunedCount}` : ""})`;
      setWdFeedback(summary, "ok");
      toast(t("wdBackupDone"));
      await refreshWdList(true);
    } catch (e: any) {
      try {
        const latest = await apiFetch<WebDavConfigView>("/control/webdav/config");
        syncWdConfigUi(latest);
      } catch {
        // ignore
      }
      setWdFeedback(e.message || "Backup failed", "err");
      toast(e.message, true);
    } finally {
      wdBackupBtn.disabled = false;
    }
  });

  wdRefreshBtn.addEventListener("click", () => {
    void refreshWdList(false);
  });

  const openSyncPasswordDialog = (errMsg?: string) => {
    openDialog(
      t("wdSyncPwdTitle"),
      `
      <div class="notice warn mb-2">${esc(t("wdSyncPwdHint"))}</div>
      <div class="field">
        <label for="wd-sync-dlg-pwd">${esc(t("wdRestorePwdLabel"))}</label>
        <input class="input" id="wd-sync-dlg-pwd" type="password" autocomplete="off" required />
      </div>
      <div id="wd-sync-dlg-err" class="notice err mb-2" style="display:${errMsg ? "block" : "none"};">${esc(errMsg || "")}</div>
      <div class="row" style="justify-content:flex-end;">
        <button type="button" class="btn" data-dlg-cancel>${esc(t("cancel"))}</button>
        <button type="button" class="btn btn-primary" id="wd-sync-dlg-go">${esc(t("wdSyncPwdConfirm"))}</button>
      </div>
      `,
      (dlg) => {
        const pwdEl = dlg.querySelector("#wd-sync-dlg-pwd") as HTMLInputElement;
        const errEl = dlg.querySelector("#wd-sync-dlg-err") as HTMLElement;
        const goBtn = dlg.querySelector("#wd-sync-dlg-go") as HTMLButtonElement;
        dlg.querySelector("[data-dlg-cancel]")?.addEventListener("click", () => dlg.close());
        pwdEl.focus();
        goBtn.addEventListener("click", async () => {
          const pwd = pwdEl.value;
          if (!pwd) {
            errEl.textContent = t("wdSyncPwdHint");
            errEl.style.display = "block";
            pwdEl.focus();
            return;
          }
          goBtn.disabled = true;
          goBtn.textContent = t("wdBusy");
          try {
            const res = await runSyncRequest(pwd);
            if (res) dlg.close();
          } catch (e: any) {
            errEl.textContent = e.message || "Sync failed";
            errEl.style.display = "block";
            pwdEl.focus();
          } finally {
            goBtn.disabled = false;
            goBtn.textContent = t("wdSyncPwdConfirm");
          }
        });
      }
    );
  };

  const runSyncRequest = async (encryptionPassword?: string): Promise<WebDavSyncResult | null> => {
    const body = encryptionPassword ? { encryptionPassword } : {};
    const resp = await fetch("/control/webdav/sync", {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    const text = await resp.text();
    let data: any = null;
    try {
      data = text ? JSON.parse(text) : null;
    } catch {
      data = { error: text };
    }
    try {
      const latest = await apiFetch<WebDavConfigView>("/control/webdav/config");
      syncWdConfigUi(latest);
    } catch {
      // ignore
    }
    if (!resp.ok) {
      if (data?.needsPassword) {
        if (encryptionPassword) {
          throw new Error(data.error || "Incorrect decryption password");
        }
        setWdSyncFeedback(data.error || t("wdSyncPwdHint"), "warn");
        openSyncPasswordDialog(data.error);
        return null;
      }
      const msg = data?.error || `HTTP ${resp.status}`;
      setWdSyncFeedback(msg, "err");
      toast(msg, true);
      return null;
    }
    const res = data as WebDavSyncResult;
    const summary =
      !res.uploaded && !res.appliedLocal
        ? `${t("wdSyncNoop")} (#${res.revision})`
        : `${t("wdSyncDone")} #${res.revision} (↓${res.pulledChanges} / ↑${res.pushedChanges}${res.tombstonesPruned > 0 ? `, GC ${res.tombstonesPruned}` : ""})`;
    setWdSyncFeedback(summary, "ok");
    toast(t("wdSyncDone"));
    return res;
  };

  wdSyncNowBtn.addEventListener("click", async () => {
    if (!wdCfg.serverUrl) {
      toast(t("wdNotConfigured"), true);
      setWdSyncFeedback(t("wdNotConfigured"), "warn");
      return;
    }
    wdSyncNowBtn.disabled = true;
    setWdSyncFeedback(t("wdBusy"), "");
    try {
      await runSyncRequest();
    } catch (e: any) {
      setWdSyncFeedback(e.message || "Sync failed", "err");
      toast(e.message, true);
    } finally {
      wdSyncNowBtn.disabled = false;
    }
  });

  wdSyncResetBtn.addEventListener("click", () => {
    openDialog(
      t("wdSyncResetTitle"),
      `
      <div class="notice warn mb-2">${esc(t("wdSyncResetWarn"))}</div>
      <div id="wd-sync-reset-err" class="notice err mb-2" style="display:none;"></div>
      <div class="row" style="justify-content:flex-end;">
        <button type="button" class="btn" data-dlg-cancel>${esc(t("cancel"))}</button>
        <button type="button" class="btn btn-danger" id="wd-sync-reset-go">${esc(t("wdSyncResetConfirm"))}</button>
      </div>
      `,
      (dlg) => {
        const errEl = dlg.querySelector("#wd-sync-reset-err") as HTMLElement;
        const goBtn = dlg.querySelector("#wd-sync-reset-go") as HTMLButtonElement;
        dlg.querySelector("[data-dlg-cancel]")?.addEventListener("click", () => dlg.close());
        goBtn.addEventListener("click", async () => {
          goBtn.disabled = true;
          try {
            const res = await apiFetch<{ ok: boolean; config: WebDavConfigView }>("/control/webdav/sync/reset", {
              method: "POST",
            });
            dlg.close();
            syncWdConfigUi(res.config);
            setWdSyncFeedback(t("wdSyncResetDone"), "ok");
            toast(t("wdSyncResetDone"));
          } catch (e: any) {
            errEl.textContent = e.message || "Reset failed";
            errEl.style.display = "block";
            goBtn.disabled = false;
          }
        });
      }
    );
  });

  syncWdConfigUi(wdCfg);
  renderWdTable();
  if (wdCfg.enabled && wdCfg.serverUrl) {
    void refreshWdList(true);
  }
}
