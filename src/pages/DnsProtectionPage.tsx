import { useEffect, useRef, useState } from "react";
import { Activity, Plus, Trash2, X, ShieldCheck, ChevronLeft } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type {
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

  const dialogRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(dialogRef);

  useEffect(() => {
    setRulesText(dns.dnsUserRules.join("\n"));
  }, [dns.dnsUserRules]);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (customOpen && !d.open) d.showModal();
    if (!customOpen && d.open) d.close();
  }, [customOpen]);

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
          <div className="form-group" style={{ marginBottom: 0 }}>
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
              });
              setCName("");
              setCEndpoint("");
              setCBootstrap("");
              setCustomOpen(false);
            }}
          >
            {dict.adBlocker.add}
          </button>
        </div>
      </dialog>
    </div>
  );
}
