import { useEffect, useRef, useState } from "react";
import { Activity, Plus, Trash2, X, ShieldCheck, ChevronLeft, Server, Link2, Upload } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type {
  AdGodHomeProbeResult,
  DnsBlockingMode,
  DnsCacheStats,
  DnsProtocol,
  DnsServerPreset,
  DnsSettings,
} from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface DnsProtectionPageProps {
  dict: Dict;
  dns: DnsSettings;
  cacheStats: DnsCacheStats;
  totalDnsRules: number;
  isElevated: boolean;
  onUpdate: (next: DnsSettings) => Promise<void>;
  onTestLatency: (serverId: string) => Promise<number | null>;
  onAddCustom: (server: DnsServerPreset) => Promise<void>;
  onProbeAdGodHome: (
    address: string,
    apiToken: string,
    allowInsecureTls: boolean
  ) => Promise<AdGodHomeProbeResult | null>;
  onOpenHomeImport: (raw: string) => Promise<boolean>;
  onClearCache: () => Promise<void>;
  onBindPort53: () => Promise<void>;
  onRestoreDns: () => Promise<void>;
  onBack?: () => void;
}

export function DnsProtectionPage({
  dict,
  dns,
  cacheStats,
  totalDnsRules,
  isElevated,
  onUpdate,
  onTestLatency,
  onAddCustom,
  onProbeAdGodHome,
  onOpenHomeImport,
  onClearCache,
  onBindPort53,
  onRestoreDns,
  onBack,
}: DnsProtectionPageProps) {
  const [testingId, setTestingId] = useState<string | null>(null);
  const [rulesText, setRulesText] = useState(dns.dnsUserRules.join("\n"));
  const [customOpen, setCustomOpen] = useState(false);
  const [cName, setCName] = useState("");
  const [cProto, setCProto] = useState<DnsProtocol>("doh");
  const [cEndpoint, setCEndpoint] = useState("");
  const [cBootstrap, setCBootstrap] = useState("");
  const [cInsecure, setCInsecure] = useState(false);

  const [homeOpen, setHomeOpen] = useState(false);
  const [homeAddr, setHomeAddr] = useState("");
  const [homeToken, setHomeToken] = useState("");
  const [homeClientId, setHomeClientId] = useState("desktop-win");
  const [homeAllowInsecure, setHomeAllowInsecure] = useState(true);
  const [homeProbing, setHomeProbing] = useState(false);
  const [homeProbe, setHomeProbe] = useState<AdGodHomeProbeResult | null>(null);
  const [homeProto, setHomeProto] = useState<DnsProtocol>("doh");

  const [importOpen, setImportOpen] = useState(false);
  const [importRaw, setImportRaw] = useState("");

  const dialogRef = useRef<HTMLDialogElement>(null);
  const homeDialogRef = useRef<HTMLDialogElement>(null);
  const importDialogRef = useRef<HTMLDialogElement>(null);
  const importFileRef = useRef<HTMLInputElement>(null);
  useDialogLightDismiss(dialogRef);
  useDialogLightDismiss(homeDialogRef);
  useDialogLightDismiss(importDialogRef);

  useEffect(() => {
    setRulesText(dns.dnsUserRules.join("\n"));
  }, [dns.dnsUserRules]);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (customOpen && !d.open) d.showModal();
    if (!customOpen && d.open) d.close();
  }, [customOpen]);

  useEffect(() => {
    const d = homeDialogRef.current;
    if (!d) return;
    if (homeOpen && !d.open) d.showModal();
    if (!homeOpen && d.open) d.close();
  }, [homeOpen]);

  useEffect(() => {
    const d = importDialogRef.current;
    if (!d) return;
    if (importOpen && !d.open) d.showModal();
    if (!importOpen && d.open) d.close();
  }, [importOpen]);

  const openHomeDialog = () => {
    if (!homeAddr) {
      const existingLan = dns.servers.find((s) => {
        if (!s.custom) return false;
        const m = s.endpoint.match(/^(?:[a-z]+:\/\/)?((?:10|127|192\.168|172\.(?:1[6-9]|2\d|3[01]))\.[\d.]+)/i);
        return Boolean(m);
      });
      if (existingLan) {
        const m = existingLan.endpoint.match(/^(?:[a-z]+:\/\/)?([\d.]+)/);
        if (m) setHomeAddr(m[1]);
      }
    }
    setHomeOpen(true);
  };

  const handlePing = async (id: string) => {
    setTestingId(id);
    try {
      await onTestLatency(id);
    } finally {
      setTestingId(null);
    }
  };

  const handlePingAll = async () => {
    for (const s of dns.servers) {
      await handlePing(s.id);
    }
  };

  const protoBadgeClass = (p: DnsProtocol) =>
    p === "doh" ? "badge badge-allowed" : p === "dot" ? "badge badge-dns" : "badge badge-bypassed";

  return (
    <div>
      {onBack && (
        <button type="button" className="subpage-back" onClick={onBack}>
          <ChevronLeft size={15} />
          <span>{dict.protection.title}</span>
        </button>
      )}
      <div className="page-header">
        <div>
          <h1 className="page-title">{dict.dns.title}</h1>
          <p className="page-subtitle">{dict.dns.subtitle}</p>
        </div>
        <FluentToggle
          checked={dns.enabled}
          onChange={(v) => onUpdate({ ...dns, enabled: v })}
          large
          ariaLabel={dict.dns.master}
        />
      </div>

      <div className="inline-row" style={{ marginBottom: 10 }}>
        <div className="section-heading" style={{ margin: 0 }}>
          {dict.dns.serversTitle}
        </div>
        <div className="spacer" />
        <button type="button" className="btn btn-sm" onClick={handlePingAll}>
          <Activity size={14} />
          {dict.dns.pingAll}
        </button>
        <button type="button" className="btn btn-sm" onClick={() => setImportOpen(true)}>
          <Link2 size={14} />
          {dict.dns.importLinkBtn}
        </button>
        <button type="button" className="btn btn-sm" onClick={openHomeDialog}>
          <Server size={14} />
          {dict.dns.connectHome}
        </button>
        <button type="button" className="btn btn-primary btn-sm" onClick={() => setCustomOpen(true)}>
          <Plus size={14} />
          {dict.dns.addCustom}
        </button>
      </div>

      <div className="grid-2" style={{ marginBottom: 18 }}>
        {dns.servers.map((srv) => {
          const active = dns.selectedServerId === srv.id;
          return (
            <div
              key={srv.id}
              className="card card-interactive"
              onClick={() => onUpdate({ ...dns, selectedServerId: srv.id })}
              style={{
                borderColor: active ? "var(--accent)" : undefined,
                background: active ? "var(--accent-soft)" : undefined,
              }}
            >
              <div className="inline-row" style={{ marginBottom: 4 }}>
                <span className="row-title">{srv.name}</span>
                <span className={protoBadgeClass(srv.protocol)}>{srv.protocol.toUpperCase()}</span>
                {srv.allowInsecureTls && (
                  <span className="badge badge-bypassed">{dict.dns.insecureBadge}</span>
                )}
                <div className="spacer" />
                {active && (
                  <span className="badge badge-allowed">
                    <ShieldCheck size={11} />
                    {dict.dns.selected}
                  </span>
                )}
              </div>
              <div className="row-desc">{srv.description}</div>
              <div
                className="inline-row"
                style={{ marginTop: 8, fontSize: 11.5, color: "var(--text-muted)" }}
              >
                <span className="mono truncate" style={{ maxWidth: 230 }}>
                  {srv.endpoint}
                </span>
                <div className="spacer" />
                {srv.lastLatencyMs !== null && (
                  <span
                    className="mono"
                    style={{
                      color:
                        srv.lastLatencyMs < 80
                          ? "var(--accent)"
                          : srv.lastLatencyMs < 200
                            ? "var(--warning)"
                            : "var(--danger)",
                    }}
                  >
                    {srv.lastLatencyMs} ms
                  </span>
                )}
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={testingId === srv.id}
                  onClick={(e) => {
                    e.stopPropagation();
                    handlePing(srv.id);
                  }}
                >
                  {testingId === srv.id ? "..." : dict.dns.ping}
                </button>
                {srv.custom && (
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={(e) => {
                      e.stopPropagation();
                      const nextServers = dns.servers.filter((s) => s.id !== srv.id);
                      const nextSelected =
                        dns.selectedServerId === srv.id
                          ? (nextServers[0]?.id ?? "")
                          : dns.selectedServerId;
                      onUpdate({ ...dns, servers: nextServers, selectedServerId: nextSelected });
                    }}
                  >
                    <Trash2 size={14} />
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>

      <div className="grid-2" style={{ marginBottom: 16 }}>
        <div className="card">
          <div className="row-title" style={{ marginBottom: 8 }}>
            {dict.dns.cacheTitle}
          </div>
          <div className="grid-3" style={{ gap: 8, marginBottom: 12 }}>
            <div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{dict.dns.entries}</div>
              <div className="mono" style={{ fontSize: 18, fontWeight: 600 }}>
                {cacheStats.entries}
              </div>
            </div>
            <div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{dict.dns.hits}</div>
              <div className="mono" style={{ fontSize: 18, fontWeight: 600 }}>
                {cacheStats.hits}
              </div>
            </div>
            <div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{dict.dns.hitRate}</div>
              <div className="mono" style={{ fontSize: 18, fontWeight: 600 }}>
                {cacheStats.hitRate.toFixed(1)}%
              </div>
            </div>
          </div>
          <div className="inline-row">
            <label className="inline-row" style={{ fontSize: 12.5, gap: 6 }}>
              <span>{dict.dns.blockingMode}:</span>
              <select
                className="select"
                value={dns.blockingMode}
                onChange={(e) =>
                  onUpdate({ ...dns, blockingMode: e.target.value as DnsBlockingMode })
                }
              >
                <option value="zeroIp">{dict.dns.zeroIp}</option>
                <option value="nxDomain">{dict.dns.nxDomain}</option>
              </select>
            </label>
            <div className="spacer" />
            <button type="button" className="btn btn-sm" onClick={onClearCache}>
              {dict.dns.clearCache}
            </button>
          </div>
        </div>

        <div className="card">
          <div className="row-title" style={{ marginBottom: 4 }}>
            {dict.dns.portTitle}
          </div>
          <div className="row-desc" style={{ marginBottom: 12 }}>
            {dict.dns.portDesc}
          </div>
          <div className="inline-row" style={{ gap: 10, flexWrap: "wrap" }}>
            <span className="meta-chip mono">127.0.0.1:{dns.listenPort}</span>
            <span className={`meta-chip${isElevated ? " ok" : ""}`}>
              {isElevated ? "Admin" : "Standard User"}
            </span>
            <div className="spacer" />
            {dns.systemDnsPort53 ? (
              <button type="button" className="btn btn-sm" onClick={onRestoreDns}>
                {dict.dns.restoreDns}
              </button>
            ) : (
              <button type="button" className="btn btn-sm" onClick={onBindPort53}>
                {dict.dns.bindPort53}
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="card">
        <div className="inline-row" style={{ marginBottom: 6 }}>
          <div>
            <div className="row-title">
              {dict.dns.userRulesTitle}{" "}
              <span className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)", fontWeight: 400 }}>
                ({totalDnsRules} active rules)
              </span>
            </div>
            <div className="row-desc">{dict.dns.userRulesDesc}</div>
          </div>
          <div className="spacer" />
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() =>
              onUpdate({
                ...dns,
                dnsUserRules: rulesText
                  .split("\n")
                  .map((l) => l.trim())
                  .filter(Boolean),
              })
            }
          >
            {dict.adBlocker.save}
          </button>
        </div>
        <textarea
          rows={6}
          className="textarea"
          placeholder="||ads.example.com^&#10;@@||safe.example.com^&#10;0.0.0.0 telemetry.example"
          value={rulesText}
          onChange={(e) => setRulesText(e.target.value)}
        />
      </div>

      <dialog
        ref={dialogRef}
        aria-labelledby="custom-dns-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setCustomOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="custom-dns-title" className="dialog-title">
            {dict.dns.addCustom}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setCustomOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <div className="form-group">
            <label className="form-label">名称</label>
            <input
              type="text"
              autoFocus
              className="input"
              style={{ width: "100%" }}
              placeholder="My Private DoH"
              value={cName}
              onChange={(e) => setCName(e.target.value)}
            />
          </div>
          <div className="form-group">
            <label className="form-label">协议</label>
            <select
              className="select"
              style={{ width: "100%" }}
              value={cProto}
              onChange={(e) => setCProto(e.target.value as DnsProtocol)}
            >
              <option value="doh">DoH (DNS over HTTPS)</option>
              <option value="dot">DoT (DNS over TLS)</option>
              <option value="udp">UDP</option>
            </select>
          </div>
          <div className="form-group">
            <label className="form-label">端点地址</label>
            <input
              type="text"
              className="input mono"
              style={{ width: "100%" }}
              placeholder={
                cProto === "doh"
                  ? "https://dns.example.com/dns-query"
                  : cProto === "dot"
                    ? "tls://dns.example.com"
                    : "1.1.1.1:53"
              }
              value={cEndpoint}
              onChange={(e) => setCEndpoint(e.target.value)}
            />
          </div>
          <div className="form-group" style={{ marginBottom: cProto === "udp" ? 0 : 12 }}>
            <label className="form-label">Bootstrap IP（可选，防循环解析）</label>
            <input
              type="text"
              className="input mono"
              style={{ width: "100%" }}
              placeholder="1.1.1.1"
              value={cBootstrap}
              onChange={(e) => setCBootstrap(e.target.value)}
            />
          </div>
          {(cProto === "doh" || cProto === "dot") && (
            <label className="inline-row" style={{ fontSize: 12.5, gap: 8, cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={cInsecure}
                onChange={(e) => setCInsecure(e.target.checked)}
              />
              <span>{dict.dns.allowInsecureTls}</span>
            </label>
          )}
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setCustomOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!cName.trim() || !cEndpoint.trim()}
            onClick={async () => {
              await onAddCustom({
                id: "",
                name: cName.trim(),
                provider: "Custom",
                description: "用户自定义加密 DNS 上游",
                protocol: cProto,
                endpoint: cEndpoint.trim(),
                bootstrapIp: cBootstrap.trim() || null,
                custom: true,
                lastLatencyMs: null,
                allowInsecureTls: cProto === "udp" ? false : cInsecure,
              });
              setCName("");
              setCEndpoint("");
              setCBootstrap("");
              setCInsecure(false);
              setCustomOpen(false);
            }}
          >
            {dict.adBlocker.add}
          </button>
        </div>
      </dialog>

      <dialog
        ref={homeDialogRef}
        aria-labelledby="adgod-home-dialog-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setHomeOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="adgod-home-dialog-title" className="dialog-title">
            {dict.dns.homeDialogTitle}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setHomeOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <p className="row-desc" style={{ marginTop: 0, marginBottom: 12 }}>
            {dict.dns.homeDialogDesc}
          </p>
          <div className="form-group">
            <label className="form-label">{dict.dns.homeAddress}</label>
            <div className="inline-row" style={{ gap: 8 }}>
              <input
                type="text"
                autoFocus
                className="input mono"
                style={{ flex: 1 }}
                placeholder="192.168.1.7"
                value={homeAddr}
                onChange={(e) => setHomeAddr(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={!homeAddr.trim() || homeProbing}
                onClick={async () => {
                  setHomeProbing(true);
                  try {
                    const res = await onProbeAdGodHome(
                      homeAddr.trim(),
                      homeToken,
                      homeAllowInsecure
                    );
                    setHomeProbe(res);
                    if (res) {
                      if (res.dnsAddresses.doh) setHomeProto("doh");
                      else if (res.dnsAddresses.dot) setHomeProto("dot");
                      else setHomeProto("udp");
                    }
                  } finally {
                    setHomeProbing(false);
                  }
                }}
              >
                {homeProbing ? dict.dns.homeProbing : dict.dns.homeProbe}
              </button>
            </div>
          </div>
          <div className="form-group">
            <label className="form-label">{dict.dns.homeToken}</label>
            <input
              type="password"
              className="input mono"
              style={{ width: "100%" }}
              placeholder="Bearer Token"
              value={homeToken}
              onChange={(e) => setHomeToken(e.target.value)}
            />
          </div>
          <div className="form-group">
            <label className="form-label">{dict.dns.homeClientId}</label>
            <input
              type="text"
              className="input mono"
              style={{ width: "100%" }}
              placeholder="desktop-win"
              value={homeClientId}
              onChange={(e) => setHomeClientId(e.target.value)}
            />
          </div>
          <label
            className="inline-row"
            style={{ fontSize: 12.5, gap: 8, cursor: "pointer", marginBottom: homeProbe ? 12 : 0 }}
          >
            <input
              type="checkbox"
              checked={homeAllowInsecure}
              onChange={(e) => setHomeAllowInsecure(e.target.checked)}
            />
            <span>{dict.dns.allowInsecureTls}</span>
          </label>

          {homeProbe && (
            <div className="card" style={{ padding: 12, background: "var(--accent-soft)" }}>
              <div className="inline-row" style={{ gap: 8, marginBottom: 8 }}>
                <ShieldCheck size={15} style={{ color: "var(--accent)" }} />
                <strong style={{ fontSize: 13 }}>
                  {dict.dns.homeStatusOnline} {homeProbe.name} v{homeProbe.version}
                </strong>
                <div className="spacer" />
                <span className="badge badge-allowed mono" style={{ fontSize: 11 }}>
                  {homeProbe.endpointUrl}
                </span>
              </div>
              <div className="form-label">{dict.dns.homeProtoLabel}</div>
              <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
                {homeProbe.dnsAddresses.doh && (
                  <button
                    type="button"
                    className={`btn btn-sm${homeProto === "doh" ? " btn-primary" : ""}`}
                    onClick={() => setHomeProto("doh")}
                  >
                    DoH ({homeProbe.dnsAddresses.doh})
                  </button>
                )}
                {homeProbe.dnsAddresses.dot && (
                  <button
                    type="button"
                    className={`btn btn-sm${homeProto === "dot" ? " btn-primary" : ""}`}
                    onClick={() => setHomeProto("dot")}
                  >
                    DoT ({homeProbe.dnsAddresses.dot})
                  </button>
                )}
                {homeProbe.dnsAddresses.udp && (
                  <button
                    type="button"
                    className={`btn btn-sm${homeProto === "udp" ? " btn-primary" : ""}`}
                    onClick={() => setHomeProto("udp")}
                  >
                    UDP ({homeProbe.dnsAddresses.udp.replace(/^udp:\/\//, "")})
                  </button>
                )}
              </div>
            </div>
          )}
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setHomeOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!homeProbe}
            onClick={async () => {
              if (!homeProbe) return;
              let endpoint = "";
              if (homeProto === "doh" && homeProbe.dnsAddresses.doh) {
                const base = homeProbe.dnsAddresses.doh.replace(/\/+$/, "");
                const cid = homeClientId.trim();
                endpoint = cid ? `${base}/${encodeURIComponent(cid)}` : base;
              } else if (homeProto === "dot" && homeProbe.dnsAddresses.dot) {
                endpoint = homeProbe.dnsAddresses.dot;
              } else {
                endpoint = homeProbe.dnsAddresses.udp.replace(/^udp:\/\//, "");
              }
              const hostMatch = endpoint.match(/^(?:[a-z]+:\/\/)?(\d{1,3}(?:\.\d{1,3}){3})/i);
              await onAddCustom({
                id: "adgod-home-lan",
                name: `AdGod Home (${homeProto.toUpperCase()})`,
                provider: "AdGod Home",
                description: `局域网 AdGod Home v${homeProbe.version}`,
                protocol: homeProto,
                endpoint,
                bootstrapIp: hostMatch ? hostMatch[1] : null,
                custom: true,
                lastLatencyMs: null,
                allowInsecureTls: homeProto === "udp" ? false : homeAllowInsecure,
              });
              setHomeOpen(false);
            }}
          >
            {dict.dns.homeApply}
          </button>
        </div>
      </dialog>

      <dialog
        ref={importDialogRef}
        aria-labelledby="import-home-link-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setImportOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="import-home-link-title" className="dialog-title">
            {dict.dns.importLinkDialogTitle}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setImportOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <p className="row-desc" style={{ marginTop: 0, marginBottom: 12 }}>
            {dict.dns.importLinkDialogDesc}
          </p>
          <textarea
            rows={4}
            autoFocus
            className="textarea mono"
            placeholder={dict.dns.importLinkPlaceholder}
            value={importRaw}
            onChange={(e) => setImportRaw(e.target.value)}
          />
          <div className="inline-row" style={{ marginTop: 10, gap: 8 }}>
            <input
              ref={importFileRef}
              type="file"
              accept=".json"
              style={{ display: "none" }}
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file) return;
                const text = await file.text();
                const ok = await onOpenHomeImport(text);
                if (ok) {
                  setImportRaw("");
                  setImportOpen(false);
                }
              }}
            />
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => importFileRef.current?.click()}
            >
              <Upload size={13} />
              {dict.dns.importLinkChooseFile}
            </button>
          </div>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setImportOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!importRaw.trim()}
            onClick={async () => {
              const ok = await onOpenHomeImport(importRaw.trim());
              if (ok) {
                setImportRaw("");
                setImportOpen(false);
              }
            }}
          >
            {dict.dns.importLinkParseBtn}
          </button>
        </div>
      </dialog>
    </div>
  );
}
