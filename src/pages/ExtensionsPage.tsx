import { useEffect, useRef, useState } from "react";
import { Plus, Link2, Upload, Edit3, Trash2, X, Puzzle, ChevronLeft } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { UserScriptItem } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface ExtensionsPageProps {
  dict: Dict;
  extensions: UserScriptItem[];
  onToggle: (id: string, enabled: boolean) => void;
  onSave: (id: string | null, code: string, enabled: boolean) => Promise<void>;
  onInstallUrl: (url: string) => Promise<void>;
  onDelete: (id: string) => void;
  onBack?: () => void;
}

const DEFAULT_SCRIPT_TEMPLATE = `// ==UserScript==
// @name         My Custom Script
// @namespace    https://adgod.local/userscripts
// @version      1.0.0
// @description  Custom page enhancement script
// @match        *://*/*
// @run-at       document-end
// ==/UserScript==

(function() {
  'use strict';
  console.log('[AdGod] custom script active on', location.href);
})();
`;

export function ExtensionsPage({
  dict,
  extensions,
  onToggle,
  onSave,
  onInstallUrl,
  onDelete,
  onBack,
}: ExtensionsPageProps) {
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingCode, setEditingCode] = useState(DEFAULT_SCRIPT_TEMPLATE);
  const [editingEnabled, setEditingEnabled] = useState(true);

  const [urlOpen, setUrlOpen] = useState(false);
  const [scriptUrl, setScriptUrl] = useState("");

  const editorRef = useRef<HTMLDialogElement>(null);
  const urlRef = useRef<HTMLDialogElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  useDialogLightDismiss(editorRef);
  useDialogLightDismiss(urlRef);

  useEffect(() => {
    const d = editorRef.current;
    if (!d) return;
    if (editorOpen && !d.open) d.showModal();
    if (!editorOpen && d.open) d.close();
  }, [editorOpen]);

  useEffect(() => {
    const d = urlRef.current;
    if (!d) return;
    if (urlOpen && !d.open) d.showModal();
    if (!urlOpen && d.open) d.close();
  }, [urlOpen]);

  const openNew = () => {
    setEditingId(null);
    setEditingCode(DEFAULT_SCRIPT_TEMPLATE);
    setEditingEnabled(true);
    setEditorOpen(true);
  };

  const openEdit = (item: UserScriptItem) => {
    setEditingId(item.id);
    setEditingCode(item.code);
    setEditingEnabled(item.enabled);
    setEditorOpen(true);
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
          <h1 className="page-title">{dict.extensions.title}</h1>
          <p className="page-subtitle">{dict.extensions.subtitle}</p>
        </div>
        <div className="inline-row">
          <input
            ref={fileInputRef}
            type="file"
            accept=".js,.user.js"
            style={{ display: "none" }}
            onChange={async (e) => {
              const file = e.target.files?.[0];
              if (file) {
                const content = await file.text();
                await onSave(null, content, true);
              }
              e.target.value = "";
            }}
          />
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => fileInputRef.current?.click()}
          >
            <Upload size={14} />
            {dict.extensions.importFile}
          </button>
          <button type="button" className="btn btn-sm" onClick={() => setUrlOpen(true)}>
            <Link2 size={14} />
            {dict.extensions.installUrl}
          </button>
          <button type="button" className="btn btn-primary btn-sm" onClick={openNew}>
            <Plus size={14} />
            {dict.extensions.newScript}
          </button>
        </div>
      </div>

      {extensions.length === 0 ? (
        <div className="card empty-state">
          <Puzzle size={30} style={{ opacity: 0.4 }} />
          <p>暂无扩展脚本</p>
        </div>
      ) : (
        <div className="stack-sm">
          {extensions.map((ext) => (
            <div key={ext.id} className="card-row">
              <div style={{ minWidth: 0, flex: 1 }}>
                <div className="inline-row" style={{ gap: 8 }}>
                  <span className="row-title">{ext.name}</span>
                  <span className="badge badge-modified mono">v{ext.version}</span>
                  <span className="badge badge-dns">{ext.runAt}</span>
                </div>
                <div className="row-desc">{ext.description || ext.namespace}</div>
                <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                  {dict.extensions.matches}:{" "}
                  <span className="mono">{ext.matches.join(", ")}</span>
                </div>
              </div>

              <div className="inline-row" style={{ gap: 8 }}>
                <button type="button" className="icon-btn" title={dict.extensions.edit} onClick={() => openEdit(ext)}>
                  <Edit3 size={14} />
                </button>
                <button type="button" className="icon-btn" title={dict.extensions.delete} onClick={() => onDelete(ext.id)}>
                  <Trash2 size={14} />
                </button>
                <FluentToggle
                  checked={ext.enabled}
                  onChange={(v) => onToggle(ext.id, v)}
                  ariaLabel={ext.name}
                />
              </div>
            </div>
          ))}
        </div>
      )}

      <dialog
        ref={editorRef}
        className="dialog-wide"
        aria-labelledby="ext-editor-title"
        {...({ closedby: "none" } as Record<string, string>)}
        onClose={() => setEditorOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="ext-editor-title" className="dialog-title">
            {editingId ? dict.extensions.edit : dict.extensions.newScript}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setEditorOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <textarea
            rows={16}
            className="textarea"
            spellCheck={false}
            value={editingCode}
            onChange={(e) => setEditingCode(e.target.value)}
          />
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setEditorOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={async () => {
              await onSave(editingId, editingCode, editingEnabled);
              setEditorOpen(false);
            }}
          >
            {dict.extensions.save}
          </button>
        </div>
      </dialog>

      <dialog
        ref={urlRef}
        aria-labelledby="ext-url-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setUrlOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="ext-url-title" className="dialog-title">
            {dict.extensions.installUrl}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setUrlOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <div className="form-group" style={{ marginBottom: 0 }}>
            <label className="form-label">.user.js URL</label>
            <input
              type="url"
              autoFocus
              className="input mono"
              style={{ width: "100%" }}
              placeholder="https://example.com/script.user.js"
              value={scriptUrl}
              onChange={(e) => setScriptUrl(e.target.value)}
            />
          </div>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setUrlOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!scriptUrl.trim()}
            onClick={async () => {
              await onInstallUrl(scriptUrl.trim());
              setScriptUrl("");
              setUrlOpen(false);
            }}
          >
            {dict.adBlocker.add}
          </button>
        </div>
      </dialog>
    </div>
  );
}
