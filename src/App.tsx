import { useCallback, useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import { getDict } from "./i18n";
import { useAdGod } from "./hooks/useAdGod";
import { useTheme } from "./hooks/useTheme";
import type { PageId } from "./types/ipc";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { ToastHost } from "./components/ToastHost";
import { OnboardingWizard } from "./components/OnboardingWizard";
import { HomeImportDialog } from "./components/HomeImportDialog";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { HomePage } from "./pages/HomePage";
import { ProtectionPage } from "./pages/ProtectionPage";
import { StatisticsPage } from "./pages/StatisticsPage";
import { AppManagementPage } from "./pages/AppManagementPage";
import { FilteringLogPage } from "./pages/FilteringLogPage";
import { AdBlockerPage } from "./pages/AdBlockerPage";
import { StealthModePage } from "./pages/StealthModePage";
import { DnsProtectionPage } from "./pages/DnsProtectionPage";
import { BrowsingSecurityPage } from "./pages/BrowsingSecurityPage";
import { ExtensionsPage } from "./pages/ExtensionsPage";
import { SettingsPage } from "./pages/SettingsPage";

export function App() {
  const [nav, setNav] = useState<{ history: PageId[]; idx: number }>({
    history: ["home"],
    idx: 0,
  });
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [wizardForcedOpen, setWizardForcedOpen] = useState(false);
  const [wizardDismissed, setWizardDismissed] = useState(false);

  const safeIdx = Math.min(Math.max(nav.idx, 0), Math.max(nav.history.length - 1, 0));
  const activePage: PageId = nav.history[safeIdx] ?? "home";

  const navigate = useCallback((page: PageId) => {
    setNav((prev) => {
      const curIdx = Math.min(Math.max(prev.idx, 0), Math.max(prev.history.length - 1, 0));
      if (prev.history[curIdx] === page) {
        return curIdx === prev.idx ? prev : { ...prev, idx: curIdx };
      }
      const sliced = prev.history.slice(0, curIdx + 1);
      return { history: [...sliced, page], idx: sliced.length };
    });
  }, []);

  const resetToHome = useCallback(() => {
    setNav({ history: ["home"], idx: 0 });
  }, []);

  const goBack = useCallback(() => {
    setNav((prev) => {
      const curIdx = Math.min(Math.max(prev.idx, 0), Math.max(prev.history.length - 1, 0));
      return curIdx > 0 ? { ...prev, idx: curIdx - 1 } : prev;
    });
  }, []);

  const goForward = useCallback(() => {
    setNav((prev) => {
      const curIdx = Math.min(Math.max(prev.idx, 0), Math.max(prev.history.length - 1, 0));
      return curIdx < prev.history.length - 1 ? { ...prev, idx: curIdx + 1 } : prev;
    });
  }, []);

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
          {rg.initError && !rg.loading ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                gap: 10,
                maxWidth: 420,
                textAlign: "center",
              }}
            >
              <div style={{ fontSize: 13, color: "var(--danger)", wordBreak: "break-word" }}>
                {rg.initError}
              </div>
              <div className="inline-row" style={{ gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => void rg.refreshDashboard(true)}
                >
                  重试 / Retry
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => window.location.reload()}
                >
                  重新加载 / Reload
                </button>
              </div>
            </div>
          ) : (
            <div className="inline-row" style={{ fontSize: 13 }}>
              <Loader2 size={15} className="spin" style={{ color: "var(--accent)" }} />
              <span>{dict.home.startingApp}</span>
            </div>
          )}
        </div>
        <ToastHost toasts={rg.toasts} />
      </div>
    );
  }

  const snap = rg.dashboard;
  const showOnboarding =
    wizardForcedOpen || (!wizardDismissed && !snap.settings.general.onboardingCompleted);

  if (showOnboarding) {
    return (
      <div className="app-shell">
        <div className="app-right">
          <TitleBar
            canGoBack={false}
            canGoForward={false}
            onBack={() => {}}
            onForward={() => {}}
          />
          <OnboardingWizard
            snapshot={snap}
            osDark={osDark}
            protectionTransition={rg.protectionTransition}
            onThemeChange={setTheme}
            onSaveSettings={rg.saveSettings}
            onUpdateNetwork={rg.updateNetwork}
            onUpdateOutbound={rg.updateOutboundProxy}
            onToggleProtection={rg.toggleProtection}
            onInstallCa={rg.installRootCa}
            onSetFirefoxRoots={rg.setFirefoxEnterpriseRoots}
            onDetectProxy={rg.detectLocalProxy}
            onDownloadWinDivert={rg.downloadWinDivertDriver}
            onRelaunchAdmin={rg.relaunchAsAdmin}
            onConfigureAutostart={rg.configureAutostart}
            onUpdateAllFilters={rg.updateAllFilters}
            onOpenLocalPath={rg.openLocalPath}
            onClose={() => {
              setWizardForcedOpen(false);
              setWizardDismissed(true);
              resetToHome();
            }}
          />
        </div>
        <HomeImportDialog
          dict={dict}
          profile={rg.homeImportProfile}
          onProbe={rg.probeAdGodHome}
          onApply={rg.applyHomeImport}
          onClose={rg.dismissHomeImport}
        />
        <ToastHost toasts={rg.toasts} />
      </div>
    );
  }

  return (
    <div className="app-shell">
      <Sidebar
        dict={dict}
        activePage={activePage}
        protectedOn={snap.settings.protectionEnabled}
        collapsed={sidebarCollapsed}
        onToggleCollapse={() => setSidebarCollapsed((c) => !c)}
        onSelect={navigate}
        onCheckUpdates={rg.updateAllFilters}
      />

      <div className="app-right">
        <TitleBar
          canGoBack={safeIdx > 0}
          canGoForward={safeIdx < nav.history.length - 1}
          onBack={goBack}
          onForward={goForward}
        />

        <main className={`main-content${activePage === "home" ? " home-content" : ""}`}>
          <ErrorBoundary onResetHome={resetToHome}>
          {activePage === "home" && (
            <HomePage
              dict={dict}
              snapshot={snap}
              protectionTransition={rg.protectionTransition}
              onToggleProtection={rg.toggleProtection}
              onInstallCa={rg.installRootCa}
              onRelaunchAdmin={rg.relaunchAsAdmin}
              onNavigate={navigate}
            />
          )}

          {activePage === "protection" && (
            <ProtectionPage
              dict={dict}
              snapshot={snap}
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
              onOpenLocalPath={rg.openLocalPath}
              onNotify={rg.pushToast}
            />
          )}

          {activePage === "statistics" && (
            <StatisticsPage
              dict={dict}
              liveStats24h={snap.stats24h}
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
              autoUpdateHours={snap.settings.general.autoUpdateFiltersHours}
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
              onProbeAdGodHome={rg.probeAdGodHome}
              onOpenHomeImport={rg.openHomeImportFromRaw}
              onClearCache={rg.clearDnsCache}
              onBindPort53={rg.applySystemDnsPort53}
              onRestoreDns={rg.restoreSystemDns}
              onBack={() => navigate("protection")}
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
              onUpdateOutbound={rg.updateOutboundProxy}
              onDetectProxy={rg.detectLocalProxy}
              onTestUpstream={rg.testUpstreamProxy}
              onThemeChange={setTheme}
              onInstallCa={rg.installRootCa}
              onUninstallCa={rg.uninstallRootCa}
              onRegenerateCa={rg.regenerateRootCa}
              onExportCa={rg.exportRootCa}
              onSetFirefoxRoots={rg.setFirefoxEnterpriseRoots}
              onClearPinned={rg.clearPinnedBypass}
              onDownloadWinDivert={rg.downloadWinDivertDriver}
              onRelaunchAdmin={rg.relaunchAsAdmin}
              onConfigureAutostart={rg.configureAutostart}
              onRerunOnboarding={() => {
                setWizardDismissed(false);
                setWizardForcedOpen(true);
              }}
              onExportDiagnostics={rg.exportDiagnostics}
              onExportPortableConfig={rg.exportPortableConfigV1}
              onImportPortableConfig={rg.importPortableConfigV1}
              onOpenHomeImport={rg.openHomeImportFromRaw}
              onEmergencyResetProxy={rg.emergencyResetProxy}
              onSaveWebDav={rg.updateWebDavSettings}
              onTestWebDav={rg.testWebDavConnection}
              onWebDavBackupNow={rg.webDavBackupNow}
              onWebDavListBackups={rg.webDavListBackups}
              onWebDavRestoreBackup={rg.webDavRestoreBackup}
              onWebDavDeleteBackup={rg.webDavDeleteBackup}
              onWebDavSyncNow={rg.webDavSyncNow}
              onWebDavResetSyncBaseline={rg.webDavResetSyncBaseline}
            />
          )}
          </ErrorBoundary>
        </main>
      </div>

      <HomeImportDialog
        dict={dict}
        profile={rg.homeImportProfile}
        onProbe={rg.probeAdGodHome}
        onApply={rg.applyHomeImport}
        onClose={rg.dismissHomeImport}
      />
      <ToastHost toasts={rg.toasts} />
    </div>
  );
}
export default App;
