import { apiFetch, esc, toast } from "./api";
import { getLang, setLang, t } from "./i18n";
import {
  ICON_CLIENTS,
  ICON_DASHBOARD,
  ICON_DNS,
  ICON_FILTER,
  ICON_LOCK,
  ICON_LOG,
  ICON_LOGO,
  ICON_LOGOUT,
  ICON_MENU,
  ICON_SETTINGS,
  ICON_SUN_MOON,
} from "./icons";
import { renderClientsPage } from "./pages/clients";
import { renderDashboardPage } from "./pages/dashboard";
import { renderDnsPage } from "./pages/dns";
import { renderEncryptionPage } from "./pages/encryption";
import { renderFiltersPage } from "./pages/filters";
import { renderLoginPage } from "./pages/login";
import { renderQueryLogPage, stopQueryLogPolling } from "./pages/querylog";
import { renderSettingsPage } from "./pages/settings";
import { renderSetupPage } from "./pages/setup";
import type { AuthState, ServerStatus } from "./types";

type Route = "dashboard" | "querylog" | "filters" | "dns" | "clients" | "encryption" | "settings";

let currentRoute: Route = "dashboard";
let currentTheme = "system";
let statusCache: ServerStatus | null = null;
const root = document.getElementById("app")!;

function applyTheme(theme: string): void {
  currentTheme = theme || "system";
  const meta = document.querySelector('meta[name="color-scheme"]') as HTMLMetaElement | null;
  if (meta) {
    meta.content = currentTheme === "dark" ? "dark" : currentTheme === "light" ? "light" : "light dark";
  }
}

function routeTitle(r: Route): string {
  switch (r) {
    case "dashboard": return t("navDashboard");
    case "querylog": return t("navQueryLog");
    case "filters": return t("navFilters");
    case "dns": return t("navDns");
    case "clients": return t("navClients");
    case "encryption": return t("navEncryption");
    case "settings": return t("navSettings");
  }
}

