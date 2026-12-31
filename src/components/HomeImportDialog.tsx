import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, CheckCircle2, ShieldCheck, X } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type {
  AdGodHomeProbeResult,
  ApplyHomeImportRequest,
  DnsProtocol,
  HomeImportProfile,
} from "../types/ipc";
import { useDialogLightDismiss } from "../utils/dialog";

interface HomeImportDialogProps {
  dict: Dict;
  profile: HomeImportProfile | null;
  onProbe: (
    address: string,
    apiToken: string,
    allowInsecureTls: boolean
  ) => Promise<AdGodHomeProbeResult | null>;
  onApply: (request: ApplyHomeImportRequest) => Promise<unknown>;
  onClose: () => void;
}

const CLIENT_ID_RE = /^[A-Za-z0-9._-]{0,64}$/;

function buildDohPreview(dohBase: string | null, clientId: string): string {
  if (!dohBase) return "";
  const cleanBase = dohBase.trim().replace(/\/+$/, "");
  const cid = clientId.trim();
  if (!cid) return cleanBase;
  try {
    const parsed = new URL(cleanBase);
    const trimmedPath = parsed.pathname.replace(/\/+$/, "");
    if (trimmedPath.toLowerCase().endsWith("/dns-query")) {
      parsed.pathname = `${trimmedPath}/${encodeURIComponent(cid)}`;
      return parsed.toString();
    }
    return cleanBase;
  } catch {
    if (cleanBase.toLowerCase().endsWith("/dns-query")) {
      return `${cleanBase}/${encodeURIComponent(cid)}`;
    }
    return cleanBase;
  }
}

