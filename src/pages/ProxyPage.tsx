import { useEffect, useMemo, useRef, useState } from "react";
import {
  Plus,
  RefreshCw,
  Trash2,
  Activity,
  X,
  Waypoints,
  CheckCircle2,
  Info,
  Search,
  Download,
  Play,
  Square,
  FolderOpen,
  ArrowUpDown,
  Zap,
  Globe,
  Check,
  Server,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { Dict } from "../i18n/zh-CN";
import type {
  ClashSyncSnapshot,
  ManagedCoreStatus,
  NetworkSettings,
  OutboundMode,
  OutboundProtocol,
  OutboundProxyProfile,
  OutboundProxySettings,
} from "../types/ipc";
import { formatBytes } from "../types/ipc";
import { FluentToggle } from "../components/FluentToggle";
import { useDialogLightDismiss } from "../utils/dialog";

interface ProxyPageProps {
  dict: Dict;
  protectionEnabled: boolean;
  proxyTransition: "enabling" | "disabling" | null;
  outbound: OutboundProxySettings;
  network: NetworkSettings;
  coreStatus: ManagedCoreStatus;
  clashSnapshot: ClashSyncSnapshot | null;
  onToggleProxy: (next: boolean) => void;
  onUpdateOutbound: (next: OutboundProxySettings) => Promise<void>;
  onUpdateNetwork: (next: NetworkSettings) => Promise<void>;
  onDetect: () => Promise<string | null>;
  onTestProfile: (profile: OutboundProxyProfile) => Promise<number | null>;
  onImportUri: (uri: string, name?: string) => Promise<void>;
  onImportSubscription: (opts: {
    name?: string;
    url?: string;
    content?: string;
    userAgent?: string;
  }) => Promise<boolean>;
  onRefreshSubscription: (id: string) => Promise<void>;
  onDeleteSubscription: (id: string) => Promise<void>;
  onDeleteNode: (nodeId: string) => Promise<void>;
  onSyncClash: (silent?: boolean) => Promise<ClashSyncSnapshot | null>;
  onSelectNode: (opts: {
    groupName?: string;
    nodeId?: string;
    nodeName?: string;
  }) => Promise<void>;
  onTestNodeLatency: (opts: {
    nodeId?: string;
    nodeName?: string;
    useClashApi: boolean;
  }) => Promise<number | null>;
  onBatchTestLatencies: (
    groupName: string | undefined,
    useClashApi: boolean
  ) => Promise<unknown>;
  onSetClashMode: (mode: "rule" | "global" | "direct") => Promise<void>;
  onStartCore: () => Promise<void>;
  onStopCore: () => Promise<void>;
}

type ProxyTab = "nodes" | "subscriptions" | "core" | "routing";
type ImportMode = "url" | "paste";

interface DisplayNode {
  key: string;
  nodeId?: string;
  name: string;
  protocol: string;
  serverInfo: string;
  region: string;
  latencyMs: number | null;
  lastError: string | null;
  selected: boolean;
  isClash: boolean;
}

const REGION_FILTERS = ["ALL", "HK", "TW", "JP", "SG", "US", "KR", "UK", "DE", "OTHER"] as const;

const REGION_BADGES: Record<string, string> = {
  HK: "HK",
  TW: "TW",
  JP: "JP",
  SG: "SG",
  US: "US",
  KR: "KR",
  UK: "UK",
  DE: "DE",
  FR: "FR",
  NL: "NL",
  CA: "CA",
  AU: "AU",
  IN: "IN",
  TR: "TR",
  RU: "RU",
  OTHER: "--",
};

function latencyClass(ms: number | null): string {
  if (ms === null) return "";
  if (ms < 180) return "fast";
  if (ms < 450) return "mid";
  return "slow";
}

export function ProxyPage({
  dict,
  protectionEnabled,
  proxyTransition,
  outbound,
  network,
  coreStatus,
  clashSnapshot,
  onToggleProxy,
  onUpdateOutbound,
  onUpdateNetwork,
  onDetect,
  onTestProfile,
  onImportSubscription,
  onRefreshSubscription,
  onDeleteSubscription,
  onDeleteNode,
  onSyncClash,
  onSelectNode,
  onTestNodeLatency,
  onBatchTestLatencies,
  onSetClashMode,
  onStartCore,
  onStopCore,
}: ProxyPageProps) {
  const [tab, setTab] = useState<ProxyTab>("nodes");
  const [activeGroup, setActiveGroup] = useState<string>("__ALL__");
  const [search, setSearch] = useState("");
  const [regionFilter, setRegionFilter] = useState<string>("ALL");
  const [sortByLatency, setSortByLatency] = useState(false);

  const [testingKey, setTestingKey] = useState<string | null>(null);
  const [batchTesting, setBatchTesting] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [coreBusy, setCoreBusy] = useState(false);
  const [refreshingSubId, setRefreshingSubId] = useState<string | null>(null);

  const [newDirect, setNewDirect] = useState("");
  const [newProxyDom, setNewProxyDom] = useState("");

  // Clash API & Core editable fields
  const [ctrlUrl, setCtrlUrl] = useState(outbound.clashApi.controllerUrl);
  const [ctrlSecret, setCtrlSecret] = useState(outbound.clashApi.secret);
  const [coreBinPath, setCoreBinPath] = useState(outbound.managedCore.binaryPath);
  const [coreMixedPort, setCoreMixedPort] = useState(String(outbound.managedCore.mixedPort));
  const [coreCtrlPort, setCoreCtrlPort] = useState(String(outbound.managedCore.controllerPort));

  // Import Subscription Dialog
  const importRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(importRef);
  const [importOpen, setImportOpen] = useState(false);
  const [importMode, setImportMode] = useState<ImportMode>("url");
  const [subName, setSubName] = useState("");
  const [subUrl, setSubUrl] = useState("");
  const [subUa, setSubUa] = useState("auto");
  const [subPaste, setSubPaste] = useState("");
  const [importing, setImporting] = useState(false);

  // Add Manual Node Dialog
  const addRef = useRef<HTMLDialogElement>(null);
  useDialogLightDismiss(addRef);
  const [addOpen, setAddOpen] = useState(false);
  const [nName, setNName] = useState("");
  const [nProto, setNProto] = useState<OutboundProtocol>("socks5");
  const [nHost, setNHost] = useState("127.0.0.1");
  const [nPort, setNPort] = useState("7890");
  const [nUser, setNUser] = useState("");
  const [nPass, setNPass] = useState("");

  useEffect(() => {
    setCtrlUrl(outbound.clashApi.controllerUrl);
    setCtrlSecret(outbound.clashApi.secret);
  }, [outbound.clashApi.controllerUrl, outbound.clashApi.secret]);

  useEffect(() => {
    setCoreBinPath(outbound.managedCore.binaryPath);
    setCoreMixedPort(String(outbound.managedCore.mixedPort));
    setCoreCtrlPort(String(outbound.managedCore.controllerPort));
  }, [outbound.managedCore]);

  useEffect(() => {
    const d = importRef.current;
    if (d) {
      if (importOpen && !d.open) d.showModal();
      if (!importOpen && d.open) d.close();
    }
  }, [importOpen]);

  useEffect(() => {
    const d = addRef.current;
    if (d) {
      if (addOpen && !d.open) d.showModal();
      if (!addOpen && d.open) d.close();
    }
  }, [addOpen]);

  const patch = (p: Partial<OutboundProxySettings>) =>
    onUpdateOutbound({ ...outbound, ...p });

  const usingClashLive = Boolean(clashSnapshot?.connected);
  const groupsList = usingClashLive
    ? clashSnapshot!.groups.map((g) => ({
        name: g.name,
        type: g.proxyType,
        selected: g.now ?? "",
        all: g.all,
      }))
    : outbound.groups.map((g) => ({
        name: g.name,
        type: g.groupType,
        selected: g.selected,
        all: g.all,
      }));

  // Keep activeGroup valid; default to "__ALL__" so 100% of imported nodes appear immediately
  useEffect(() => {
    if (activeGroup === "__ALL__") return;
    const exists = groupsList.some((g) => g.name === activeGroup);
    if (!exists) {
      setActiveGroup("__ALL__");
    }
  }, [groupsList.length, activeGroup]);

  const currentGroupObj = groupsList.find((g) => g.name === activeGroup) ?? null;

  // Build visible display nodes
  const allDisplayNodes: DisplayNode[] = useMemo(() => {
    if (usingClashLive && clashSnapshot) {
      const byName = new Map(clashSnapshot.nodes.map((n) => [n.name, n]));
      const groupByName = new Map(clashSnapshot.groups.map((g) => [g.name, g]));
      const names =
        currentGroupObj && activeGroup !== "__ALL__"
          ? currentGroupObj.all
          : clashSnapshot.nodes.map((n) => n.name);

      return names.map((name) => {
        const leaf = byName.get(name);
        const subGroup = groupByName.get(name);
        const isBuiltin = name === "DIRECT" || name === "REJECT" || name === "PASS";
        const selected = currentGroupObj ? currentGroupObj.selected === name : false;
        return {
          key: `clash:${name}`,
          name,
          protocol: leaf?.proxyType ?? subGroup?.proxyType ?? (isBuiltin ? "builtin" : "proxy"),
          serverInfo: subGroup?.now ? `→ ${subGroup.now}` : isBuiltin ? "Built-in" : "Clash API",
          region: leaf?.region ?? (isBuiltin ? "ALL" : "OTHER"),
          latencyMs: leaf?.delayMs ?? subGroup?.delayMs ?? null,
          lastError: null,
          selected,
          isClash: true,
        };
      });
    }

    const byName = new Map(outbound.nodes.map((n) => [n.name, n]));
    const localGroupByName = new Map(outbound.groups.map((g) => [g.name, g]));
    if (currentGroupObj && activeGroup !== "__ALL__") {
      return currentGroupObj.all
        .map((name) => {
          const n = byName.get(name);
          if (!n) {
            const subGrp = localGroupByName.get(name);
            if (subGrp) {
              return {
                key: `local-group:${name}`,
                name,
                protocol: "group",
                serverInfo: `→ ${subGrp.selected || `${subGrp.all.length} 项`}`,
                region: "ALL",
                latencyMs: null,
                lastError: null,
                selected: currentGroupObj.selected === name,
                isClash: false,
              } as DisplayNode;
            }
            if (name === "DIRECT" || name === "REJECT" || name === "PASS") {
              return {
                key: `local-builtin:${name}`,
                name,
                protocol: "builtin",
                serverInfo: "Built-in",
                region: "ALL",
                latencyMs: null,
                lastError: null,
                selected: currentGroupObj.selected === name,
                isClash: false,
              } as DisplayNode;
            }
            return null;
          }
          const isSelected =
            currentGroupObj.selected === n.name || outbound.selectedNodeId === n.id;
          return {
            key: n.id,
            nodeId: n.id,
            name: n.name,
            protocol: n.protocol,
            serverInfo: `${n.server}:${n.port}`,
            region: n.region,
            latencyMs: n.latencyMs,
            lastError: n.lastError,
            selected: isSelected,
            isClash: false,
          } as DisplayNode;
        })
        .filter((x): x is DisplayNode => x !== null);
    }

    return outbound.nodes.map((n) => ({
      key: n.id,
      nodeId: n.id,
      name: n.name,
      protocol: n.protocol,
      serverInfo: `${n.server}:${n.port}`,
      region: n.region,
      latencyMs: n.latencyMs,
      lastError: n.lastError,
      selected: outbound.selectedNodeId === n.id,
      isClash: false,
    }));
  }, [usingClashLive, clashSnapshot, outbound.nodes, outbound.selectedNodeId, currentGroupObj, activeGroup]);

  const filteredNodes = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = allDisplayNodes.filter((n) => {
      if (regionFilter !== "ALL") {
        if (regionFilter === "OTHER") {
          if (["HK", "TW", "JP", "SG", "US", "KR", "UK", "DE"].includes(n.region)) return false;
        } else if (n.region !== regionFilter) {
          return false;
        }
      }
      if (!q) return true;
      return (
        n.name.toLowerCase().includes(q) ||
        n.protocol.toLowerCase().includes(q) ||
        n.serverInfo.toLowerCase().includes(q) ||
        n.region.toLowerCase().includes(q)
      );
    });
    if (sortByLatency) {
      return [...list].sort((a, b) => {
        const av = a.latencyMs ?? 999999;
        const bv = b.latencyMs ?? 999999;
        return av - bv;
      });
    }
    return list;
  }, [allDisplayNodes, search, regionFilter, sortByLatency]);

  const totalNodeCount = usingClashLive
    ? clashSnapshot!.nodes.length
    : outbound.nodes.length;

  const selectedLocalNode = outbound.nodes.find((n) => n.id === outbound.selectedNodeId) ?? null;
  const selectedNeedsCore = Boolean(
    outbound.enabled &&
      !usingClashLive &&
      !coreStatus.running &&
      selectedLocalNode &&
      !["http", "https", "socks5", "socks5h", "socks"].includes(
        selectedLocalNode.protocol.toLowerCase()
      )
  );

  // Active exit summary
  const engineLabel = !outbound.enabled
    ? dict.proxy.proxyDisabled
    : usingClashLive
      ? coreStatus.running
        ? dict.proxy.engineCore
        : dict.proxy.engineClash
      : coreStatus.running
        ? dict.proxy.engineCore
        : outbound.mode === "direct"
          ? dict.proxy.engineDirect
          : outbound.selectedNodeId
            ? dict.proxy.engineLocal
            : outbound.autoDetectedProxy
              ? dict.proxy.engineAuto
              : dict.proxy.engineDirect;

  const activeNodeDisplay = (() => {
    if (!outbound.enabled) return dict.proxy.proxyDisabled;
    if (outbound.mode === "direct") return dict.proxy.engineDirect;
    if (usingClashLive && clashSnapshot) {
      const grp =
        clashSnapshot.groups.find((g) => g.name === (activeGroup !== "__ALL__" ? activeGroup : outbound.selectedGroupName)) ??
        clashSnapshot.groups[0];
      if (grp?.now) {
        const delay = clashSnapshot.nodes.find((n) => n.name === grp.now)?.delayMs;
        return `${grp.now}${delay ? ` (${delay} ms)` : ""}`;
      }
    }
    if (outbound.selectedNodeId) {
      const n = outbound.nodes.find((x) => x.id === outbound.selectedNodeId);
      if (n) return `${n.name}${n.latencyMs ? ` (${n.latencyMs} ms)` : ""}`;
    }
    if (outbound.selectedProfileId) {
      const p = outbound.profiles.find((x) => x.id === outbound.selectedProfileId);
      if (p) return `${p.name} (${p.host}:${p.port})`;
    }
    if (outbound.autoDetectedProxy) return outbound.autoDetectedProxy;
    return dict.proxy.engineDirect;
  })();

  const handleBatchTest = async () => {
    setBatchTesting(true);
    try {
      await onBatchTestLatencies(
        activeGroup !== "__ALL__" && activeGroup ? activeGroup : undefined,
        usingClashLive
      );
    } finally {
      setBatchTesting(false);
    }
  };

  const handleSyncClash = async () => {
    setSyncing(true);
    try {
      await onUpdateOutbound({
        ...outbound,
        clashApi: {
          ...outbound.clashApi,
          enabled: true,
          controllerUrl: ctrlUrl.trim() || "http://127.0.0.1:9090",
          secret: ctrlSecret.trim(),
        },
      });
      await onSyncClash(false);
    } finally {
      setSyncing(false);
    }
  };

  const handlePickCoreBinary = async () => {
    try {
      const selected = await openDialog({
        multiple: false,
        filters: [{ name: "Mihomo / Clash Core", extensions: ["exe"] }],
      });
      if (typeof selected === "string" && selected) {
        setCoreBinPath(selected);
        await onUpdateOutbound({
          ...outbound,
          managedCore: { ...outbound.managedCore, binaryPath: selected },
        });
      }
    } catch {
      // canceled
    }
  };

  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleModeClick = async (m: OutboundMode) => {
    if (usingClashLive && (m === "rules" || m === "global" || m === "direct")) {
      await onSetClashMode(m === "rules" ? "rule" : m);
    } else {
      await patch({ mode: m });
    }
  };

  return (
    <div>
      <div className="page-header" style={{ marginBottom: 14 }}>
        <div>
          <h1 className="page-title">{dict.proxy.title}</h1>
          <p className="page-subtitle">{dict.proxy.subtitle}</p>
        </div>
        <div className="inline-row">
          <button
            type="button"
            className="btn btn-sm"
            disabled={syncing}
            onClick={handleSyncClash}
          >
            <RefreshCw size={14} className={syncing ? "spin" : undefined} />
            {dict.proxy.syncClash}
          </button>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => setImportOpen(true)}
          >
            <Download size={14} />
            {dict.proxy.importSub}
          </button>
        </div>
      </div>

      {/* Active Node, Independent Switch & Mode Summary Bar */}
      <div className="card" style={{ marginBottom: 14, padding: "14px 18px" }}>
        <div className="inline-row" style={{ flexWrap: "wrap", gap: 12 }}>
          <div className="inline-row" style={{ gap: 10, minWidth: 0 }}>
            <span
              className="metric-icon-box"
              style={{
                width: 34,
                height: 34,
                borderRadius: 9,
                background:
                  !outbound.enabled || outbound.mode === "direct"
                    ? "var(--paused-soft)"
                    : "var(--accent-soft)",
                color:
                  !outbound.enabled || outbound.mode === "direct"
                    ? "var(--paused)"
                    : "var(--accent)",
              }}
            >
              <Waypoints size={17} />
            </span>
            <div style={{ minWidth: 0 }}>
              <div className="inline-row" style={{ gap: 6, fontSize: 11.5, color: "var(--text-muted)" }}>
                <span>{engineLabel}</span>
                {outbound.enabled && (
                  <span className="badge badge-allowed" style={{ fontSize: 10, padding: "1px 6px" }}>
                    {dict.proxy.proxyEnabled}
                  </span>
                )}
              </div>
              <div
                className="row-title truncate"
                style={{ maxWidth: 320 }}
                title={activeNodeDisplay}
              >
                {activeNodeDisplay}
              </div>
            </div>
          </div>

          <div className="spacer" />

          <div className="inline-row" style={{ gap: 12, flexWrap: "wrap" }}>
            <div className="segmented">
              {(["autoChain", "rules", "global", "direct"] as OutboundMode[]).map((m) => (
                <button
                  key={m}
                  type="button"
                  className={outbound.mode === m ? "active" : ""}
                  onClick={() => handleModeClick(m)}
                >
                  {dict.proxy.modes[m]}
                </button>
              ))}
            </div>

            <div className="inline-row" style={{ gap: 8 }}>
              <span style={{ fontSize: 12, color: "var(--text-secondary)", fontWeight: 500 }}>
                {proxyTransition === "enabling"
                  ? dict.proxy.proxyEnabling
                  : proxyTransition === "disabling"
                    ? dict.proxy.proxyDisabling
                    : outbound.enabled
                      ? dict.proxy.proxyEnabled
                      : dict.proxy.proxyDisabled}
              </span>
              <FluentToggle
                large
                checked={outbound.enabled}
                loading={proxyTransition !== null}
                onChange={onToggleProxy}
                ariaLabel={outbound.enabled ? dict.proxy.proxyEnabled : dict.proxy.proxyDisabled}
              />
            </div>
          </div>
        </div>
        {outbound.enabled && !protectionEnabled && (
          <div style={{ marginTop: 10, fontSize: 12, color: "var(--accent)", display: "flex", alignItems: "center", gap: 6 }}>
            <Info size={13} />
            <span>{dict.proxy.standaloneHint}</span>
          </div>
        )}
      </div>

      {selectedNeedsCore && (
        <div className="callout warn" style={{ marginBottom: 14 }}>
          <div className="inline-row" style={{ gap: 8 }}>
            <Info size={16} style={{ color: "var(--warning)", flexShrink: 0 }} />
            <span style={{ fontSize: 12.5 }}>{dict.proxy.coreNeededHint}</span>
          </div>
          <button type="button" className="btn btn-sm" onClick={() => setTab("core")}>
            {dict.proxy.tabs.core}
          </button>
        </div>
      )}

      {/* Sub-navigation Tabs */}
      <div className="tablist" role="tablist">
        {(["nodes", "subscriptions", "core", "routing"] as ProxyTab[]).map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={tab === t}
            className="tab-btn"
            onClick={() => setTab(t)}
          >
            {dict.proxy.tabs[t]}
            {t === "nodes" && totalNodeCount > 0 && (
              <span
                className="mono"
                style={{ marginLeft: 6, fontSize: 11, opacity: 0.72 }}
              >
                {totalNodeCount}
              </span>
            )}
            {t === "subscriptions" && outbound.subscriptions.length > 0 && (
              <span
                className="mono"
                style={{ marginLeft: 6, fontSize: 11, opacity: 0.72 }}
              >
                {outbound.subscriptions.length}
              </span>
            )}
          </button>
        ))}
      </div>

      {/* Tab 1: Nodes & Groups Picker */}
      {tab === "nodes" && (
        <div role="tabpanel">
          {/* Policy Group Pills (All Nodes FIRST so every imported node is immediately visible) */}
          {groupsList.length > 0 && (
            <div className="inline-row" style={{ flexWrap: "wrap", gap: 6, marginBottom: 12 }}>
              <button
                type="button"
                className={`filter-pill${activeGroup === "__ALL__" ? " active" : ""}`}
                onClick={() => setActiveGroup("__ALL__")}
              >
                {dict.proxy.allNodesTab} ({totalNodeCount})
              </button>
              {groupsList.map((g) => (
                <button
                  key={g.name}
                  type="button"
                  className={`filter-pill${activeGroup === g.name ? " active" : ""}`}
                  onClick={() => setActiveGroup(g.name)}
                >
                  <span>{g.name}</span>
                  {g.selected && (
                    <span style={{ opacity: 0.72, marginLeft: 5, fontSize: 11 }}>
                      · {g.selected.length > 14 ? `${g.selected.slice(0, 14)}…` : g.selected}
                    </span>
                  )}
                </button>
              ))}
            </div>
          )}

          {/* Filter & Action Toolbar */}
          <div className="inline-row" style={{ gap: 8, flexWrap: "wrap", marginBottom: 12 }}>
            <div style={{ position: "relative", minWidth: 200, flex: 1, maxWidth: 300 }}>
              <Search
                size={14}
                style={{
                  position: "absolute",
                  left: 10,
                  top: "50%",
                  transform: "translateY(-50%)",
                  color: "var(--text-muted)",
                }}
              />
              <input
                type="text"
                className="input"
                style={{ width: "100%", paddingLeft: 32 }}
                placeholder={dict.proxy.searchNode}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </div>

            <button
              type="button"
              className={`btn btn-sm${sortByLatency ? " btn-primary" : ""}`}
              onClick={() => setSortByLatency((v) => !v)}
            >
              <ArrowUpDown size={13} />
              {dict.proxy.sortLatency}
            </button>

            <button
              type="button"
              className="btn btn-sm"
              disabled={batchTesting || allDisplayNodes.length === 0}
              onClick={handleBatchTest}
            >
              <Zap size={13} className={batchTesting ? "spin" : undefined} />
              {batchTesting ? "..." : dict.proxy.testAll}
            </button>

            <button
              type="button"
              className="btn btn-sm"
              onClick={() => setAddOpen(true)}
            >
              <Plus size={13} />
              {dict.proxy.addManual}
            </button>
          </div>

          {/* Region Chips */}
          {allDisplayNodes.length > 0 && (
            <div className="inline-row" style={{ gap: 6, flexWrap: "wrap", marginBottom: 12 }}>
              {REGION_FILTERS.map((code) => (
                <button
                  key={code}
                  type="button"
                  className={`filter-pill${regionFilter === code ? " active" : ""}`}
                  style={{ padding: "3px 10px", fontSize: 11.5 }}
                  onClick={() => setRegionFilter(code)}
                >
                  {code === "ALL"
                    ? dict.proxy.regionAll
                    : code === "OTHER"
                      ? dict.proxy.regionOther
                      : code}
                </button>
              ))}
            </div>
          )}

          {/* Responsive Node Grid */}
          {filteredNodes.length === 0 ? (
            <div className="card empty-state">
              <Globe size={32} style={{ opacity: 0.35 }} />
              <div className="row-title" style={{ marginTop: 8 }}>
                {dict.proxy.noNodes}
              </div>
              <p style={{ maxWidth: 480, margin: "6px auto 16px" }}>
                {dict.proxy.noNodesDesc}
              </p>
              <div className="inline-row" style={{ justifyContent: "center", gap: 10 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => setImportOpen(true)}
                >
                  <Download size={14} />
                  {dict.proxy.importSub}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setTab("core")}
                >
                  <Server size={14} />
                  {dict.proxy.tabs.core}
                </button>
              </div>
            </div>
          ) : (
            <div className="proxy-node-grid">
              {filteredNodes.map((node) => (
                <div
                  key={node.key}
                  className={`proxy-node-card${node.selected ? " selected" : ""}`}
                  role="button"
                  tabIndex={0}
                  onClick={() =>
                    onSelectNode({
                      groupName: activeGroup !== "__ALL__" ? activeGroup : undefined,
                      nodeId: node.nodeId,
                      nodeName: node.name,
                    })
                  }
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onSelectNode({
                        groupName: activeGroup !== "__ALL__" ? activeGroup : undefined,
                        nodeId: node.nodeId,
                        nodeName: node.name,
                      });
                    }
                  }}
                >
                  <div className="inline-row" style={{ gap: 6 }}>
                    <span className="region-chip">
                      {REGION_BADGES[node.region] ?? node.region}
                    </span>
                    <span
                      className="row-title truncate"
                      style={{ fontSize: 13, flex: 1 }}
                      title={node.name}
                    >
                      {node.name}
                    </span>
                    {node.selected && (
                      <Check size={15} strokeWidth={2.8} style={{ color: "var(--accent)", flexShrink: 0 }} />
                    )}
                  </div>

                  <div className="inline-row" style={{ gap: 6, marginTop: "auto" }}>
                    <span
                      className="badge badge-dns mono"
                      style={{ fontSize: 10, padding: "2px 6px" }}
                    >
                      {node.protocol.toUpperCase()}
                    </span>
                    <span
                      className="mono truncate"
                      style={{ fontSize: 11, color: "var(--text-muted)", flex: 1 }}
                      title={node.serverInfo}
                    >
                      {node.serverInfo}
                    </span>
                  </div>

                  <div className="inline-row" style={{ gap: 6 }}>
                    {node.latencyMs !== null ? (
                      <span className={`node-latency ${latencyClass(node.latencyMs)}`}>
                        {node.latencyMs} ms
                      </span>
                    ) : node.lastError ? (
                      <span
                        className="truncate"
                        style={{ fontSize: 11, color: "var(--danger)", maxWidth: 115 }}
                        title={node.lastError}
                      >
                        超时/失败
                      </span>
                    ) : (
                      <span style={{ fontSize: 11, color: "var(--text-muted)" }}>未测速</span>
                    )}

                    <div className="spacer" />

                    <button
                      type="button"
                      className="icon-btn"
                      style={{ width: 24, height: 24 }}
                      title="测速"
                      disabled={testingKey === node.key}
                      onClick={async (e) => {
                        e.stopPropagation();
                        setTestingKey(node.key);
                        try {
                          await onTestNodeLatency({
                            nodeId: node.nodeId,
                            nodeName: node.name,
                            useClashApi: node.isClash,
                          });
                        } finally {
                          setTestingKey(null);
                        }
                      }}
                    >
                      <Activity size={13} className={testingKey === node.key ? "spin" : undefined} />
                    </button>

                    {!node.isClash && node.nodeId && (
                      <button
                        type="button"
                        className="icon-btn"
                        style={{ width: 24, height: 24 }}
                        title="删除节点"
                        onClick={(e) => {
                          e.stopPropagation();
                          onDeleteNode(node.nodeId!);
                        }}
                      >
                        <Trash2 size={13} />
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}

          {/* Legacy Manual Profiles (kept accessible) */}
          {outbound.profiles.length > 0 && (
            <>
              <div className="section-heading">手动 HTTP / HTTPS / SOCKS5 节点</div>
              <div className="grid-2">
                {outbound.profiles.map((node) => {
                  const active =
                    !outbound.selectedNodeId &&
                    outbound.selectedProfileId === node.id &&
                    (outbound.mode === "global" || outbound.mode === "rules");
                  return (
                    <div
                      key={node.id}
                      className={`proxy-node-card${active ? " selected" : ""}`}
                      onClick={() =>
                        patch({
                          selectedProfileId: node.id,
                          selectedNodeId: null,
                          mode:
                            outbound.mode === "direct" || outbound.mode === "autoChain"
                              ? "global"
                              : outbound.mode,
                        })
                      }
                    >
                      <div className="inline-row">
                        <span className="row-title">{node.name}</span>
                        <span className="badge badge-dns">{node.protocol.toUpperCase()}</span>
                        <div className="spacer" />
                        {active && <Check size={15} style={{ color: "var(--accent)" }} />}
                      </div>
                      <div className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {node.protocol}://{node.host}:{node.port}
                      </div>
                      <div className="inline-row">
                        {node.lastLatencyMs !== null && (
                          <span className={`node-latency ${latencyClass(node.lastLatencyMs)}`}>
                            {node.lastLatencyMs} ms
                          </span>
                        )}
                        <div className="spacer" />
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={(e) => {
                            e.stopPropagation();
                            onTestProfile(node);
                          }}
                        >
                          <Activity size={13} />
                        </button>
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={(e) => {
                            e.stopPropagation();
                            patch({
                              profiles: outbound.profiles.filter((p) => p.id !== node.id),
                              selectedProfileId:
                                outbound.selectedProfileId === node.id
                                  ? null
                                  : outbound.selectedProfileId,
                            });
                          }}
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </>
          )}
        </div>
      )}

      {/* Tab 2: Subscriptions */}
      {tab === "subscriptions" && (
        <div role="tabpanel">
          <div className="inline-row" style={{ marginBottom: 14 }}>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => {
                setImportMode("url");
                setImportOpen(true);
              }}
            >
              <Plus size={14} />
              {dict.proxy.importSub}
            </button>

            <input
              ref={fileInputRef}
              type="file"
              accept=".yaml,.yml,.txt,.conf"
              style={{ display: "none" }}
              onChange={async (e) => {
                const file = e.target.files?.[0];
                if (file) {
                  const text = await file.text();
                  await onImportSubscription({ name: file.name, content: text });
                }
                e.target.value = "";
              }}
            />
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => fileInputRef.current?.click()}
            >
              <FolderOpen size={14} />
              导入本地 YAML / TXT
            </button>
          </div>

          {outbound.subscriptions.length === 0 ? (
            <div className="card empty-state">
              <Download size={28} style={{ opacity: 0.35 }} />
              <p>暂无已导入订阅。支持机场 Clash YAML 链接、Base64 订阅以及单条 VMess/VLESS/Trojan/SS/Hysteria2 链接。</p>
            </div>
          ) : (
            <div className="stack-sm">
              {outbound.subscriptions.map((sub) => {
                const used = (sub.uploadBytes ?? 0) + (sub.downloadBytes ?? 0);
                const total = sub.totalBytes ?? 0;
                const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
                return (
                  <div key={sub.id} className="card">
                    <div className="inline-row" style={{ marginBottom: 6, flexWrap: "wrap" }}>
                      <span className="row-title">{sub.name}</span>
                      <span className="badge badge-allowed mono">{sub.nodeCount} 节点</span>
                      {sub.formatHint && (
                        <span className="badge badge-dns mono">{sub.formatHint}</span>
                      )}
                      {sub.userAgent && sub.userAgent !== "auto" && (
                        <span className="badge badge-bypassed mono">{sub.userAgent}</span>
                      )}
                      <div className="spacer" />
                      {sub.url && (
                        <button
                          type="button"
                          className="btn btn-sm"
                          disabled={refreshingSubId === sub.id}
                          onClick={async () => {
                            setRefreshingSubId(sub.id);
                            try {
                              await onRefreshSubscription(sub.id);
                            } finally {
                              setRefreshingSubId(null);
                            }
                          }}
                        >
                          <RefreshCw
                            size={13}
                            className={refreshingSubId === sub.id ? "spin" : undefined}
                          />
                          刷新
                        </button>
                      )}
                      <button
                        type="button"
                        className="icon-btn"
                        title="删除订阅"
                        onClick={() => onDeleteSubscription(sub.id)}
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                    {sub.url && (
                      <div
                        className="mono truncate"
                        style={{ fontSize: 11.5, color: "var(--text-muted)", maxWidth: 640 }}
                        title={sub.url}
                      >
                        {sub.url}
                      </div>
                    )}
                    {total > 0 && (
                      <div style={{ marginTop: 8 }}>
                        <div className="bar-track" style={{ marginBottom: 4 }}>
                          <div className="bar-fill" style={{ width: `${pct}%` }} />
                        </div>
                        <div style={{ fontSize: 11.5, color: "var(--text-secondary)" }}>
                          已用 {formatBytes(used)} / {formatBytes(total)} ({pct}%)
                          {sub.expireTs
                            ? ` · 到期 ${new Date(sub.expireTs * 1000).toLocaleDateString()}`
                            : ""}
                        </div>
                      </div>
                    )}
                    {sub.lastError && (
                      <div style={{ fontSize: 12, color: "var(--danger)", marginTop: 6 }}>
                        {sub.lastError}
                      </div>
                    )}
                    {sub.lastUpdated && (
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                        更新于 {new Date(sub.lastUpdated).toLocaleString()}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Tab 3: Core & Clash External Controller API */}
      {tab === "core" && (
        <div role="tabpanel" className="stack-sm">
          {/* Clash / Mihomo External Controller API Bridge */}
          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <div>
                <div className="row-title">
                  Clash / Mihomo 外部控制器 API 联动
                  {usingClashLive && (
                    <span className="badge badge-allowed" style={{ marginLeft: 8 }}>
                      已连接 {clashSnapshot?.version ?? ""}
                    </span>
                  )}
                </div>
                <div className="row-desc">
                  直接对接正在运行的 Clash Verge / Mihomo / Clash Meta 控制器，实时读取策略组、节点并一键切换。
                </div>
              </div>
              <div className="spacer" />
              <FluentToggle
                checked={outbound.clashApi.enabled}
                onChange={(v) =>
                  patch({
                    clashApi: {
                      ...outbound.clashApi,
                      enabled: v,
                      controllerUrl: ctrlUrl.trim() || "http://127.0.0.1:9090",
                      secret: ctrlSecret.trim(),
                    },
                  })
                }
                ariaLabel="启用 Clash API"
              />
            </div>

            <div className="grid-2" style={{ marginBottom: 10 }}>
              <div>
                <label className="form-label">Controller URL</label>
                <input
                  type="text"
                  className="input mono"
                  style={{ width: "100%" }}
                  placeholder="http://127.0.0.1:9090"
                  value={ctrlUrl}
                  onChange={(e) => setCtrlUrl(e.target.value)}
                />
              </div>
              <div>
                <label className="form-label">Secret（可选）</label>
                <input
                  type="password"
                  className="input mono"
                  style={{ width: "100%" }}
                  placeholder="留空或填写 API Secret"
                  value={ctrlSecret}
                  onChange={(e) => setCtrlSecret(e.target.value)}
                />
              </div>
            </div>

            <div className="inline-row">
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={syncing}
                onClick={handleSyncClash}
              >
                <RefreshCw size={14} className={syncing ? "spin" : undefined} />
                保存并连接同步节点
              </button>
              {clashSnapshot?.mixedPort && (
                <span className="meta-chip ok mono">
                  代理端口 :{clashSnapshot.mixedPort}
                </span>
              )}
            </div>
          </div>

          {/* Managed Local Mihomo Core Runner */}
          <div className="card">
            <div className="inline-row" style={{ marginBottom: 10 }}>
              <div>
                <div className="row-title">
                  内置托管 Mihomo 内核
                  {coreStatus.running ? (
                    <span className="badge badge-allowed" style={{ marginLeft: 8 }}>
                      运行中 PID {coreStatus.pid}
                    </span>
                  ) : (
                    <span className="badge badge-bypassed" style={{ marginLeft: 8 }}>
                      未运行
                    </span>
                  )}
                </div>
                <div className="row-desc">
                  指定 mihomo.exe 后，AdGod 将根据你导入的订阅自动生成隔离配置并托管运行（独立处理 VLESS / VMess / Trojan / SS / Hysteria2）。
                </div>
              </div>
            </div>

            <div className="inline-row" style={{ marginBottom: 10 }}>
              <input
                type="text"
                className="input mono"
                style={{ flex: 1 }}
                placeholder="自动查找 %APPDATA%\AdGod\bin\mihomo.exe，或点击右侧选择"
                value={coreBinPath}
                onChange={(e) => setCoreBinPath(e.target.value)}
              />
              <button type="button" className="btn btn-sm" onClick={handlePickCoreBinary}>
                <FolderOpen size={14} />
                选择内核
              </button>
            </div>

            <div className="grid-2" style={{ marginBottom: 12 }}>
              <div>
                <label className="form-label">隔离 Mixed 端口</label>
                <input
                  type="number"
                  className="input mono"
                  style={{ width: "100%" }}
                  value={coreMixedPort}
                  onChange={(e) => setCoreMixedPort(e.target.value)}
                />
              </div>
              <div>
                <label className="form-label">内部控制端口</label>
                <input
                  type="number"
                  className="input mono"
                  style={{ width: "100%" }}
                  value={coreCtrlPort}
                  onChange={(e) => setCoreCtrlPort(e.target.value)}
                />
              </div>
            </div>

            {coreStatus.lastError && (
              <div style={{ fontSize: 12, color: "var(--danger)", marginBottom: 10 }}>
                {coreStatus.lastError}
              </div>
            )}

            <div className="inline-row">
              {coreStatus.running ? (
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  disabled={coreBusy}
                  onClick={async () => {
                    setCoreBusy(true);
                    try {
                      await onStopCore();
                    } finally {
                      setCoreBusy(false);
                    }
                  }}
                >
                  <Square size={13} />
                  停止内核
                </button>
              ) : (
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={coreBusy}
                  onClick={async () => {
                    setCoreBusy(true);
                    try {
                      await onUpdateOutbound({
                        ...outbound,
                        managedCore: {
                          ...outbound.managedCore,
                          binaryPath: coreBinPath.trim(),
                          mixedPort: Number(coreMixedPort) || 17890,
                          controllerPort: Number(coreCtrlPort) || 19090,
                        },
                      });
                      await onStartCore();
                    } finally {
                      setCoreBusy(false);
                    }
                  }}
                >
                  <Play size={13} />
                  启动托管内核
                </button>
              )}
              <span className="meta-chip mono">
                {coreStatus.binaryFound ? "已找到内核文件" : "尚未找到 mihomo.exe"}
              </span>
            </div>
          </div>

          {/* Auto-detected Local Proxy Callout */}
          <div className={`callout ${outbound.autoDetectedProxy ? "info" : ""}`}>
            <div className="inline-row" style={{ gap: 10 }}>
              {outbound.autoDetectedProxy ? (
                <CheckCircle2 size={18} style={{ color: "var(--info)", flexShrink: 0 }} />
              ) : (
                <Info size={18} style={{ color: "var(--text-muted)", flexShrink: 0 }} />
              )}
              <div>
                <div className="row-title">
                  {outbound.autoDetectedProxy
                    ? `${dict.proxy.detectedTitle}: ${outbound.autoDetectedProxy}`
                    : dict.proxy.notDetectedTitle}
                </div>
                <div className="row-desc">{dict.proxy.detectedDesc}</div>
              </div>
            </div>
            <div className="inline-row">
              <button
                type="button"
                className="btn btn-sm"
                disabled={detecting}
                onClick={async () => {
                  setDetecting(true);
                  try {
                    await onDetect();
                  } finally {
                    setDetecting(false);
                  }
                }}
              >
                <RefreshCw size={14} className={detecting ? "spin" : undefined} />
                {dict.proxy.redetect}
              </button>
              {outbound.autoDetectedProxy && outbound.mode !== "autoChain" && (
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => patch({ mode: "autoChain" })}
                >
                  {dict.proxy.useDetected}
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Tab 4: Routing & Anti-Conflict */}
      {tab === "routing" && (
        <div role="tabpanel">
          <div className="stack-sm" style={{ marginBottom: 16 }}>
            <div className="card-row">
              <div>
                <div className="row-title">{dict.proxy.manageSystemProxy}</div>
                <div className="row-desc">{dict.proxy.manageSystemProxyDesc}</div>
              </div>
              <FluentToggle
                checked={network.manageSystemProxy}
                onChange={(v) => onUpdateNetwork({ ...network, manageSystemProxy: v })}
                ariaLabel={dict.proxy.manageSystemProxy}
              />
            </div>
            <div className="card-row">
              <div>
                <div className="row-title">{dict.proxy.bypassLan}</div>
                <div className="row-desc">{dict.proxy.bypassLanDesc}</div>
              </div>
              <FluentToggle
                checked={outbound.bypassLan}
                onChange={(v) => patch({ bypassLan: v })}
                ariaLabel={dict.proxy.bypassLan}
              />
            </div>
            <div className="card-row">
              <div>
                <div className="row-title">{dict.proxy.bypassCn}</div>
                <div className="row-desc">{dict.proxy.bypassCnDesc}</div>
              </div>
              <FluentToggle
                checked={outbound.bypassChinaCn}
                onChange={(v) => patch({ bypassChinaCn: v })}
                ariaLabel={dict.proxy.bypassCn}
              />
            </div>
            <div className="card-row">
              <div>
                <div className="row-title">{dict.proxy.fallbackDirect}</div>
                <div className="row-desc">{dict.proxy.fallbackDirectDesc}</div>
              </div>
              <FluentToggle
                checked={outbound.fallbackToDirect}
                onChange={(v) => patch({ fallbackToDirect: v })}
                ariaLabel={dict.proxy.fallbackDirect}
              />
            </div>
            <div className="card-row">
              <div>
                <div className="row-title">{dict.proxy.proxyInternal}</div>
                <div className="row-desc">{dict.proxy.proxyInternalDesc}</div>
              </div>
              <FluentToggle
                checked={outbound.proxyInternalTraffic}
                onChange={(v) => patch({ proxyInternalTraffic: v })}
                ariaLabel={dict.proxy.proxyInternal}
              />
            </div>
          </div>

          <div className="grid-2">
            <div className="card">
              <div className="row-title" style={{ marginBottom: 8 }}>
                {dict.proxy.directDomainsTitle}
              </div>
              <div className="tag-list" style={{ marginBottom: 10 }}>
                {outbound.directDomains.map((d) => (
                  <span key={d} className="tag">
                    {d}
                    <button
                      type="button"
                      onClick={() =>
                        patch({
                          directDomains: outbound.directDomains.filter((x) => x !== d),
                        })
                      }
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
              <div className="inline-row">
                <input
                  type="text"
                  className="input mono"
                  style={{ flex: 1 }}
                  placeholder={dict.proxy.addDomainPlaceholder}
                  value={newDirect}
                  onChange={(e) => setNewDirect(e.target.value)}
                />
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => {
                    if (!newDirect.trim()) return;
                    patch({
                      directDomains: Array.from(
                        new Set([...outbound.directDomains, newDirect.trim()])
                      ),
                    });
                    setNewDirect("");
                  }}
                >
                  <Plus size={14} />
                </button>
              </div>
            </div>

            <div className="card">
              <div className="row-title" style={{ marginBottom: 8 }}>
                {dict.proxy.proxyDomainsTitle}
              </div>
              <div className="tag-list" style={{ marginBottom: 10 }}>
                {outbound.proxyDomains.map((d) => (
                  <span key={d} className="tag">
                    {d}
                    <button
                      type="button"
                      onClick={() =>
                        patch({
                          proxyDomains: outbound.proxyDomains.filter((x) => x !== d),
                        })
                      }
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
              <div className="inline-row">
                <input
                  type="text"
                  className="input mono"
                  style={{ flex: 1 }}
                  placeholder={dict.proxy.addDomainPlaceholder}
                  value={newProxyDom}
                  onChange={(e) => setNewProxyDom(e.target.value)}
                />
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => {
                    if (!newProxyDom.trim()) return;
                    patch({
                      proxyDomains: Array.from(
                        new Set([...outbound.proxyDomains, newProxyDom.trim()])
                      ),
                    });
                    setNewProxyDom("");
                  }}
                >
                  <Plus size={14} />
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Import Subscription / Multi-Protocol URI Dialog */}
      <dialog
        ref={importRef}
        className="dialog-wide"
        aria-labelledby="import-sub-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setImportOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="import-sub-title" className="dialog-title">
            {dict.proxy.importSub}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setImportOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <div className="segmented" style={{ marginBottom: 14 }}>
            <button
              type="button"
              className={importMode === "url" ? "active" : ""}
              onClick={() => setImportMode("url")}
            >
              订阅 URL
            </button>
            <button
              type="button"
              className={importMode === "paste" ? "active" : ""}
              onClick={() => setImportMode("paste")}
            >
              粘贴 YAML / Base64 / 链接
            </button>
          </div>

          <div className="form-group">
            <label className="form-label">订阅名称（可选）</label>
            <input
              type="text"
              className="input"
              style={{ width: "100%" }}
              placeholder="例如：我的主力订阅"
              value={subName}
              onChange={(e) => setSubName(e.target.value)}
            />
          </div>

          {importMode === "url" ? (
            <>
              <div className="form-group">
                <label className="form-label">订阅地址（Clash YAML / proxy-providers / Sing-box JSON / Base64）</label>
                <input
                  type="url"
                  autoFocus
                  className="input mono"
                  style={{ width: "100%" }}
                  placeholder="https://example.com/subscribe?token=..."
                  value={subUrl}
                  onChange={(e) => setSubUrl(e.target.value)}
                />
              </div>
              <div className="form-group" style={{ marginBottom: 0 }}>
                <label className="form-label">{dict.proxy.subUaLabel}</label>
                <select
                  className="select"
                  style={{ width: "100%" }}
                  value={subUa}
                  onChange={(e) => setSubUa(e.target.value)}
                >
                  <option value="auto">{dict.proxy.subUaAuto}</option>
                  <option value="v2ray">{dict.proxy.subUaV2ray}</option>
                  <option value="clash">{dict.proxy.subUaClash}</option>
                  <option value="shadowrocket">{dict.proxy.subUaShadowrocket}</option>
                </select>
              </div>
            </>
          ) : (
            <div className="form-group" style={{ marginBottom: 0 }}>
              <label className="form-label">
                Clash YAML / Base64 文本 / VMess·VLESS·Trojan·SS·HY2·SOCKS5 链接（每行一条）
              </label>
              <textarea
                rows={9}
                autoFocus
                className="textarea"
                placeholder={"vless://...\nvmess://...\ntrojan://...\nss://...\nhy2://..."}
                value={subPaste}
                onChange={(e) => setSubPaste(e.target.value)}
              />
            </div>
          )}
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setImportOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={
              importing ||
              (importMode === "url" ? !subUrl.trim() : !subPaste.trim())
            }
            onClick={async () => {
              setImporting(true);
              try {
                const ok = await onImportSubscription({
                  name: subName.trim() || undefined,
                  url: importMode === "url" ? subUrl.trim() : undefined,
                  content: importMode === "paste" ? subPaste.trim() : undefined,
                  userAgent: importMode === "url" ? subUa : undefined,
                });
                if (ok) {
                  setSubName("");
                  setSubUrl("");
                  setSubUa("auto");
                  setSubPaste("");
                  setImportOpen(false);
                }
              } finally {
                setImporting(false);
              }
            }}
          >
            {importing ? "解析中..." : "立即导入"}
          </button>
        </div>
      </dialog>

      {/* Add Manual Node Dialog */}
      <dialog
        ref={addRef}
        aria-labelledby="add-proxy-title"
        {...({ closedby: "any" } as Record<string, string>)}
        onClose={() => setAddOpen(false)}
      >
        <div className="dialog-header">
          <h1 id="add-proxy-title" className="dialog-title">
            {dict.proxy.addManual}
          </h1>
          <button type="button" className="icon-btn" onClick={() => setAddOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="dialog-body">
          <div className="grid-2">
            <div className="form-group">
              <label className="form-label">节点名称</label>
              <input
                type="text"
                autoFocus
                className="input"
                style={{ width: "100%" }}
                placeholder="Clash / Local Node"
                value={nName}
                onChange={(e) => setNName(e.target.value)}
              />
            </div>
            <div className="form-group">
              <label className="form-label">协议</label>
              <select
                className="select"
                style={{ width: "100%" }}
                value={nProto}
                onChange={(e) => setNProto(e.target.value as OutboundProtocol)}
              >
                <option value="socks5">SOCKS5 (远程 DNS)</option>
                <option value="http">HTTP</option>
                <option value="https">HTTPS</option>
              </select>
            </div>
          </div>
          <div className="grid-2">
            <div className="form-group">
              <label className="form-label">主机地址</label>
              <input
                type="text"
                className="input mono"
                style={{ width: "100%" }}
                value={nHost}
                onChange={(e) => setNHost(e.target.value)}
              />
            </div>
            <div className="form-group">
              <label className="form-label">端口</label>
              <input
                type="number"
                className="input mono"
                style={{ width: "100%" }}
                value={nPort}
                onChange={(e) => setNPort(e.target.value)}
              />
            </div>
          </div>
          <div className="grid-2">
            <div className="form-group" style={{ marginBottom: 0 }}>
              <label className="form-label">用户名（可选）</label>
              <input
                type="text"
                className="input"
                style={{ width: "100%" }}
                value={nUser}
                onChange={(e) => setNUser(e.target.value)}
              />
            </div>
            <div className="form-group" style={{ marginBottom: 0 }}>
              <label className="form-label">密码（可选）</label>
              <input
                type="password"
                className="input"
                style={{ width: "100%" }}
                value={nPass}
                onChange={(e) => setNPass(e.target.value)}
              />
            </div>
          </div>
        </div>
        <div className="dialog-footer">
          <button type="button" className="btn" onClick={() => setAddOpen(false)}>
            {dict.stats.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!nHost.trim() || !Number(nPort)}
            onClick={async () => {
              const id = `px-${Date.now()}`;
              const profile: OutboundProxyProfile = {
                id,
                name: nName.trim() || `${nHost.trim()}:${Number(nPort)}`,
                protocol: nProto,
                host: nHost.trim(),
                port: Number(nPort),
                username: nUser.trim() || null,
                password: nPass || null,
                lastLatencyMs: null,
                lastError: null,
              };
              await patch({
                profiles: [...outbound.profiles, profile],
                selectedProfileId: id,
                selectedNodeId: null,
                mode: outbound.mode === "direct" ? "global" : outbound.mode,
              });
              setNName("");
              setNUser("");
              setNPass("");
              setAddOpen(false);
            }}
          >
            {dict.adBlocker.add}
          </button>
        </div>
      </dialog>
    </div>
  );
}
