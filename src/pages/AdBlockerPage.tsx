import { useRef, useState, useEffect } from "react";
import { RefreshCw, Plus, Wand2, Trash2, X, ChevronLeft } from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type {
  AdBlockerSettings,
  FilterCategory,
  UserRuleEntry,
} from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { RuleCreatorDialog } from "../components/RuleCreatorDialog";
import { useDialogLightDismiss } from "../utils/dialog";

interface AdBlockerPageProps {
  dict: Dict;
  adBlocker: AdBlockerSettings;
  autoUpdateHours: number;
  onSetEnabled: (enabled: boolean) => void;
  onToggleSub: (id: string, enabled: boolean) => void;
  onAddSub: (name: string, url: string, category: FilterCategory) => Promise<void>;
  onRemoveSub: (id: string) => void;
  onUpdateAll: () => Promise<void>;
  onUpdateSingle: (id: string) => Promise<void>;
  onSaveUserRules: (rules: UserRuleEntry[]) => Promise<void>;
  onQuickRule: (rule: string, comment?: string) => void;
  onSaveAllowlist: (list: string[], inverted: boolean) => Promise<void>;
  onBack?: () => void;
}

type AdTab = "subscriptions" | "userRules" | "allowlist";

export function AdBlockerPage({
  dict,
  adBlocker,
  autoUpdateHours,
  onSetEnabled,
  onToggleSub,
  onAddSub,
  onRemoveSub,
  onUpdateAll,
  onUpdateSingle,
  onSaveUserRules,
  onQuickRule,
  onSaveAllowlist,
  onBack,
}: AdBlockerPageProps) {
  const [tab, setTab] = useState<AdTab>("subscriptions");
  const [updating, setUpdating] = useState(false);
  const [wizardOpen, setWizardOpen] = useState(false);
  const [addSubOpen, setAddSubOpen] = useState(false);
  const [subName, setSubName] = useState("");
  const [subUrl, setSubUrl] = useState("");
  const [subCat, setSubCat] = useState<FilterCategory>("custom");

  const [newRule, setNewRule] = useState("");
  const [bulkMode, setBulkMode] = useState(false);
  const [bulkText, setBulkText] = useState("");

  const [newAllow, setNewAllow] = useState("");

  const subDialogRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(subDialogRef);

  useEffect(() => {
    const d = subDialogRef.current;
    if (!d) return;
    if (addSubOpen && !d.open) d.showModal();
    if (!addSubOpen && d.open) d.close();
  }, [addSubOpen]);

  const handleUpdateAll = async () => {
    setUpdating(true);
    try {
      await onUpdateAll();
    } finally {
      setUpdating(false);
    }
  };

  const handleEnterBulk = () => {
    if (!bulkMode) {
      setBulkText(adBlocker.userRules.map((r) => (r.enabled ? r.rule : `! [disabled] ${r.rule}`)).join("\n"));
    }
    setBulkMode(!bulkMode);
  };

  const handleSaveBulk = async () => {
    const parsed: UserRuleEntry[] = bulkText
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .map((line, i) => {
        if (line.startsWith("! [disabled] ")) {
          return {
            id: `bulk-${Date.now()}-${i}`,
            rule: line.replace("! [disabled] ", ""),
            enabled: false,
            comment: null,
          };
        }
        return {
          id: `bulk-${Date.now()}-${i}`,
          rule: line,
          enabled: true,
          comment: null,
        };
      });
    await onSaveUserRules(parsed);
    setBulkMode(false);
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
          <h1 className="page-title">{dict.adBlocker.title}</h1>
          <p className="page-subtitle">{dict.adBlocker.subtitle}</p>
        </div>
        <div className="inline-row">
          <FluentToggle
            checked={adBlocker.enabled}
            onChange={onSetEnabled}
            large
            ariaLabel={dict.adBlocker.title}
          />
        </div>
      </div>

      <div className="tablist" role="tablist">
        {(["subscriptions", "userRules", "allowlist"] as AdTab[]).map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={tab === t}
            className="tab-btn"
            onClick={() => setTab(t)}
          >
            {dict.adBlocker.tabs[t]}
          </button>
        ))}
      </div>

      {tab === "subscriptions" && (
        <div role="tabpanel">
          <div className="inline-row" style={{ marginBottom: 12 }}>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={updating}
              onClick={handleUpdateAll}
            >
              <RefreshCw size={14} className={updating ? "spin" : undefined} />
              {updating ? dict.adBlocker.updating : dict.adBlocker.updateAll}
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => setAddSubOpen(true)}
            >
              <Plus size={14} />
              {dict.adBlocker.addSubscription}
            </button>
            <div className="spacer" />
            <span className="badge badge-allowed" style={{ fontSize: 11.5 }}>
              {autoUpdateHours > 0
                ? dict.adBlocker.autoUpdateBadge.replace("{h}", String(autoUpdateHours))
                : dict.adBlocker.autoUpdateOff}
            </span>
          </div>

          <div className="stack-sm">
            {adBlocker.subscriptions.map((sub) => (
              <div key={sub.id} className="card-row">
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="inline-row" style={{ gap: 8 }}>
                    <span className="row-title">{sub.name}</span>
                    <span className="badge badge-allowed">{sub.category}</span>
                    {sub.builtin && <span className="badge badge-modified">Built-in</span>}
                  </div>
                  <div className="row-desc">{sub.description}</div>
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                    <span className="mono">
                      {sub.ruleCount.toLocaleString()} {dict.adBlocker.rulesCount}
                    </span>
                    {" · "}
                    {sub.lastUpdated
                      ? `${dict.adBlocker.updatedAt}: ${sub.lastUpdated === "内置" ? "内置离线规则" : new Date(sub.lastUpdated).toLocaleString()}`
                      : dict.adBlocker.neverUpdated}
                    {sub.lastError && (
                      <span style={{ color: "var(--danger)", marginLeft: 8 }}>{sub.lastError}</span>
                    )}
                  </div>
                </div>

                <div className="inline-row" style={{ gap: 10 }}>
                  {!sub.builtin && (
                    <button
                      type="button"
                      className="icon-btn"
                      title="Refresh"
                      onClick={() => onUpdateSingle(sub.id)}
                    >
                      <RefreshCw size={14} />
                    </button>
                  )}
                  {!sub.builtin && (
                    <button
                      type="button"
                      className="icon-btn"
                      title="Remove"
                      onClick={() => onRemoveSub(sub.id)}
                    >
                      <Trash2 size={14} />
                    </button>
                  )}
                  <FluentToggle
                    checked={sub.enabled}
                    onChange={(v) => onToggleSub(sub.id, v)}
                    ariaLabel={sub.name}
                  />
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "userRules" && (
        <div role="tabpanel">
          <div className="inline-row" style={{ marginBottom: 12 }}>
            <input
              type="text"
              className="input mono"
              style={{ flex: 1 }}
              placeholder={dict.adBlocker.addRulePlaceholder}
              value={newRule}
              onChange={(e) => setNewRule(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && newRule.trim()) {
                  onQuickRule(newRule.trim());
                  setNewRule("");
                }
              }}
            />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => {
                if (newRule.trim()) {
                  onQuickRule(newRule.trim());
                  setNewRule("");
                }
              }}
            >
              <Plus size={14} />
              {dict.adBlocker.add}
            </button>
            <button type="button" className="btn btn-sm" onClick={() => setWizardOpen(true)}>
              <Wand2 size={14} />
              {dict.adBlocker.createRule}
            </button>
            <button type="button" className="btn btn-sm" onClick={handleEnterBulk}>
              {dict.adBlocker.bulkEdit}
            </button>
          </div>

          {bulkMode ? (
            <div className="card">
              <textarea
                rows={12}
                className="textarea"
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
              />
              <div className="inline-row" style={{ justifyContent: "flex-end", marginTop: 10 }}>
                <button type="button" className="btn btn-sm" onClick={() => setBulkMode(false)}>
                  {dict.stats.cancel}
                </button>
                <button type="button" className="btn btn-primary btn-sm" onClick={handleSaveBulk}>
                  {dict.adBlocker.save}
                </button>
              </div>
            </div>
          ) : adBlocker.userRules.length === 0 ? (
            <div className="card empty-state">
              <p>暂无自定义用户规则，可点击“可视化建规”或上方输入框添加。</p>
            </div>
          ) : (
            <div className="stack-sm">
              {adBlocker.userRules.map((entry) => (
                <div key={entry.id} className="card-row">
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div
                      className="mono selectable"
                      style={{
                        color: entry.rule.startsWith("@@")
                          ? "var(--accent)"
                          : "var(--text-primary)",
                        wordBreak: "break-all",
                      }}
                    >
                      {entry.rule}
                    </div>
                    {entry.comment && <div className="row-desc">{entry.comment}</div>}
                  </div>
                  <div className="inline-row" style={{ gap: 8 }}>
                    <FluentToggle
                      checked={entry.enabled}
                      onChange={(v) =>
                        onSaveUserRules(
                          adBlocker.userRules.map((r) =>
                            r.id === entry.id ? { ...r, enabled: v } : r
                          )
                        )
                      }
                      ariaLabel={entry.rule}
                    />
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() =>
                        onSaveUserRules(adBlocker.userRules.filter((r) => r.id !== entry.id))
                      }
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "allowlist" && (
        <div role="tabpanel">
          <div className="card" style={{ marginBottom: 12 }}>
            <div className="inline-row">
              <div>
                <div className="row-title">{dict.adBlocker.allowlistInverted}</div>
                <div className="row-desc">{dict.adBlocker.allowlistDesc}</div>
              </div>
              <div className="spacer" />
              <FluentToggle
                checked={adBlocker.allowlistInverted}
                onChange={(v) => onSaveAllowlist(adBlocker.allowlist, v)}
                ariaLabel={dict.adBlocker.allowlistInverted}
              />
            </div>
          </div>

          <div className="inline-row" style={{ marginBottom: 12 }}>
            <input
              type="text"
              className="input mono"
              style={{ flex: 1 }}
              placeholder={dict.adBlocker.allowlistPlaceholder}
              value={newAllow}
              onChange={(e) => setNewAllow(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && newAllow.trim()) {
                  const next = Array.from(new Set([...adBlocker.allowlist, newAllow.trim()]));
                  onSaveAllowlist(next, adBlocker.allowlistInverted);
                  setNewAllow("");
                }
              }}
            />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => {
                if (newAllow.trim()) {
                  const next = Array.from(new Set([...adBlocker.allowlist, newAllow.trim()]));
                  onSaveAllowlist(next, adBlocker.allowlistInverted);
                  setNewAllow("");
                }
              }}
            >
              <Plus size={14} />
              {dict.adBlocker.add}
            </button>
          </div>

          <div className="card">
            {adBlocker.allowlist.length === 0 ? (
              <div style={{ color: "var(--text-muted)", fontSize: 13 }}>暂无白名单域名</div>
            ) : (
              <div className="tag-list">
                {adBlocker.allowlist.map((domain) => (
                  <span key={domain} className="tag">
                    {domain}
                    <button
                      type="button"
                      aria-label={`Remove ${domain}`}
                      onClick={() =>
                        onSaveAllowlist(
                          adBlocker.allowlist.filter((d) => d !== domain),
                          adBlocker.allowlistInverted
                        )
                      }
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      <RuleCreatorDialog
        open={wizardOpen}
        onClose={() => setWizardOpen(false)}
        onCreate={onQuickRule}
        dict={dict}
      />

      <dialog
        ref={subDialogRef}
        aria-labelledby="add-sub-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setAddSubOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="add-sub-title" className="dialog-title">
            {dict.adBlocker.addSubscription}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setAddSubOpen(false)}>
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
              placeholder="My Custom Filter"
              value={subName}
              onChange={(e) => setSubName(e.target.value)}
            />
          </div>
          <div className="form-group">
            <label className="form-label">订阅 URL</label>
            <input
              type="url"
              className="input mono"
              style={{ width: "100%" }}
              placeholder="https://example.com/filter.txt"
              value={subUrl}
              onChange={(e) => setSubUrl(e.target.value)}
            />
          </div>
          <div className="form-group" style={{ marginBottom: 0 }}>
            <label className="form-label">分类</label>
            <select
              className="select"
              style={{ width: "100%" }}
              value={subCat}
              onChange={(e) => setSubCat(e.target.value as FilterCategory)}
            >
              <option value="ads">Ads</option>
              <option value="privacy">Privacy</option>
              <option value="annoyances">Annoyances</option>
              <option value="social">Social</option>
              <option value="regional">Regional</option>
              <option value="custom">Custom</option>
            </select>
          </div>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setAddSubOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!subName.trim() || !subUrl.trim()}
            onClick={async () => {
              await onAddSub(subName, subUrl, subCat);
              setSubName("");
              setSubUrl("");
              setAddSubOpen(false);
            }}
          >
            {dict.adBlocker.add}
          </button>
        </div>
      </dialog>
    </div>
  );
}
