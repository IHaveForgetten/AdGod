import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Cloud,
  CloudUpload,
  Eye,
  EyeOff,
  Lock,
  PlugZap,
  RefreshCw,
  RotateCcw,
  Save,
  Trash2,
  Unlock,
  X,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import {
  formatBytes,
  type WebDavBackupEntry,
  type WebDavBackupResult,
  type WebDavDeleteResult,
  type WebDavRestoreResult,
  type WebDavSettings,
  type WebDavTestResult,
} from "../types/ipc";
import { FluentToggle } from "./FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface WebDavBackupCardProps {
  dict: Dict;
  webdav: WebDavSettings;
  onSave: (next: WebDavSettings) => Promise<boolean>;
  onTest: (draft: WebDavSettings) => Promise<WebDavTestResult | null>;
  onBackupNow: () => Promise<WebDavBackupResult | null>;
  onListBackups: () => Promise<WebDavBackupEntry[] | null>;
  onRestoreBackup: (
    fileName: string,
    decryptionPassword?: string
  ) => Promise<WebDavRestoreResult | null>;
  onDeleteBackup: (fileName: string) => Promise<WebDavDeleteResult | null>;
}

function sameConfig(a: WebDavSettings, b: WebDavSettings): boolean {
  return (
    a.enabled === b.enabled &&
    a.serverUrl === b.serverUrl &&
    a.username === b.username &&
    a.password === b.password &&
    a.remoteDir === b.remoteDir &&
    a.allowInsecureTls === b.allowInsecureTls &&
    a.encryptionPassword === b.encryptionPassword &&
    a.autoBackupEnabled === b.autoBackupEnabled &&
    a.autoBackupIntervalHours === b.autoBackupIntervalHours &&
    a.maxRemoteBackups === b.maxRemoteBackups
  );
}