async function renderAppShell(auth: AuthState): Promise<void> {
  try {
    statusCache = await apiFetch<ServerStatus>("/control/status");
  } catch (e: any) {
    if (e.status === 401) {
      renderLoginPage(root, () => boot());
      return;
    }
    toast(e.message, true);
    return;
  }

  const navItems: { id: Route; icon: string; label: string }[] = [
    { id: "dashboard", icon: ICON_DASHBOARD, label: t("navDashboard") },
    { id: "querylog", icon: ICON_LOG, label: t("navQueryLog") },
    { id: "filters", icon: ICON_FILTER, label: t("navFilters") },
    { id: "dns", icon: ICON_DNS, label: t("navDns") },
    { id: "clients", icon: ICON_CLIENTS, label: t("navClients") },
    { id: "encryption", icon: ICON_LOCK, label: t("navEncryption") },
    { id: "settings", icon: ICON_SETTINGS, label: t("navSettings") },
  ];

  root.innerHTML = `
    <div class="app-shell">
      <aside class="sidebar" id="sidebar">
        <div class="brand">
          ${ICON_LOGO}
          <span>AdGod</span>
          <span class="brand-badge">Home</span>
        </div>
        <nav class="nav-list">
          ${navItems
            .map(
              (n) => `<button class="nav-item ${currentRoute === n.id ? "active" : ""}" data-nav="${n.id}">${n.icon}<span>${esc(n.label)}</span></button>`
            )
            .join("")}
        </nav>
        <div class="sidebar-footer">
          <div>${esc(auth.name || "admin")} · v${esc(statusCache.version)}</div>
          <div class="row">
            <button class="btn btn-sm btn-ghost" id="btn-theme" title="Theme">${ICON_SUN_MOON}</button>
            <button class="btn btn-sm btn-ghost" id="btn-lang">${getLang() === "zh-CN" ? "EN" : "中"}</button>
            <button class="btn btn-sm btn-ghost" id="btn-logout" title="${esc(t("logout"))}">${ICON_LOGOUT}</button>
          </div>
        </div>
      </aside>
      <div class="main-area">
        <header class="topbar">
          <div class="topbar-left">
            <button class="btn btn-sm btn-ghost mobile-menu-btn" id="btn-menu">${ICON_MENU}</button>
            <h1 class="page-title" id="page-title">${esc(routeTitle(currentRoute))}</h1>
          </div>
          <div class="topbar-right">
            <span class="badge ${statusCache.protectionEnabled ? "badge-ok" : "badge-danger"}" id="top-status">
              ${esc(statusCache.protectionEnabled ? t("running") : t("paused"))}
            </span>
          </div>
        </header>
        <main class="content" id="page-content"></main>
      </div>
    </div>
  `;

  const content = root.querySelector("#page-content") as HTMLElement;
  const sidebar = root.querySelector("#sidebar") as HTMLElement;

  const navigate = async (r: Route, focusImport = false) => {
    stopQueryLogPolling();
    currentRoute = r;
    sidebar.classList.remove("open");
    root.querySelectorAll(".nav-item").forEach((el) => {
      el.classList.toggle("active", (el as HTMLElement).dataset.nav === r);
    });
    const titleEl = root.querySelector("#page-title");
    if (titleEl) titleEl.textContent = routeTitle(r);

    if (!statusCache) statusCache = await apiFetch<ServerStatus>("/control/status");
    const openOneClickImport = () => {
      navigate("settings", true);
    };
    const reloadStatus = async () => {
      statusCache = await apiFetch<ServerStatus>("/control/status");
      const badge = root.querySelector("#top-status");
      if (badge) {
        badge.className = `badge ${statusCache.protectionEnabled ? "badge-ok" : "badge-danger"}`;
        badge.textContent = statusCache.protectionEnabled ? t("running") : t("paused");
      }
      if (currentRoute === "dashboard") {
        await renderDashboardPage(content, statusCache, reloadStatus, openOneClickImport);
      }
    };

    switch (r) {
      case "dashboard":
        await renderDashboardPage(content, statusCache, reloadStatus, openOneClickImport);
        break;
      case "querylog":
        await renderQueryLogPage(content);
        break;
      case "filters":
        await renderFiltersPage(content);
        break;
      case "dns":
        await renderDnsPage(content);
        break;
      case "clients":
        await renderClientsPage(content, openOneClickImport);
        break;
      case "encryption":
        await renderEncryptionPage(content);
        break;
      case "settings":
        await renderSettingsPage(
          content,
          statusCache,
          (lang, theme) => {
            setLang(lang);
            applyTheme(theme);
            renderAppShell(auth);
          },
          focusImport
        );
        break;
    }
  };

  root.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => navigate((btn as HTMLElement).dataset.nav as Route));
  });
  root.querySelector("#btn-menu")?.addEventListener("click", () => sidebar.classList.toggle("open"));
  root.querySelector("#btn-theme")?.addEventListener("click", () => {
    const next = currentTheme === "system" ? "dark" : currentTheme === "dark" ? "light" : "system";
    applyTheme(next);
    apiFetch("/control/settings", { method: "POST", body: JSON.stringify({ theme: next }) }).catch(() => {});
  });
  root.querySelector("#btn-lang")?.addEventListener("click", () => {
    const next = getLang() === "zh-CN" ? "en-US" : "zh-CN";
    setLang(next);
    apiFetch("/control/settings", { method: "POST", body: JSON.stringify({ language: next }) }).catch(() => {});
    renderAppShell(auth);
  });
  root.querySelector("#btn-logout")?.addEventListener("click", async () => {
    stopQueryLogPolling();
    await apiFetch("/control/logout", { method: "POST" });
    renderLoginPage(root, () => boot());
  });

  await navigate(currentRoute);
}

async function boot(): Promise<void> {
  try {
    const auth = await apiFetch<AuthState>("/control/auth/me");
    setLang(auth.language || "zh-CN");
    applyTheme(auth.theme || "system");
    if (!auth.initialized) {
      await renderSetupPage(root, () => boot());
    } else if (!auth.authenticated) {
      renderLoginPage(root, () => boot());
    } else {
      await renderAppShell(auth);
    }
  } catch (e: any) {
    root.innerHTML = `<div class="center-page"><div class="notice err">Failed to connect to AdGod Home: ${esc(e.message)}</div></div>`;
  }
}

boot();
