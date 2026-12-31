import { useEffect, useRef, useState } from "react";
import {
  MoreVertical,
  RefreshCw,
  ScrollText,
  Trash2,
  ChevronRight,
  X,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { PageId, StatisticsBundle } from "../types/ipc";
import { formatBytes, formatNumber } from "../types/ipc";
import { DonutChart, TrendChart } from "../components/TrafficChart";
import { useDialogLightDismiss } from "../utils/dialog";

interface StatisticsPageProps {
  dict: Dict;
  liveStats24h?: StatisticsBundle;
  getStatistics: (range: string) => Promise<StatisticsBundle>;
  onClearStats: () => Promise<void>;
  onNavigate: (page: PageId) => void;
}

type StatsTab = "overview" | "companies" | "domains";

export function StatisticsPage({
  dict,
  liveStats24h,
  getStatistics,
  onClearStats,
  onNavigate,
}: StatisticsPageProps) {
  const [range, setRange] = useState<"24h" | "7d" | "30d" | "all">("24h");
  const [tab, setTab] = useState<StatsTab>("overview");
  const [bundle, setBundle] = useState<StatisticsBundle | null>(liveStats24h ?? null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  useDialogLightDismiss(dialogRef);

  const load = async (r: string) => {
    try {
      const data = await getStatistics(r);
      setBundle(data);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    load(range);
    const id = window.setInterval(() => {
      load(range);
    }, 5000);
    return () => window.clearInterval(id);
  }, [range]);

  useEffect(() => {
    if (range === "24h" && liveStats24h) {
      setBundle(liveStats24h);
    }
  }, [range, liveStats24h]);

  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (confirmOpen && !d.open) d.showModal();
    if (!confirmOpen && d.open) d.close();
  }, [confirmOpen]);

  useEffect(() => {
    if (!menuOpen) return;
    const onDocClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    window.addEventListener("mousedown", onDocClick);
    return () => window.removeEventListener("mousedown", onDocClick);
  }, [menuOpen]);

  const ov = bundle?.overview;
  const ads = ov?.adsBlocked ?? 0;
  const trackers = ov?.trackersBlocked ?? 0;
  const dnsBlocked = ov?.dnsBlocked ?? 0;
  const threats = ov?.threatsBlocked ?? 0;
  const dnsThreats = dnsBlocked + threats;
  const totalBlocked = ads + trackers + dnsThreats;
  const totalReq = ov?.totalRequests ?? 0;
  const blockRate =
    totalReq > 0 ? Math.min(100, Math.round((totalBlocked / totalReq) * 100)) : 0;
  const maxBar = Math.max(totalReq, totalBlocked, 1);

  return (
    <div style={{ maxWidth: 920 }}>
      <div className="page-header" style={{ marginBottom: 20 }}>
        <h1 className="page-title">{dict.stats.title}</h1>
        <div className="inline-row">
          <div className="segmented">
            {(["24h", "7d", "30d", "all"] as const).map((r) => (
              <button
                key={r}
                type="button"
                className={range === r ? "active" : ""}
                onClick={() => setRange(r)}
              >
                {dict.stats.ranges[r]}
              </button>
            ))}
          </div>

          <div className="menu-anchor" ref={menuRef}>
            <button
              type="button"
              className="icon-btn"
              aria-label="More actions"
              onClick={() => setMenuOpen((v) => !v)}
            >
              <MoreVertical size={18} />
            </button>
            {menuOpen && (
              <div className="overflow-menu">
                <button
                  type="button"
                  onClick={() => {
                    setMenuOpen(false);
                    load(range);
                  }}
                >
                  <RefreshCw size={14} />
                  {dict.stats.refresh}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setMenuOpen(false);
                    onNavigate("filtering-log");
                  }}
                >
                  <ScrollText size={14} />
                  {dict.stats.openLog}
                </button>
                <button
                  type="button"
                  className="danger"
                  onClick={() => {
                    setMenuOpen(false);
                    setConfirmOpen(true);
                  }}
                >
                  <Trash2 size={14} />
                  {dict.stats.clear}
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Signature Official AdGuard v8.0 Requests 3-Column Metrics */}
      <div className="section-heading" style={{ marginTop: 0, fontSize: 15, color: "var(--text-primary)" }}>
        {dict.stats.requestsHeading}
      </div>
      <div className="ag-stat-grid">
        <div className="ag-stat-col">
          <div className="ag-stat-num ads">{formatNumber(ads)}</div>
          <div className="ag-stat-label">{dict.stats.adsLabel}</div>
          <div className="ag-stat-bar">
            <span
              style={{
                width: `${Math.min(100, Math.round((ads / maxBar) * 100))}%`,
                background: "var(--danger)",
              }}
            />
          </div>
        </div>

        <div className="ag-stat-col">
          <div className="ag-stat-num trackers">{formatNumber(trackers)}</div>
          <div className="ag-stat-label">{dict.stats.trackersLabel}</div>
          <div className="ag-stat-bar">
            <span
              style={{
                width: `${Math.min(100, Math.round((trackers / maxBar) * 100))}%`,
                background: "var(--warning)",
              }}
            />
          </div>
        </div>

        <div className="ag-stat-col">
          <div className="ag-stat-num dns">{formatNumber(dnsThreats)}</div>
          <div className="ag-stat-label">{dict.stats.dnsThreatsLabel}</div>
          <div className="ag-stat-bar">
            <span
              style={{
                width: `${Math.min(100, Math.round((dnsThreats / maxBar) * 100))}%`,
                background: "var(--accent)",
              }}
            />
          </div>
        </div>

        <div className="ag-stat-col">
          <div className="ag-stat-num total">{formatNumber(totalReq)}</div>
          <div className="ag-stat-label">{dict.stats.totalLabel}</div>
          <div className="ag-stat-bar">
            <span
              style={{
                width: `${totalReq > 0 ? 100 : 0}%`,
                background: "light-dark(#9ca3af, #6b7280)",
              }}
            />
          </div>
        </div>
      </div>

      {/* Signature Official AdGuard v8.0 Top Apps Breakdown */}
      <div className="inline-row" style={{ marginBottom: 10 }}>
        <span style={{ fontSize: 15, fontWeight: 600, color: "var(--text-primary)" }}>
          {dict.stats.appsLabel}
        </span>
        <div className="spacer" />
        <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
          {dict.stats.totalBlockedShort}: {formatNumber(totalBlocked)} ({blockRate}%) ·{" "}
          {dict.home.kpiSaved}: {formatBytes(ov?.bytesSaved ?? 0)}
        </span>
      </div>

      <div className="stack-sm" style={{ marginBottom: 10 }}>
        {(bundle?.apps ?? []).slice(0, 4).map((a) => {
          const letter = (a.appName || "?").charAt(0).toUpperCase();
          return (
            <button
              key={a.appName}
              type="button"
              className="ag-row"
              style={{ padding: "11px 16px" }}
              onClick={() => onNavigate("apps")}
            >
              <span
                style={{
                  width: 30,
                  height: 30,
                  borderRadius: 8,
                  background: "var(--accent-soft)",
                  color: "var(--accent)",
                  fontWeight: 700,
                  fontSize: 13,
                  display: "grid",
                  placeItems: "center",
                  flexShrink: 0,
                }}
              >
                {letter}
              </span>
              <span className="ag-row-body">
                <span className="ag-row-title" style={{ fontSize: 13.5 }}>
                  {a.appName}
                </span>
              </span>
              <span className="mono" style={{ fontSize: 12.5, whiteSpace: "nowrap" }}>
                <span style={{ color: "var(--danger)", fontWeight: 600 }}>
                  {formatNumber(a.blockedRequests)}
                </span>
                <span style={{ color: "var(--text-muted)" }}> / </span>
                <span style={{ color: "var(--text-secondary)" }}>
                  {formatNumber(a.totalRequests)}
                </span>
              </span>
              <ChevronRight size={16} className="ag-row-chevron" />
            </button>
          );
        })}
        {(!bundle || bundle.apps.length === 0) && (
          <div className="card" style={{ padding: "16px 18px", color: "var(--text-muted)", fontSize: 13 }}>
            {dict.stats.noData}
          </div>
        )}
      </div>

      <button
        type="button"
        className="btn-ghost"
        style={{
          padding: "4px 6px",
          fontSize: 13,
          fontWeight: 600,
          color: "var(--accent)",
          marginBottom: 18,
          cursor: "pointer",
          border: "none",
          background: "transparent",
        }}
        onClick={() => onNavigate("apps")}
      >
        {dict.stats.viewAllApps}
      </button>

      {/* Detail Tabs */}
      <div className="tablist" role="tablist" aria-label={dict.stats.title}>
        {(["overview", "companies", "domains"] as StatsTab[]).map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={tab === t}
            className="tab-btn"
            onClick={() => setTab(t)}
          >
            {dict.stats.tabs[t === "domains" ? "appsDomains" : t]}
          </button>
        ))}
      </div>

      {tab === "overview" && (
        <div role="tabpanel" className="grid-2">
          <div className="card">
            <div className="row-title" style={{ marginBottom: 10 }}>
              {dict.home.trendTitle}
            </div>
            <TrendChart
              points={ov?.timeline ?? []}
              height={190}
              range={range}
              emptyLabel={dict.stats.noData}
              blockedLabel={dict.stats.chartBlocked}
              requestsLabel={dict.stats.chartRequests}
            />
          </div>
          <div className="card">
            <div className="row-title" style={{ marginBottom: 12 }}>
              {dict.stats.breakdown}
            </div>
            <DonutChart
              centerLabel={dict.stats.chartBlocked}
              slices={[
                { label: dict.stats.sliceAds, value: ads, color: "#E05A47" },
                { label: dict.stats.sliceTrackers, value: trackers, color: "#E59A38" },
                { label: dict.stats.sliceDns, value: dnsBlocked, color: "#67B279" },
                { label: dict.stats.sliceThreats, value: threats, color: "#A78BFA" },
              ]}
            />
          </div>
        </div>
      )}

      {tab === "companies" && (
        <div role="tabpanel">
          {!bundle || bundle.companies.length === 0 ? (
            <div className="card empty-state">
              <p>{dict.stats.noData}</p>
            </div>
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>{dict.stats.companyCol}</th>
                    <th>{dict.stats.categoryCol}</th>
                    <th>{dict.stats.requestsCol}</th>
                    <th>{dict.stats.blockedCol}</th>
                    <th style={{ width: 140 }}>{dict.stats.blockRate}</th>
                    <th>{dict.stats.savedCol}</th>
                  </tr>
                </thead>
                <tbody>
                  {bundle.companies.map((row) => {
                    const pct =
                      row.totalRequests > 0
                        ? Math.min(100, Math.round((row.blockedRequests / row.totalRequests) * 100))
                        : 0;
                    return (
                      <tr key={row.company}>
                        <td style={{ fontWeight: 600 }}>{row.company}</td>
                        <td>
                          <span className="badge badge-modified">{row.category}</span>
                        </td>
                        <td className="mono">{row.totalRequests.toLocaleString()}</td>
                        <td className="mono" style={{ color: "var(--danger)" }}>
                          {row.blockedRequests.toLocaleString()}
                        </td>
                        <td>
                          <div className="inline-row">
                            <div className="bar-track" style={{ flex: 1 }}>
                              <div className="bar-fill" style={{ width: `${pct}%` }} />
                            </div>
                            <span className="mono" style={{ fontSize: 11.5, minWidth: 32 }}>
                              {pct}%
                            </span>
                          </div>
                        </td>
                        <td className="mono">{formatBytes(row.bytesSaved)}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {tab === "domains" && (
        <div role="tabpanel">
          <div className="table-scroll" style={{ maxHeight: 420 }}>
            <table className="data-table">
              <thead>
                <tr>
                  <th>{dict.stats.domainCol}</th>
                  <th>{dict.stats.requestsCol}</th>
                  <th>{dict.stats.blockedCol}</th>
                  <th>{dict.stats.savedCol}</th>
                </tr>
              </thead>
              <tbody>
                {(bundle?.domains ?? []).map((d) => (
                  <tr key={d.domain}>
                    <td className="mono truncate" title={d.domain}>
                      {d.domain}
                    </td>
                    <td className="mono">{d.totalRequests}</td>
                    <td className="mono" style={{ color: "var(--danger)" }}>
                      {d.blockedRequests}
                    </td>
                    <td className="mono">{formatBytes(d.bytesSaved)}</td>
                  </tr>
                ))}
                {(!bundle || bundle.domains.length === 0) && (
                  <tr>
                    <td colSpan={4} style={{ textAlign: "center", color: "var(--text-muted)" }}>
                      {dict.stats.noData}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      <dialog
        ref={dialogRef}
        aria-labelledby="clear-stats-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setConfirmOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="clear-stats-title" className="dialog-title">
            {dict.stats.confirmClearTitle}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setConfirmOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <p style={{ margin: 0, color: "var(--text-secondary)" }}>
            {dict.stats.confirmClearDesc}
          </p>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" autoFocus onClick={() => setConfirmOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            onClick={async () => {
              await onClearStats();
              setConfirmOpen(false);
              await load(range);
            }}
          >
            {dict.stats.confirm}
          </button>
        </div>
      </dialog>
    </div>
  );
}