export function WebDavBackupCard({
  dict,
  webdav,
  onSave,
  onTest,
  onBackupNow,
  onListBackups,
  onRestoreBackup,
  onDeleteBackup,
}: WebDavBackupCardProps) {
  const [draft, setDraft] = useState<WebDavSettings>(webdav);
  const [showDavPassword, setShowDavPassword] = useState(false);
  const [showEncPassword, setShowEncPassword] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [backingUp, setBackingUp] = useState(false);
  const [listing, setListing] = useState(false);
  const [hasLoadedList, setHasLoadedList] = useState(false);
  const [backups, setBackups] = useState<WebDavBackupEntry[]>([]);
  const [testBanner, setTestBanner] = useState<{ ok: boolean; text: string } | null>(null);
  const [listError, setListError] = useState<string | null>(null);

  // Restore confirmation dialog state
  const restoreDialogRef = useRef<HTMLDialogElement>(null);
  const restoreClosingRef = useRef(false);
  useDialogLightDismiss(restoreDialogRef);
  const [restoreTarget, setRestoreTarget] = useState<WebDavBackupEntry | null>(null);
  const [decryptPassword, setDecryptPassword] = useState("");
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [forcePasswordPrompt, setForcePasswordPrompt] = useState(false);

  // Delete confirmation dialog state
  const deleteDialogRef = useRef<HTMLDialogElement>(null);
  const deleteClosingRef = useRef(false);
  useDialogLightDismiss(deleteDialogRef);
  const [deleteTarget, setDeleteTarget] = useState<WebDavBackupEntry | null>(null);
  const [deleting, setDeleting] = useState(false);

  // Sync draft only when user doesn't have unsaved edits (and always sync telemetry fields)
  const draftRef = useRef<WebDavSettings>(webdav);
  const justSavedRef = useRef(false);
  useEffect(() => {
    setDraft((prev) => {
      if (justSavedRef.current || sameConfig(prev, draftRef.current)) {
        justSavedRef.current = false;
        return webdav;
      }
      return {
        ...prev,
        lastBackupAt: webdav.lastBackupAt,
        lastBackupStatus: webdav.lastBackupStatus,
        lastBackupError: webdav.lastBackupError,
      };
    });
    draftRef.current = webdav;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    webdav.enabled,
    webdav.serverUrl,
    webdav.username,
    webdav.password,
    webdav.remoteDir,
    webdav.allowInsecureTls,
    webdav.encryptionPassword,
    webdav.autoBackupEnabled,
    webdav.autoBackupIntervalHours,
    webdav.maxRemoteBackups,
    webdav.lastBackupAt,
    webdav.lastBackupStatus,
    webdav.lastBackupError,
  ]);

  const isDirty = !sameConfig(draft, webdav);

  useEffect(() => {
    const d = restoreDialogRef.current;
    if (!d) return;
    if (restoreTarget && !d.open) {
      restoreClosingRef.current = false;
      d.returnValue = "";
      d.showModal();
    } else if (!restoreTarget && d.open) {
      restoreClosingRef.current = true;
      d.close();
    }
  }, [restoreTarget]);

  useEffect(() => {
    const d = deleteDialogRef.current;
    if (!d) return;
    if (deleteTarget && !d.open) {
      deleteClosingRef.current = false;
      d.returnValue = "";
      d.showModal();
    } else if (!deleteTarget && d.open) {
      deleteClosingRef.current = true;
      d.close();
    }
  }, [deleteTarget]);

  const patch = (partial: Partial<WebDavSettings>) => {
    setDraft((prev) => ({ ...prev, ...partial }));
  };

  const handleSave = async (): Promise<boolean> => {
    setSaving(true);
    setTestBanner(null);
    try {
      justSavedRef.current = true;
      const ok = await onSave({
        ...draft,
        autoBackupIntervalHours: Math.max(0, Math.min(8760, Math.round(Number(draft.autoBackupIntervalHours) || 0))),
        maxRemoteBackups: Math.max(0, Math.min(100, Math.round(Number(draft.maxRemoteBackups) || 0))),
      });
      if (!ok) {
        justSavedRef.current = false;
      }
      return ok;
    } finally {
      setSaving(false);
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestBanner(null);
    try {
      const res = await onTest(draft);
      if (res) {
        setTestBanner({ ok: res.ok, text: res.message });
      }
    } catch (e) {
      setTestBanner({ ok: false, text: String(e) });
    } finally {
      setTesting(false);
    }
  };

  const handleRefreshList = async () => {
    setListing(true);
    setListError(null);
    try {
      if (isDirty) {
        const saved = await handleSave();
        if (!saved) return;
      }
      const list = await onListBackups();
      if (list) {
        setBackups(list);
        setHasLoadedList(true);
      }
    } catch (e) {
      setListError(String(e));
    } finally {
      setListing(false);
    }
  };

  const handleBackupNow = async () => {
    setBackingUp(true);
    setListError(null);
    try {
      if (isDirty) {
        const saved = await handleSave();
        if (!saved) return;
      }
      const res = await onBackupNow();
      if (res) {
        const list = await onListBackups();
        if (list) {
          setBackups(list);
          setHasLoadedList(true);
        }
      }
    } finally {
      setBackingUp(false);
    }
  };

  const openRestoreDialog = (entry: WebDavBackupEntry) => {
    setRestoreTarget(entry);
    setDecryptPassword("");
    setRestoreError(null);
    setForcePasswordPrompt(false);
  };

  const closeRestoreDialog = () => {
    setRestoreTarget(null);
    setDecryptPassword("");
    setRestoreError(null);
    setRestoring(false);
    setForcePasswordPrompt(false);
  };

  const handleConfirmRestore = async () => {
    if (!restoreTarget) return;
    const savedEncEmpty = !webdav.encryptionPassword && !draft.encryptionPassword;
    const needsPwd = restoreTarget.encrypted && (savedEncEmpty || forcePasswordPrompt);
    if (needsPwd && !decryptPassword) {
      setRestoreError(dict.webdav.restorePasswordRequired);
      return;
    }
    setRestoring(true);
    setRestoreError(null);
    try {
      const res = await onRestoreBackup(
        restoreTarget.fileName,
        decryptPassword ? decryptPassword : undefined
      );
      if (res) {
        closeRestoreDialog();
      }
    } catch (e) {
      const msg = String(e);
      if (msg.includes("ENCRYPTED_PASSWORD_REQUIRED")) {
        setForcePasswordPrompt(true);
        setRestoreError(dict.webdav.restorePasswordRequired);
      } else {
        setRestoreError(msg);
      }
    } finally {
      setRestoring(false);
    }
  };

  const closeDeleteDialog = () => {
    setDeleteTarget(null);
    setDeleting(false);
  };

  const handleConfirmDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      const res = await onDeleteBackup(deleteTarget.fileName);
      if (res?.deleted) {
        setBackups((prev) => prev.filter((item) => item.fileName !== res.fileName));
        closeDeleteDialog();
      }
    } finally {
      setDeleting(false);
    }
  };

  const sourceBadge = (sourceApp: string) => {
    if (sourceApp === "desktop") {
      return <span className="badge badge-allowed">{dict.webdav.sourceDesktop}</span>;
    }
    if (sourceApp === "android") {
      return <span className="badge badge-modified">{dict.webdav.sourceAndroid}</span>;
    }
    if (sourceApp === "home") {
      return <span className="badge badge-dns">{dict.webdav.sourceHome}</span>;
    }
    return <span className="badge badge-bypassed">{sourceApp}</span>;
  };

  const formatTimestamp = (iso: string | null) => {
    if (!iso) return "—";
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString();
  };

  const showPasswordInputInRestore = Boolean(
    restoreTarget?.encrypted && (!webdav.encryptionPassword || forcePasswordPrompt)
  );

  return (
    <div className="card">
      <div className="inline-row" style={{ marginBottom: 12, gap: 12 }}>
        <span
          className="metric-icon-box"
          style={{
            width: 38,
            height: 38,
            borderRadius: 10,
            background: webdav.enabled ? "var(--accent-soft)" : "var(--bg-card-hover)",
            color: webdav.enabled ? "var(--accent)" : "var(--text-muted)",
            flexShrink: 0,
          }}
        >
          <Cloud size={19} />
        </span>
        <div style={{ flex: 1, minWidth: 0 }}>
          <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
            <span className="row-title">{dict.webdav.title}</span>
            {isDirty && <span className="badge badge-threat">{dict.webdav.unsavedHint}</span>}
          </div>
          <div className="row-desc">{dict.webdav.desc}</div>
        </div>
        <FluentToggle
          checked={draft.enabled}
          onChange={(v) => patch({ enabled: v })}
          ariaLabel={dict.webdav.enableLabel}
        />
      </div>

      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))",
          gap: 10,
          marginBottom: 10,
        }}
      >
        <div>
          <label className="form-label" htmlFor="webdav-server-url">
            {dict.webdav.serverUrlLabel}
          </label>
          <input
            id="webdav-server-url"
            type="url"
            className="input mono"
            style={{ width: "100%" }}
            placeholder={dict.webdav.serverUrlPlaceholder}
            value={draft.serverUrl}
            onChange={(e) => patch({ serverUrl: e.target.value })}
          />
        </div>

        <div>
          <label className="form-label" htmlFor="webdav-remote-dir">
            {dict.webdav.remoteDirLabel}
          </label>
          <input
            id="webdav-remote-dir"
            type="text"
            className="input mono"
            style={{ width: "100%" }}
            placeholder={dict.webdav.remoteDirPlaceholder}
            value={draft.remoteDir}
            onChange={(e) => patch({ remoteDir: e.target.value })}
          />
        </div>

        <div>
          <label className="form-label" htmlFor="webdav-username">
            {dict.webdav.usernameLabel}
          </label>
          <input
            id="webdav-username"
            type="text"
            className="input"
            style={{ width: "100%" }}
            autoComplete="username"
            placeholder={dict.webdav.usernamePlaceholder}
            value={draft.username}
            onChange={(e) => patch({ username: e.target.value })}
          />
        </div>

        <div>
          <label className="form-label" htmlFor="webdav-password">
            {dict.webdav.passwordLabel}
          </label>
          <div className="inline-row" style={{ gap: 6 }}>
            <input
              id="webdav-password"
              type={showDavPassword ? "text" : "password"}
              className="input"
              style={{ flex: 1, minWidth: 0 }}
              autoComplete="new-password"
              placeholder={dict.webdav.passwordPlaceholder}
              value={draft.password}
              onChange={(e) => patch({ password: e.target.value })}
            />
            <button
              type="button"
              className="icon-btn"
              onClick={() => setShowDavPassword((s) => !s)}
              aria-label={showDavPassword ? dict.webdav.hidePassword : dict.webdav.revealPassword}
              title={showDavPassword ? dict.webdav.hidePassword : dict.webdav.revealPassword}
            >
              {showDavPassword ? <EyeOff size={15} /> : <Eye size={15} />}
            </button>
          </div>
        </div>
      </div>

      <div style={{ marginBottom: 12 }}>
        <label className="form-label" htmlFor="webdav-enc-password">
          {dict.webdav.encPasswordLabel}
        </label>
        <div className="inline-row" style={{ gap: 6 }}>
          <input
            id="webdav-enc-password"
            type={showEncPassword ? "text" : "password"}
            className="input"
            style={{ flex: 1, minWidth: 0 }}
            autoComplete="new-password"
            placeholder={dict.webdav.encPasswordPlaceholder}
            value={draft.encryptionPassword}
            onChange={(e) => patch({ encryptionPassword: e.target.value })}
          />
          <button
            type="button"
            className="icon-btn"
            onClick={() => setShowEncPassword((s) => !s)}
            aria-label={showEncPassword ? dict.webdav.hidePassword : dict.webdav.revealPassword}
            title={showEncPassword ? dict.webdav.hidePassword : dict.webdav.revealPassword}
          >
            {showEncPassword ? <EyeOff size={15} /> : <Eye size={15} />}
          </button>
        </div>
        <div className="row-desc" style={{ marginTop: 4 }}>
          {dict.webdav.encPasswordHint}
        </div>
      </div>

      <div
        className="stack-sm"
        style={{
          paddingTop: 10,
          paddingBottom: 10,
          borderTop: "1px solid var(--border)",
          borderBottom: "1px solid var(--border)",
          marginBottom: 12,
        }}
      >
        <div className="inline-row" style={{ justifyContent: "space-between", gap: 12 }}>
          <div>
            <div className="row-title" style={{ fontSize: 13 }}>
              {dict.webdav.allowInsecureTlsLabel}
            </div>
            <div className="row-desc">{dict.webdav.allowInsecureTlsDesc}</div>
          </div>
          <FluentToggle
            checked={draft.allowInsecureTls}
            onChange={(v) => patch({ allowInsecureTls: v })}
            ariaLabel={dict.webdav.allowInsecureTlsLabel}
          />
        </div>

        <div className="inline-row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
          <div style={{ flex: 1, minWidth: 200 }}>
            <div className="row-title" style={{ fontSize: 13 }}>
              {dict.webdav.autoBackupLabel}
            </div>
            <div className="row-desc">{dict.webdav.autoBackupDesc}</div>
          </div>
          <div className="inline-row" style={{ gap: 10, flexWrap: "wrap" }}>
            <label className="inline-row" style={{ gap: 6, fontSize: 12, color: "var(--text-secondary)" }}>
              <span>{dict.webdav.intervalLabel}</span>
              <input
                type="number"
                className="input mono"
                min={1}
                max={8760}
                style={{ width: 72, padding: "4px 8px" }}
                value={draft.autoBackupIntervalHours}
                onChange={(e) =>
                  patch({ autoBackupIntervalHours: Math.max(0, Number(e.target.value) || 0) })
                }
              />
            </label>
            <label className="inline-row" style={{ gap: 6, fontSize: 12, color: "var(--text-secondary)" }}>
              <span>{dict.webdav.maxBackupsLabel}</span>
              <input
                type="number"
                className="input mono"
                min={0}
                max={100}
                style={{ width: 68, padding: "4px 8px" }}
                value={draft.maxRemoteBackups}
                onChange={(e) =>
                  patch({ maxRemoteBackups: Math.max(0, Math.min(100, Number(e.target.value) || 0)) })
                }
              />
            </label>
            <FluentToggle
              checked={draft.autoBackupEnabled}
              onChange={(v) => patch({ autoBackupEnabled: v })}
              ariaLabel={dict.webdav.autoBackupLabel}
            />
          </div>
        </div>
      </div>

      <div
        className="inline-row"
        style={{ gap: 8, flexWrap: "wrap", justifyContent: "space-between", marginBottom: 10 }}
      >
        <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
          <button
            type="button"
            className="btn btn-sm btn-primary"
            disabled={saving}
            onClick={handleSave}
          >
            <Save size={13} />
            {saving ? dict.webdav.saving : dict.webdav.saveBtn}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={testing || !draft.serverUrl.trim()}
            onClick={handleTest}
          >
            <PlugZap size={13} className={testing ? "spin" : undefined} />
            {testing ? dict.webdav.testing : dict.webdav.testBtn}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={backingUp || !draft.serverUrl.trim()}
            onClick={handleBackupNow}
          >
            <CloudUpload size={13} className={backingUp ? "spin" : undefined} />
            {backingUp ? dict.webdav.backingUp : dict.webdav.backupNowBtn}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={listing || !draft.serverUrl.trim()}
            onClick={handleRefreshList}
          >
            <RefreshCw size={13} className={listing ? "spin" : undefined} />
            {listing ? dict.webdav.refreshing : dict.webdav.refreshListBtn}
          </button>
        </div>
      </div>

      <div
        className="inline-row"
        style={{
          gap: 8,
          flexWrap: "wrap",
          fontSize: 12,
          color: "var(--text-secondary)",
          marginBottom: testBanner || webdav.lastBackupError || listError ? 8 : 12,
        }}
      >
        <span>{dict.webdav.lastBackupLabel}:</span>
        {webdav.lastBackupStatus === "ok" ? (
          <span className="badge badge-allowed">
            <CheckCircle2 size={11} />
            {dict.webdav.statusOk}
          </span>
        ) : webdav.lastBackupStatus === "error" ? (
          <span className="badge badge-blocked">
            <AlertTriangle size={11} />
            {dict.webdav.statusError}
          </span>
        ) : (
          <span className="badge badge-bypassed">{dict.webdav.neverBackedUp}</span>
        )}
        {webdav.lastBackupAt && <span className="mono">{formatTimestamp(webdav.lastBackupAt)}</span>}
      </div>

      {webdav.lastBackupError && (
        <div
          style={{
            fontSize: 12,
            color: webdav.lastBackupStatus === "ok" ? "var(--warning)" : "var(--danger)",
            marginBottom: 8,
            wordBreak: "break-word",
          }}
        >
          {webdav.lastBackupError}
        </div>
      )}

      {testBanner && (
        <div
          className={`callout ${testBanner.ok ? "info" : "danger"}`}
          style={{
            padding: "8px 12px",
            marginBottom: 10,
            fontSize: 12,
            borderColor: testBanner.ok ? "var(--accent-border)" : undefined,
            background: testBanner.ok ? "var(--accent-soft)" : undefined,
            color: testBanner.ok ? "var(--accent)" : "var(--danger)",
          }}
        >
          <span className="inline-row" style={{ gap: 6 }}>
            {testBanner.ok ? <CheckCircle2 size={14} /> : <AlertTriangle size={14} />}
            <span>{testBanner.text}</span>
          </span>
        </div>
      )}

      {listError && (
        <div style={{ fontSize: 12, color: "var(--danger)", marginBottom: 8 }}>{listError}</div>
      )}

      <div style={{ paddingTop: 10, borderTop: "1px solid var(--border)" }}>
        <div className="inline-row" style={{ marginBottom: 8, justifyContent: "space-between" }}>
          <span className="row-title" style={{ fontSize: 13 }}>
            {dict.webdav.cloudListTitle}
            {hasLoadedList ? ` (${backups.length})` : ""}
          </span>
        </div>

        {!hasLoadedList ? (
          <div style={{ fontSize: 12, color: "var(--text-muted)", padding: "8px 0" }}>
            {dict.webdav.cloudListLoadHint}
          </div>
        ) : backups.length === 0 ? (
          <div style={{ fontSize: 12, color: "var(--text-muted)", padding: "8px 0" }}>
            {dict.webdav.cloudListEmpty}
          </div>
        ) : (
          <div className="table-scroll" style={{ maxHeight: 280 }}>
            <table className="data-table">
              <thead>
                <tr>
                  <th>{dict.webdav.colFileName}</th>
                  <th>{dict.webdav.colSource}</th>
                  <th>{dict.webdav.colSecurity}</th>
                  <th>{dict.webdav.colSize}</th>
                  <th>{dict.webdav.colTime}</th>
                  <th style={{ textAlign: "right" }}>{dict.webdav.colActions}</th>
                </tr>
              </thead>
              <tbody>
                {backups.map((entry) => (
                  <tr key={entry.fileName} style={{ cursor: "default" }}>
                    <td className="mono truncate" title={entry.fileName} style={{ maxWidth: 240 }}>
                      {entry.fileName}
                    </td>
                    <td>{sourceBadge(entry.sourceApp)}</td>
                    <td>
                      {entry.encrypted ? (
                        <span className="badge badge-allowed">
                          <Lock size={11} />
                          {dict.webdav.encryptedBadge}
                        </span>
                      ) : (
                        <span className="badge badge-bypassed">
                          <Unlock size={11} />
                          {dict.webdav.plainBadge}
                        </span>
                      )}
                    </td>
                    <td className="mono">{formatBytes(entry.sizeBytes)}</td>
                    <td style={{ fontSize: 11.5, color: "var(--text-secondary)", whiteSpace: "nowrap" }}>
                      {entry.lastModified ? formatTimestamp(entry.lastModified) : "—"}
                    </td>
                    <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                      <div className="inline-row" style={{ gap: 6, justifyContent: "flex-end" }}>
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => openRestoreDialog(entry)}
                        >
                          <RotateCcw size={12} />
                          {dict.webdav.restoreBtn}
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          onClick={() => setDeleteTarget(entry)}
                        >
                          <Trash2 size={12} />
                          {dict.webdav.deleteBtn}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Restore Confirmation Native Modal Dialog */}
      <dialog
        ref={restoreDialogRef}
        aria-labelledby="webdav-restore-dialog-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => {
          const d = restoreDialogRef.current;
          if (d) d.returnValue = "";
          if (restoreClosingRef.current) {
            restoreClosingRef.current = false;
            return;
          }
          if (restoreTarget) closeRestoreDialog();
        }}
        style={{ maxWidth: 500, width: "92vw" }}
      >
        <div className="dialog-header">
          <h1 id="webdav-restore-dialog-title" className="dialog-title">
            {dict.webdav.restoreDialogTitle}
          </h1>
          <button
            type="button"
            className="icon-btn"
            onClick={closeRestoreDialog}
            aria-label={dict.webdav.closeLabel}
          >
            <X size={16} />
          </button>
        </div>

        {restoreTarget && (
          <div className="dialog-body">
            <div className="card" style={{ padding: 12, marginBottom: 12 }}>
              <div className="mono selectable" style={{ fontSize: 12.5, wordBreak: "break-all", marginBottom: 6 }}>
                {restoreTarget.fileName}
              </div>
              <div className="inline-row" style={{ gap: 8, flexWrap: "wrap" }}>
                {sourceBadge(restoreTarget.sourceApp)}
                {restoreTarget.encrypted ? (
                  <span className="badge badge-allowed">
                    <Lock size={11} />
                    {dict.webdav.encryptedBadge}
                  </span>
                ) : (
                  <span className="badge badge-bypassed">{dict.webdav.plainBadge}</span>
                )}
                <span className="mono" style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                  {formatBytes(restoreTarget.sizeBytes)}
                </span>
              </div>
            </div>

            <div
              className="card"
              style={{
                padding: "9px 12px",
                marginBottom: 12,
                background: "var(--accent-soft)",
                borderColor: "var(--accent-border)",
                fontSize: 12,
                lineHeight: 1.45,
              }}
            >
              {dict.webdav.restoreIsolationNote}
            </div>

            {restoreTarget.sourceApp !== "desktop" && (
              <div style={{ fontSize: 12, color: "var(--text-secondary)", marginBottom: 12 }}>
                {dict.webdav.restoreCrossEndNote}
              </div>
            )}

            {restoreTarget.encrypted && (
              <div className="form-group" style={{ marginBottom: 0 }}>
                <label className="form-label" htmlFor="webdav-restore-pwd">
                  {dict.webdav.restoreDecryptLabel}
                </label>
                <input
                  id="webdav-restore-pwd"
                  type="password"
                  className="input"
                  style={{ width: "100%" }}
                  autoComplete="off"
                  autoFocus={showPasswordInputInRestore}
                  placeholder={
                    showPasswordInputInRestore
                      ? dict.webdav.restoreDecryptPlaceholderRequired
                      : dict.webdav.restoreDecryptPlaceholderOptional
                  }
                  value={decryptPassword}
                  onChange={(e) => {
                    setDecryptPassword(e.target.value);
                    if (restoreError) setRestoreError(null);
                  }}
                />
              </div>
            )}

            {restoreError && (
              <div style={{ marginTop: 10, fontSize: 12, color: "var(--danger)" }}>
                {restoreError}
              </div>
            )}
          </div>
        )}

        <div className="dialog-footer">
          <button
            type="button"
            className="btn"
            autoFocus={!showPasswordInputInRestore}
            disabled={restoring}
            onClick={closeRestoreDialog}
          >
            {dict.webdav.cancelBtn}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={restoring}
            onClick={handleConfirmRestore}
          >
            <RotateCcw size={13} className={restoring ? "spin" : undefined} />
            {restoring ? dict.webdav.restoring : dict.webdav.restoreConfirmBtn}
          </button>
        </div>
      </dialog>

      {/* Delete Confirmation Native Modal Dialog */}
      <dialog
        ref={deleteDialogRef}
        aria-labelledby="webdav-delete-dialog-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => {
          const d = deleteDialogRef.current;
          if (d) d.returnValue = "";
          if (deleteClosingRef.current) {
            deleteClosingRef.current = false;
            return;
          }
          if (deleteTarget) closeDeleteDialog();
        }}
        style={{ maxWidth: 460, width: "92vw" }}
      >
        <div className="dialog-header">
          <h1 id="webdav-delete-dialog-title" className="dialog-title">
            {dict.webdav.deleteDialogTitle}
          </h1>
          <button
            type="button"
            className="icon-btn"
            onClick={closeDeleteDialog}
            aria-label={dict.webdav.closeLabel}
          >
            <X size={16} />
          </button>
        </div>

        {deleteTarget && (
          <div className="dialog-body">
            <div className="inline-row" style={{ gap: 8, alignItems: "flex-start", marginBottom: 10 }}>
              <AlertTriangle size={16} style={{ color: "var(--danger)", flexShrink: 0, marginTop: 2 }} />
              <span style={{ fontSize: 13 }}>{dict.webdav.deleteDialogWarn}</span>
            </div>
            <div className="card mono selectable" style={{ padding: 10, fontSize: 12, wordBreak: "break-all" }}>
              {deleteTarget.fileName}
            </div>
          </div>
        )}

        <div className="dialog-footer">
          <button
            type="button"
            className="btn"
            autoFocus
            disabled={deleting}
            onClick={closeDeleteDialog}
          >
            {dict.webdav.cancelBtn}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            disabled={deleting}
            onClick={handleConfirmDelete}
          >
            <Trash2 size={13} />
            {deleting ? dict.webdav.deleting : dict.webdav.deleteConfirmBtn}
          </button>
        </div>
      </dialog>
    </div>
  );
}