export function HomeImportDialog({
  dict,
  profile,
  onProbe,
  onApply,
  onClose,
}: HomeImportDialogProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const closingProgrammaticallyRef = useRef(false);
  useDialogLightDismiss(dialogRef);

  const [protocol, setProtocol] = useState<DnsProtocol>("doh");
  const [clientId, setClientId] = useState("desktop-win");
  const [allowInsecureTls, setAllowInsecureTls] = useState(false);
  const [syncConfig, setSyncConfig] = useState(false);
  const [dohUrl, setDohUrl] = useState<string | null>(null);
  const [dotUrl, setDotUrl] = useState<string | null>(null);
  const [udpAddr, setUdpAddr] = useState<string | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeResult, setProbeResult] = useState<AdGodHomeProbeResult | null>(null);
  const [probeError, setProbeError] = useState<string | null>(null);
  const [applying, setApplying] = useState(false);
  const [applyError, setApplyError] = useState<string | null>(null);

  useEffect(() => {
    if (!profile) return;
    setProtocol(profile.effectiveProtocol);
    setClientId(profile.clientId || "desktop-win");
    setAllowInsecureTls(profile.allowInsecureTls);
    setSyncConfig(Boolean(profile.syncConfig && profile.apiUrl));
    setDohUrl(profile.dohUrl);
    setDotUrl(profile.dotUrl);
    setUdpAddr(profile.udpAddr);
    setProbeResult(null);
    setProbeError(null);
    setApplyError(null);
    setApplying(false);
  }, [profile]);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (profile && !d.open) {
      closingProgrammaticallyRef.current = false;
      d.showModal();
    } else if (!profile && d.open) {
      closingProgrammaticallyRef.current = true;
      d.close();
    }
  }, [profile]);

  const cidValid = CLIENT_ID_RE.test(clientId.trim());

  const resolvedEndpoint = useMemo(() => {
    if (!profile) return "";
    if (protocol === "doh") return buildDohPreview(dohUrl, clientId);
    if (protocol === "dot") return dotUrl ?? "";
    return udpAddr ?? "";
  }, [profile, protocol, dohUrl, dotUrl, udpAddr, clientId]);

  const canApply = Boolean(profile && resolvedEndpoint && cidValid && !applying);
  const probeTarget = profile?.apiUrl || profile?.host || "";

  const handleCloseEvent = () => {
    if (closingProgrammaticallyRef.current) {
      closingProgrammaticallyRef.current = false;
      return;
    }
    if (profile) onClose();
  };

  const handleProbe = async () => {
    if (!profile || !probeTarget) {
      setProbeError(dict.homeImport.probeNoTarget);
      return;
    }
    setProbing(true);
    setProbeError(null);
    try {
      const res = await onProbe(probeTarget, profile.apiToken ?? "", allowInsecureTls);
      if (res) {
        setProbeResult(res);
        if (res.dnsAddresses.doh) setDohUrl(res.dnsAddresses.doh);
        if (res.dnsAddresses.dot) setDotUrl(res.dnsAddresses.dot);
        if (res.dnsAddresses.udp) {
          setUdpAddr(res.dnsAddresses.udp.replace(/^udp:\/\//i, ""));
        }
      } else {
        setProbeResult(null);
        setProbeError("无法连接到目标 AdGod Home");
      }
    } finally {
      setProbing(false);
    }
  };

  const handleConfirm = async () => {
    if (!profile || !canApply) return;
    setApplying(true);
    setApplyError(null);
    try {
      await onApply({
        name: probeResult?.name || profile.name,
        host: profile.host,
        apiUrl: probeResult?.endpointUrl || profile.apiUrl,
        protocol,
        dohUrl,
        dotUrl,
        udpAddr,
        clientId: clientId.trim(),
        allowInsecureTls: protocol === "udp" ? false : allowInsecureTls,
        apiToken: profile.apiToken,
        syncConfig: Boolean(syncConfig && (probeResult?.endpointUrl || profile.apiUrl)),
        version: probeResult?.version || profile.version,
      });
    } catch (e) {
      setApplyError(String(e));
      setApplying(false);
    }
  };

  const fallbackText = (() => {
    if (!profile?.protocolFallbackReason) return null;
    if (profile.requestedProtocol === "doq") {
      return dict.homeImport.fallbackDoqWarn.replace(
        "{proto}",
        profile.effectiveProtocol.toUpperCase()
      );
    }
    return dict.homeImport.fallbackUnavailableWarn
      .replace("{req}", profile.requestedProtocol.toUpperCase())
      .replace("{proto}", profile.effectiveProtocol.toUpperCase());
  })();

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="home-import-dialog-title"
      {...({ closedby: "any" } as Record<string, string>)}
      onClose={handleCloseEvent}
      style={{ maxWidth: 520, width: "92vw" }}
    >
      <div className="dialog-header">
        <h1 id="home-import-dialog-title" className="dialog-title">
          {dict.homeImport.dialogTitle}
        </h1>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
          <X size={16} />
        </button>
      </div>

      {profile && (
        <div className="dialog-body">
          <div
            className="card"
            style={{
              padding: "9px 12px",
              marginBottom: 12,
              background: "var(--warning-soft)",
              borderColor: "var(--warning)",
              fontSize: 12,
              lineHeight: 1.45,
            }}
          >
            <div className="inline-row" style={{ gap: 8, alignItems: "flex-start" }}>
              <AlertTriangle size={15} style={{ color: "var(--warning)", flexShrink: 0, marginTop: 2 }} />
              <span>{dict.homeImport.securityNotice}</span>
            </div>
          </div>

          <div className="card" style={{ padding: 12, marginBottom: 12 }}>
            <div className="inline-row" style={{ gap: 8, flexWrap: "wrap", marginBottom: 6 }}>
              <strong style={{ fontSize: 13.5 }}>{probeResult?.name || profile.name}</strong>
              <span className="badge badge-allowed">
                {profile.sourceFormat === "profileJson"
                  ? dict.homeImport.sourceProfileJson
                  : dict.homeImport.sourceDeepLink}
              </span>
              {(probeResult?.version || profile.version) && (
                <span className="badge badge-bypassed mono">
                  v{probeResult?.version || profile.version}
                </span>
              )}
              {allowInsecureTls && protocol !== "udp" && (
                <span className="badge badge-bypassed">{dict.homeImport.insecureTlsBadge}</span>
              )}
            </div>
            <div style={{ fontSize: 12, color: "var(--text-secondary)", display: "grid", gap: 3 }}>
              {profile.host && (
                <div>
                  {dict.homeImport.hostLabel}: <span className="mono">{profile.host}</span>
                </div>
              )}
              {(probeResult?.endpointUrl || profile.apiUrl) && (
                <div>
                  {dict.homeImport.apiLabel}:{" "}
                  <span className="mono">{probeResult?.endpointUrl || profile.apiUrl}</span>
                </div>
              )}
              <div>
                {dict.homeImport.tokenLabel}:{" "}
                <span className={`badge ${profile.hasToken ? "badge-allowed" : "badge-bypassed"}`}>
                  {profile.hasToken ? dict.homeImport.tokenPresent : dict.homeImport.tokenAbsent}
                </span>
              </div>
            </div>
          </div>

          {fallbackText && (
            <div
              style={{
                fontSize: 12,
                color: "var(--warning)",
                marginBottom: 10,
                display: "flex",
                alignItems: "center",
                gap: 6,
              }}
            >
              <AlertTriangle size={14} />
              <span>{fallbackText}</span>
            </div>
          )}

          <div className="form-group">
            <label className="form-label">{dict.homeImport.protocolLabel}</label>
            <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
              {(
                [
                  ["doh", "DoH", Boolean(dohUrl)],
                  ["dot", "DoT", Boolean(dotUrl)],
                  ["udp", "UDP", Boolean(udpAddr)],
                ] as Array<[DnsProtocol, string, boolean]>
              ).map(([p, label, available]) => (
                <button
                  key={p}
                  type="button"
                  disabled={!available}
                  className={`btn btn-sm${protocol === p ? " btn-primary" : ""}`}
                  onClick={() => setProtocol(p)}
                >
                  {label}
                </button>
              ))}
              <div className="spacer" />
              <button
                type="button"
                className="btn btn-sm"
                disabled={probing || !probeTarget}
                onClick={handleProbe}
              >
                <ShieldCheck size={13} />
                {probing ? dict.homeImport.probing : dict.homeImport.probeBtn}
              </button>
            </div>
            {probeResult && (
              <div
                className="inline-row"
                style={{ gap: 6, marginTop: 6, fontSize: 12, color: "var(--accent)" }}
              >
                <CheckCircle2 size={14} />
                <span>
                  {dict.homeImport.probeOnline}: {probeResult.name} v{probeResult.version}
                </span>
              </div>
            )}
            {probeError && (
              <div style={{ marginTop: 6, fontSize: 12, color: "var(--danger)" }}>
                {probeError}
              </div>
            )}
          </div>

          <div className="form-group">
            <label className="form-label">{dict.homeImport.endpointPreview}</label>
            <div
              className="input mono"
              style={{
                width: "100%",
                padding: "7px 10px",
                fontSize: 12,
                wordBreak: "break-all",
                background: "var(--bg-hover)",
              }}
            >
              {resolvedEndpoint || "—"}
            </div>
          </div>

          <div className="form-group">
            <label className="form-label">{dict.homeImport.clientIdLabel}</label>
            <input
              type="text"
              className="input mono"
              style={{ width: "100%" }}
              placeholder={dict.homeImport.clientIdPlaceholder}
              value={clientId}
              onChange={(e) => setClientId(e.target.value)}
            />
            {!cidValid && (
              <div style={{ marginTop: 4, fontSize: 11.5, color: "var(--danger)" }}>
                {dict.homeImport.clientIdInvalid}
              </div>
            )}
          </div>

          <div style={{ display: "grid", gap: 8 }}>
            {protocol !== "udp" && (
              <label className="inline-row" style={{ fontSize: 12.5, gap: 8, cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={allowInsecureTls}
                  onChange={(e) => setAllowInsecureTls(e.target.checked)}
                />
                <span>{dict.homeImport.insecureTlsLabel}</span>
              </label>
            )}

            <label
              className="inline-row"
              style={{
                fontSize: 12.5,
                gap: 8,
                cursor: profile.apiUrl || probeResult?.endpointUrl ? "pointer" : "not-allowed",
                opacity: profile.apiUrl || probeResult?.endpointUrl ? 1 : 0.6,
              }}
            >
              <input
                type="checkbox"
                disabled={!(profile.apiUrl || probeResult?.endpointUrl)}
                checked={syncConfig && Boolean(profile.apiUrl || probeResult?.endpointUrl)}
                onChange={(e) => setSyncConfig(e.target.checked)}
              />
              <span>
                {dict.homeImport.syncConfigLabel}{" "}
                {!(profile.apiUrl || probeResult?.endpointUrl) && (
                  <span style={{ color: "var(--text-muted)", fontSize: 11.5 }}>
                    {dict.homeImport.syncConfigNoApiHint}
                  </span>
                )}
              </span>
            </label>
          </div>

          {applyError && (
            <div style={{ marginTop: 10, fontSize: 12, color: "var(--danger)" }}>
              {applyError}
            </div>
          )}
        </div>
      )}

      <div className="dialog-footer">
        <button type="button" className="btn" onClick={onClose} disabled={applying}>
          {dict.homeImport.cancel}
        </button>
        <button
          type="button"
          className="btn btn-primary"
          disabled={!canApply}
          onClick={handleConfirm}
        >
          {applying ? dict.homeImport.applying : dict.homeImport.confirm}
        </button>
      </div>
    </dialog>
  );
}
