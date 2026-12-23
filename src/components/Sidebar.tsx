import { useState } from "react";
import {
  Home,
  ShieldCheck,
  PieChart,
  LayoutGrid,
  Settings,
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  Waypoints,
} from "lucide-react";
import type { Dict } from "../i18n/zh-CN";
import type { PageId } from "../types/ipc";

interface SidebarProps {
  dict: Dict;
  activePage: PageId;
  protectedOn: boolean;
  proxyOn: boolean;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onSelect: (page: PageId) => void;
  onCheckUpdates: () => Promise<void>;
}

const PROTECTION_SUBPAGES: PageId[] = [
  "protection",
  "ad-blocker",
  "stealth",
  "dns",
  "browsing-security",
  "extensions",
];

const STATS_SUBPAGES: PageId[] = ["statistics", "filtering-log"];

export function Sidebar({
  dict,
  activePage,
  protectedOn,
  proxyOn,
  collapsed,
  onToggleCollapse,
  onSelect,
  onCheckUpdates,
}: SidebarProps) {
  const [updating, setUpdating] = useState(false);

  const items: Array<{ id: PageId; label: string; icon: typeof Home; match: PageId[] }> = [
    { id: "home", label: dict.nav.home, icon: Home, match: ["home"] },
    {
      id: "protection",
      label: dict.nav.protection,
      icon: ShieldCheck,
      match: PROTECTION_SUBPAGES,
    },
    { id: "proxy", label: dict.nav.proxy, icon: Waypoints, match: ["proxy"] },
    { id: "statistics", label: dict.nav.statistics, icon: PieChart, match: STATS_SUBPAGES },
    { id: "apps", label: dict.nav.apps, icon: LayoutGrid, match: ["apps"] },
    { id: "settings", label: dict.nav.settings, icon: Settings, match: ["settings"] },
  ];

  const handleUpdateClick = async () => {
    if (updating) return;
    setUpdating(true);
    try {
      await onCheckUpdates();
    } finally {
      setUpdating(false);
    }
  };

  return (
    <aside className={`sidebar${collapsed ? " collapsed" : ""}`} aria-label="Main navigation">
      <div className="sidebar-brand" data-tauri-drag-region>
        <svg
          className="brand-shield-svg"
          viewBox="0 0 32 32"
          fill="none"
          data-tauri-drag-region
        >
          <path
            d="M16 2.5L4.5 7.2V15.4C4.5 22.8 9.4 28.1 16 29.5C22.6 28.1 27.5 22.8 27.5 15.4V7.2L16 2.5Z"
            fill={protectedOn ? "#67B279" : "#8A9099"}
          />
          <path
            d="M11 16.2L14.5 19.6L21.5 12.6"
            stroke="#FFFFFF"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
        {!collapsed && (
          <span className="brand-wordmark" data-tauri-drag-region>
            {dict.appName}
          </span>
        )}
      </div>

      <nav className="sidebar-nav">
        {items.map((item) => {
          const Icon = item.icon;
          const active = item.match.includes(activePage);
          return (
            <button
              key={item.id}
              type="button"
              className={`nav-item${active ? " active" : ""}`}
              aria-current={active ? "page" : undefined}
              title={collapsed ? item.label : undefined}
              onClick={() => onSelect(item.id)}
            >
              <Icon size={19} strokeWidth={1.85} className="nav-icon" />
              {!collapsed && <span className="nav-label">{item.label}</span>}
              {!collapsed && item.id === "proxy" && proxyOn && (
                <span className="nav-dot" aria-label="Proxy enabled" />
              )}
            </button>
          );
        })}

        <button
          type="button"
          className="nav-item"
          title={collapsed ? dict.nav.checkUpdates : undefined}
          onClick={handleUpdateClick}
          disabled={updating}
        >
          <RefreshCw
            size={18}
            strokeWidth={1.85}
            className={`nav-icon${updating ? " spin" : ""}`}
          />
          {!collapsed && <span className="nav-label">{dict.nav.checkUpdates}</span>}
        </button>
      </nav>

      <button
        type="button"
        className="sidebar-collapse-btn"
        aria-label={collapsed ? dict.nav.expand : dict.nav.hide}
        title={collapsed ? dict.nav.expand : dict.nav.hide}
        onClick={onToggleCollapse}
      >
        {collapsed ? <ChevronRight size={17} /> : <ChevronLeft size={17} />}
        {!collapsed && <span>{dict.nav.hide}</span>}
      </button>
    </aside>
  );
}
