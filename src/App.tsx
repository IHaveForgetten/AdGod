import { useCallback, useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import { getDict } from "./i18n";
import { useAdGod } from "./hooks/useAdGod";
import { useTheme } from "./hooks/useTheme";
import type { PageId } from "./types/ipc";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { ToastHost } from "./components/ToastHost";
import { HomePage } from "./pages/HomePage";
import { ProtectionPage } from "./pages/ProtectionPage";
import { StatisticsPage } from "./pages/StatisticsPage";
import { AppManagementPage } from "./pages/AppManagementPage";
import { FilteringLogPage } from "./pages/FilteringLogPage";
import { AdBlockerPage } from "./pages/AdBlockerPage";
import { StealthModePage } from "./pages/StealthModePage";
import { DnsProtectionPage } from "./pages/DnsProtectionPage";
import { ProxyPage } from "./pages/ProxyPage";
import { BrowsingSecurityPage } from "./pages/BrowsingSecurityPage";
import { ExtensionsPage } from "./pages/ExtensionsPage";
import { SettingsPage } from "./pages/SettingsPage";

export function App() {
  const [history, setHistory] = useState<PageId[]>(["home"]);
  const [historyIdx, setHistoryIdx] = useState(0);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const activePage = history[historyIdx];

  const navigate = useCallback(
    (page: PageId) => {
      setHistory((prev) => {
        if (prev[historyIdx] === page) return prev;
        const sliced = prev.slice(0, historyIdx + 1);
        return [...sliced, page];
      });
      setHistoryIdx((prev) => prev + 1);
    },
    [historyIdx]
  );

  const goBack = useCallback(() => {
    setHistoryIdx((i) => Math.max(0, i - 1));
  }, []);

  const goForward = useCallback(() => {
    setHistoryIdx((i) => Math.min(history.length - 1, i + 1));
  }, [history.length]);

  useEffect(() => {
    const onMouseUp = (e: MouseEvent) => {
      if (e.button === 3) {
        e.preventDefault();
        goBack();
      } else if (e.button === 4) {
        e.preventDefault();
        goForward();
      }
    };
    window.addEventListener("mouseup", onMouseUp);
    return () => window.removeEventListener("mouseup", onMouseUp);
  }, [goBack, goForward]);

  const rg = useAdGod(navigate);
  const { setTheme, osDark } = useTheme(rg.dashboard?.settings.general.theme ?? "system");
  const dict = getDict(rg.dashboard?.settings.general.language ?? "zh-CN");

  // Silent Clash API auto-sync when enabled
  useEffect(() => {
    if (rg.dashboard?.settings.outboundProxy.clashApi.enabled && !rg.clashSnapshot) {
      rg.syncClashApiProxies(true);
    }
  }, [rg.dashboard?.settings.outboundProxy.clashApi.enabled]);

  if (rg.loading || !rg.dashboard) {
    return (
      <div
        className="app-shell"
        style={{ alignItems: "center", justifyContent: "center" }}
      >
        <div className="ag-splash">
          <svg width="48" height="48" viewBox="0 0 32 32" fill="none">
            <path
              d="M16 2.5L4.5 7.2V15.4C4.5 22.8 9.4 28.1 16 29.5C22.6 28.1 27.5 22.8 27.5 15.4V7.2L16 2.5Z"
              fill="#67B279"
            />
            <path
              d="M11 16.2L14.5 19.6L21.5 12.6"
              stroke="#FFFFFF"
              strokeWidth="2.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <div style={{ fontSize: 18, fontWeight: 700, color: "var(--text-primary)" }}>
            AdGod
          </div>
          <div className="inline-row" style={{ fontSize: 13 }}>
            <Loader2 size={15} className="spin" style={{ color: "var(--accent)" }} />
            <span>{dict.home.startingApp}</span>
          </div>
        </div>
      </div>
    );
  }

  const snap = rg.dashboard;

  return (
    <div className="app-shell">
      <Sidebar
        dict={dict}
        activePage={activePage}
        protectedOn={snap.settings.protectionEnabled}
        proxyOn={snap.settings.outboundProxy.enabled}
        collapsed={sidebarCollapsed}
        onToggleCollapse={() => setSidebarCollapsed((c) => !c)}
        onSelect={navigate}
        onCheckUpdates={rg.updateAllFilters}
      />

      <div className="app-right">
        <TitleBar
          canGoBack={historyIdx > 0}
          canGoForward={historyIdx < history.length - 1}
          onBack={goBack}
          onForward={goForward}
        />

        <main className={`main-content${activePage === "home" ? " home-content" : ""}`}>
          {activePage === "home" && (
            <HomePage
              dict={dict}
              snapshot={snap}
              clashSnapshot={rg.clashSnapshot}
              protectionTransition={rg.protectionTransition}
              proxyTransition={rg.proxyTransition}
              onToggleProtection={rg.toggleProtection}
              onToggleProxy={rg.toggleProxy}
              onInstallCa={rg.installRootCa}
              onNavigate={navigate}
            />
          )}

          {activePage === "protection" && (
            <ProtectionPage
              dict={dict}
              snapshot={snap}
              clashSnapshot={rg.clashSnapshot}
              proxyTransition={rg.proxyTransition}
              onNavigate={navigate}
              onToggleAdBlock={rg.setAdBlockerEnabled}
              onToggleStealth={(v) =>
                rg.updateStealth({ ...snap.settings.stealth, enabled: v })
              }
              onToggleDns={(v) =>
                rg.updateDns({ ...snap.settings.dns, enabled: v })
              }
              onToggleSecurity={(v) =>
                rg.updateBrowsingSecurity({ ...snap.settings.browsingSecurity, enabled: v })
              }
              onToggleHttps={(v) =>
                rg.updateNetwork({ ...snap.settings.network, httpsFiltering: v })
              }
              onToggleProxy={rg.toggleProxy}
            />
          )}

          {activePage === "statistics" && (
            <StatisticsPage
              dict={dict}
              getStatistics={rg.getStatistics}
              onClearStats={rg.clearStatistics}
              onNavigate={navigate}
            />
          )}

          {activePage === "apps" && (
            <AppManagementPage
              dict={dict}
              apps={rg.apps}
              onRefresh={rg.refreshApps}
              onUpdateApp={rg.updateAppFiltering}
              onRemoveApp={rg.removeManagedApp}
            />
          )}

          {activePage === "filtering-log" && (
            <FilteringLogPage
              dict={dict}
              logs={rg.logs}
              paused={rg.logsPaused}
              onTogglePause={() => rg.setLogsPaused((p) => !p)}
              onClear={rg.clearLogs}
              onQuickRule={rg.addQuickRule}
              onBack={() => navigate("statistics")}
            />
          )}

          {activePage === "ad-blocker" && (
            <AdBlockerPage
              dict={dict}
              adBlocker={snap.settings.adBlocker}
              onSetEnabled={rg.setAdBlockerEnabled}
              onToggleSub={rg.toggleSubscription}
              onAddSub={rg.addSubscription}
              onRemoveSub={rg.removeSubscription}
              onUpdateAll={rg.updateAllFilters}
              onUpdateSingle={rg.updateSingleFilter}
              onSaveUserRules={rg.saveUserRules}
              onQuickRule={rg.addQuickRule}
              onSaveAllowlist={rg.saveAllowlist}
              onBack={() => navigate("protection")}
            />
          )}

          {activePage === "stealth" && (
            <StealthModePage
              dict={dict}
              stealth={snap.settings.stealth}
              onUpdate={rg.updateStealth}
              onBack={() => navigate("protection")}
            />
          )}

          {activePage === "dns" && (
            <DnsProtectionPage
              dict={dict}
              dns={snap.settings.dns}
              cacheStats={snap.dnsCache}
              totalDnsRules={snap.totalDnsRules}
              isElevated={snap.isElevated}
              onUpdate={rg.updateDns}
              onTestLatency={rg.testDnsLatency}
              onAddCustom={rg.addCustomDns}
              onClearCache={rg.clearDnsCache}
              onBindPort53={rg.applySystemDnsPort53}
              onRestoreDns={rg.restoreSystemDns}
              onBack={() => navigate("protection")}
            />
          )}

          {activePage === "proxy" && (
            <ProxyPage
              dict={dict}
              protectionEnabled={snap.settings.protectionEnabled}
              proxyTransition={rg.proxyTransition}
              outbound={snap.settings.outboundProxy}
              network={snap.settings.network}
              coreStatus={snap.coreStatus}
              clashSnapshot={rg.clashSnapshot}
              onToggleProxy={rg.toggleProxy}
              onUpdateOutbound={rg.updateOutboundProxy}
              onUpdateNetwork={rg.updateNetwork}
              onDetect={rg.detectLocalProxy}
              onTestProfile={rg.testOutboundProxy}
              onImportUri={rg.importProxyUri}
              onImportSubscription={rg.importProxySubscription}
              onRefreshSubscription={rg.refreshProxySubscription}
              onDeleteSubscription={rg.deleteProxySubscription}
              onDeleteNode={rg.deleteProxyNode}
              onSyncClash={rg.syncClashApiProxies}
              onSelectNode={rg.selectProxyNode}
              onTestNodeLatency={rg.testProxyNodeLatency}
              onBatchTestLatencies={rg.batchTestProxyLatencies}
              onSetClashMode={rg.setClashApiMode}
              onStartCore={rg.startManagedCore}
              onStopCore={rg.stopManagedCore}
            />
          )}

          {activePage === "browsing-security" && (
            <BrowsingSecurityPage
              dict={dict}
              security={snap.settings.browsingSecurity}
              onUpdate={rg.updateBrowsingSecurity}
              onUpdateThreatList={rg.updateThreatList}
              getTempBypasses={rg.getTempBypasses}
              removeTempBypass={rg.removeTempBypass}
              onBack={() => navigate("protection")}
            />
          )}

          {activePage === "extensions" && (
            <ExtensionsPage
              dict={dict}
              extensions={snap.settings.extensions}
              onToggle={rg.toggleExtension}
              onSave={rg.saveExtension}
              onInstallUrl={rg.installExtensionUrl}
              onDelete={rg.deleteExtension}
              onBack={() => navigate("protection")}
            />
          )}

          {activePage === "settings" && (
            <SettingsPage
              dict={dict}
              snapshot={snap}
              osDark={osDark}
              onSaveSettings={rg.saveSettings}
              onUpdateNetwork={rg.updateNetwork}
              onThemeChange={setTheme}
              onInstallCa={rg.installRootCa}
              onUninstallCa={rg.uninstallRootCa}
              onRegenerateCa={rg.regenerateRootCa}
              onExportCa={rg.exportRootCa}
              onSetFirefoxRoots={rg.setFirefoxEnterpriseRoots}
              onClearPinned={rg.clearPinnedBypass}
              onExportDiagnostics={rg.exportDiagnostics}
              onEmergencyResetProxy={rg.emergencyResetProxy}
            />
          )}
        </main>
      </div>

      <ToastHost toasts={rg.toasts} />
    </div>
  );
}
export default App;
