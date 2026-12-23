import { useEffect, useMemo, useRef, useState } from "react";
import { X } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import { useDialogLightDismiss } from "../utils/dialog";

interface RuleCreatorDialogProps {
  open: boolean;
  onClose: () => void;
  onCreate: (rule: string, comment?: string) => void;
  dict: Dict;
}

export function RuleCreatorDialog({
  open,
  onClose,
  onCreate,
  dict,
}: RuleCreatorDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(ref);

  const [action, setAction] = useState<"block" | "allow">("block");
  const [domain, setDomain] = useState("");
  const [path, setPath] = useState("");
  const [resourceType, setResourceType] = useState("all");
  const [thirdParty, setThirdParty] = useState(false);
  const [important, setImportant] = useState(false);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  const previewRule = useMemo(() => {
    const cleanDomain = domain.trim().replace(/^https?:\/\//, "").replace(/\/.*$/, "");
    const cleanPath = path.trim();
    const prefix = action === "allow" ? "@@" : "";
    let base = cleanDomain ? `${prefix}||${cleanDomain}` : prefix;
    if (cleanPath) {
      base += cleanPath.startsWith("/") ? cleanPath : `/${cleanPath}`;
    } else if (cleanDomain) {
      base += "^";
    }
    const opts: string[] = [];
    if (resourceType !== "all") opts.push(resourceType);
    if (thirdParty) opts.push("third-party");
    if (important) opts.push("important");
    return opts.length > 0 ? `${base}$${opts.join(",")}` : base;
  }, [action, domain, path, resourceType, thirdParty, important]);

  const handleSubmit = () => {
    if (!previewRule || previewRule === "@@") return;
    onCreate(previewRule, "Created via Rule Wizard");
    setDomain("");
    setPath("");
    onClose();
  };

  return (
    <dialog
      ref={ref}
      aria-labelledby="rule-creator-title"
      {...({ closedby: "any" } as Record<string, string>)}
      onClose={onClose}
    >
      <div className="dialog-header">
        <h1 id="rule-creator-title" className="dialog-title">
          {dict.adBlocker.ruleCreatorTitle}
        </h1>
        <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="dialog-body">
        <div className="grid-2">
          <div className="form-group">
            <label className="form-label">{dict.adBlocker.action}</label>
            <select
              className="select"
              style={{ width: "100%" }}
              value={action}
              onChange={(e) => setAction(e.target.value as "block" | "allow")}
            >
              <option value="block">{dict.adBlocker.blockAction}</option>
              <option value="allow">{dict.adBlocker.allowAction}</option>
            </select>
          </div>
          <div className="form-group">
            <label className="form-label">{dict.adBlocker.resourceType}</label>
            <select
              className="select"
              style={{ width: "100%" }}
              value={resourceType}
              onChange={(e) => setResourceType(e.target.value)}
            >
              <option value="all">All Types</option>
              <option value="script">Script (JS)</option>
              <option value="image">Image</option>
              <option value="stylesheet">Stylesheet (CSS)</option>
              <option value="xmlhttprequest">XHR / Fetch</option>
              <option value="subdocument">Iframe / Subdocument</option>
              <option value="document">Document</option>
              <option value="media">Media</option>
            </select>
          </div>
        </div>

        <div className="form-group">
          <label className="form-label">{dict.adBlocker.domain}</label>
          <input
            type="text"
            autoFocus
            className="input mono"
            style={{ width: "100%" }}
            placeholder="ads.example.com"
            value={domain}
            onChange={(e) => setDomain(e.target.value)}
          />
        </div>

        <div className="form-group">
          <label className="form-label">{dict.adBlocker.path}</label>
          <input
            type="text"
            className="input mono"
            style={{ width: "100%" }}
            placeholder="/banner/*"
            value={path}
            onChange={(e) => setPath(e.target.value)}
          />
        </div>

        <div className="inline-row" style={{ gap: 18, marginBottom: 14 }}>
          <label className="inline-row" style={{ fontSize: 12.5, cursor: "pointer" }}>
            <input
              type="checkbox"
              checked={thirdParty}
              onChange={(e) => setThirdParty(e.target.checked)}
            />
            {dict.adBlocker.thirdParty}
          </label>
          <label className="inline-row" style={{ fontSize: 12.5, cursor: "pointer" }}>
            <input
              type="checkbox"
              checked={important}
              onChange={(e) => setImportant(e.target.checked)}
            />
            {dict.adBlocker.important}
          </label>
        </div>

        <div className="form-group" style={{ marginBottom: 0 }}>
          <label className="form-label">{dict.adBlocker.preview}</label>
          <div
            className="mono selectable"
            style={{
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              background: "var(--bg-card-subtle)",
              border: "1px solid var(--border-strong)",
              color: action === "allow" ? "var(--accent)" : "var(--danger)",
              minHeight: 38,
            }}
          >
            {previewRule || "||example.com^"}
          </div>
        </div>
      </div>
      <div className="dialog-footer">
        <button type="button" className="btn" onClick={onClose}>
          {dict.stats.cancel}
        </button>
        <button
          type="button"
          className="btn btn-primary"
          disabled={!previewRule || previewRule === "@@"}
          onClick={handleSubmit}
        >
          {dict.adBlocker.add}
        </button>
      </div>
    </dialog>
  );
}
