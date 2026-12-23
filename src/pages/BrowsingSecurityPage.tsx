import { useEffect, useState } from "react";
import { RefreshCw, ShieldAlert, ExternalLink, Trash2, ChevronLeft } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Dict } from "../i18n/zh-CN";
import type { BrowsingSecuritySettings, TempBypassEntry } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";

interface BrowsingSecurityPageProps {
  dict: Dict;
  security: BrowsingSecuritySettings;
  onUpdate: (next: BrowsingSecuritySettings) => void;
  onUpdateThreatList: () => Promise<void>;
  getTempBypasses: () => Promise<TempBypassEntry[]>;
  removeTempBypass: (domain: string) => Promise<TempBypassEntry[]>;
  onBack?: () => void;
}

export function BrowsingSecurityPage({
  dict,
  security,
  onUpdate,
  onUpdateThreatList,
  getTempBypasses,
  removeTempBypass,
  onBack,
}: BrowsingSecurityPageProps) {
  const [updating, setUpdating] = useState(false);
  const [bypasses, setBypasses] = useState<TempBypassEntry[]>([]);

  useEffect(() => {
    getTempBypasses().then(setBypasses).catch(() => {});
  }, [getTempBypasses]);

  const handleUpdate = async () => {
    setUpdating(true);
    try {
      await onUpdateThreatList();
    } finally {
      setUpdating(false);
    }
  };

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
          <h1 className="page-title">{dict.security.title}</h1>
          <p className="page-subtitle">{dict.security.subtitle}</p>
        </div>
        <FluentToggle
          checked={security.enabled}
          onChange={(v) => onUpdate({ ...security, enabled: v })}
          large
          ariaLabel={dict.security.master}
        />
      </div>

      <div className="grid-2" style={{ marginBottom: 16 }}>
        <div className="card">
          <div className="inline-row" style={{ marginBottom: 8 }}>
            <span
              className="metric-icon-box"
              style={{
                width: 36,
                height: 36,
                borderRadius: 10,
                background: "var(--danger-soft)",
                color: "var(--danger)",
              }}
            >
              <ShieldAlert size={19} />
            </span>
            <div>
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                {dict.security.threatCount}
              </div>
              <div className="mono" style={{ fontSize: 24, fontWeight: 600 }}>
                {security.threatCount.toLocaleString()}
              </div>
            </div>
            <div className="spacer" />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={updating}
              onClick={handleUpdate}
            >
              <RefreshCw size={14} />
              {dict.security.updateDb}
            </button>
          </div>
          <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
            Source: <span className="mono">{security.threatListUrl}</span>
          </div>
        </div>

        <div className="card">
          <div className="row-title" style={{ marginBottom: 4 }}>
            {dict.security.testTitle}
          </div>
          <div className="row-desc" style={{ marginBottom: 14 }}>
            {dict.security.testDesc}
          </div>
          <button
            type="button"
            className="btn btn-danger btn-sm"
            onClick={() => openUrl("http://test-malware.adgod.local/").catch(() => {})}
          >
            <ExternalLink size={14} />
            {dict.security.openTest}
          </button>
        </div>
      </div>

      <div className="section-heading">{dict.security.bypassesTitle}</div>
      <div className="card">
        {bypasses.length === 0 ? (
          <div style={{ color: "var(--text-muted)", fontSize: 13 }}>{dict.security.noBypasses}</div>
        ) : (
          <div className="stack-sm">
            {bypasses.map((b) => (
              <div key={b.domain} className="inline-row">
                <span className="mono" style={{ fontWeight: 600 }}>
                  {b.domain}
                </span>
                <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  expires {new Date(b.expiresAtMs).toLocaleTimeString()}
                </span>
                <div className="spacer" />
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const updated = await removeTempBypass(b.domain);
                    setBypasses(updated);
                  }}
                >
                  <Trash2 size={13} />
                  {dict.security.revoke}
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
