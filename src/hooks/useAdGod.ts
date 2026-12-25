import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppSettings,
  BrowsingSecuritySettings,
  CertStatus,
  DashboardSnapshot,
  DnsServerPreset,
  DnsSettings,
  FilterCategory,
  FilterLogEvent,
  ManagedApp,
  NetworkSettings,
  OutboundProxySettings,
  PageId,
  StatisticsBundle,
  StealthSettings,
  TempBypassEntry,
  UserRuleEntry,
  UserScriptItem,
} from "../types/ipc";

export interface ToastMessage {
  id: number;
  text: string;
  kind: "ok" | "err" | "info";
}

export function useAdGod(onNavigate?: (page: PageId) => void) {
  const [dashboard, setDashboard] = useState<DashboardSnapshot | null>(null);
  const [logs, setLogs] = useState<FilterLogEvent[]>([]);
  const [logsPaused, setLogsPaused] = useState(false);
  const [apps, setApps] = useState<ManagedApp[]>([]);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [protectionTransition, setProtectionTransition] = useState<
    "enabling" | "disabling" | null
  >(null);
  const [loading, setLoading] = useState(true);

  const pushToast = useCallback((text: string, kind: "ok" | "err" | "info" = "ok") => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev.slice(-3), { id, text, kind }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const refreshDashboard = useCallback(async () => {
    try {
      const snap = await invoke<DashboardSnapshot>("get_dashboard_state");
      setDashboard(snap);
    } catch (e) {
      pushToast(String(e), "err");
    } finally {
      setLoading(false);
    }
  }, [pushToast]);

  const refreshApps = useCallback(async () => {
    try {
      const list = await invoke<ManagedApp[]>("get_managed_apps");
      setApps(list);
    } catch {
      // ignore
    }
  }, []);

  const refreshLogs = useCallback(async () => {
    try {
      const list = await invoke<FilterLogEvent[]>("get_filtering_logs", { limit: 600 });
      setLogs(list);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    refreshDashboard();
    refreshLogs();
    refreshApps();
  }, [refreshDashboard, refreshLogs, refreshApps]);

  useEffect(() => {
    const unlisteners: Array<() => void> = [];

    listen<FilterLogEvent[]>("filtering-log-batch", (event) => {
      if (logsPaused) return;
      const incoming = event.payload;
      if (!incoming || incoming.length === 0) return;
      setLogs((prev) => {
        const merged = [...incoming.reverse(), ...prev];
        return merged.length > 2000 ? merged.slice(0, 2000) : merged;
      });
    }).then((u) => unlisteners.push(u));

    listen<StatisticsBundle>("stats-tick", (event) => {
      setDashboard((prev) => (prev ? { ...prev, stats24h: event.payload } : prev));
    }).then((u) => unlisteners.push(u));

    listen<boolean>("protection-changed", () => {
      refreshDashboard();
    }).then((u) => unlisteners.push(u));

    listen<boolean>("filters-updated", () => {
      refreshDashboard();
      pushToast("Filters updated", "ok");
    }).then((u) => unlisteners.push(u));

    listen<boolean>("engine-ready", () => {
      refreshDashboard();
    }).then((u) => unlisteners.push(u));

    listen<boolean>("settings-synced", () => {
      refreshDashboard();
    }).then((u) => unlisteners.push(u));

    listen<boolean>("extension-clients-changed", () => {
      refreshDashboard();
    }).then((u) => unlisteners.push(u));

    listen<string>("navigate", (event) => {
      if (onNavigate) onNavigate(event.payload as PageId);
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((u) => u());
    };
  }, [logsPaused, onNavigate, pushToast, refreshDashboard]);

  const toggleProtection = useCallback(
    async (enabled: boolean) => {
      if (protectionTransition !== null) return;
      setProtectionTransition(enabled ? "enabling" : "disabling");
      try {
        const snap = await invoke<DashboardSnapshot>("toggle_protection", { enabled });
        setDashboard(snap);
        pushToast(enabled ? "系统保护已开启" : "系统保护已暂停", "ok");
      } catch (e) {
        pushToast(String(e), "err");
      } finally {
        setProtectionTransition(null);
      }
    },
    [protectionTransition, pushToast]
  );

  const saveSettings = useCallback(
    async (next: AppSettings) => {
      try {
        await invoke<AppSettings>("update_settings", { settings: next });
        await refreshDashboard();
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast, refreshDashboard]
  );

  const toggleSubscription = useCallback(
    async (id: string, enabled: boolean) => {
      const snap = await invoke<DashboardSnapshot>("toggle_subscription", { id, enabled });
      setDashboard(snap);
    },
    []
  );

  const addSubscription = useCallback(
    async (name: string, url: string, category: FilterCategory) => {
      try {
        const snap = await invoke<DashboardSnapshot>("add_subscription", { name, url, category });
        setDashboard(snap);
        pushToast("订阅已添加", "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const removeSubscription = useCallback(async (id: string) => {
    const snap = await invoke<DashboardSnapshot>("remove_subscription", { id });
    setDashboard(snap);
  }, []);

  const updateAllFilters = useCallback(async () => {
    const snap = await invoke<DashboardSnapshot>("update_all_filters");
    setDashboard(snap);
    pushToast("规则订阅检查完成", "ok");
  }, [pushToast]);

  const updateSingleFilter = useCallback(async (id: string) => {
    const snap = await invoke<DashboardSnapshot>("update_single_filter", { id });
    setDashboard(snap);
  }, []);

  const saveUserRules = useCallback(
    async (rules: UserRuleEntry[]) => {
      const snap = await invoke<DashboardSnapshot>("save_user_rules", { rules });
      setDashboard(snap);
      pushToast("用户规则已保存并热重载", "ok");
    },
    [pushToast]
  );

  const addQuickRule = useCallback(
    async (rule: string, comment?: string) => {
      try {
        const snap = await invoke<DashboardSnapshot>("add_quick_rule", {
          rule,
          comment: comment ?? null,
        });
        setDashboard(snap);
        pushToast("已添加规则并热重载引擎", "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const saveAllowlist = useCallback(
    async (allowlist: string[], inverted: boolean) => {
      const snap = await invoke<DashboardSnapshot>("save_allowlist", { allowlist, inverted });
      setDashboard(snap);
      pushToast("白名单已更新", "ok");
    },
    [pushToast]
  );

  const setAdBlockerEnabled = useCallback(async (enabled: boolean) => {
    const snap = await invoke<DashboardSnapshot>("set_ad_blocker_enabled", { enabled });
    setDashboard(snap);
  }, []);

  const updateStealth = useCallback(async (stealth: StealthSettings) => {
    const snap = await invoke<DashboardSnapshot>("update_stealth_settings", { stealth });
    setDashboard(snap);
  }, []);

  const updateBrowsingSecurity = useCallback(
    async (browsingSecurity: BrowsingSecuritySettings) => {
      const snap = await invoke<DashboardSnapshot>("update_browsing_security", {
        browsingSecurity,
      });
      setDashboard(snap);
    },
    []
  );

  const updateThreatList = useCallback(async () => {
    try {
      const snap = await invoke<DashboardSnapshot>("update_threat_list");
      setDashboard(snap);
      pushToast("威胁库已更新", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const getTempBypasses = useCallback(
    () => invoke<TempBypassEntry[]>("get_temp_bypasses"),
    []
  );

  const removeTempBypass = useCallback(
    (domain: string) => invoke<TempBypassEntry[]>("remove_temp_bypass", { domain }),
    []
  );

  const updateDns = useCallback(async (dns: DnsSettings) => {
    const snap = await invoke<DashboardSnapshot>("update_dns_settings", { dns });
    setDashboard(snap);
  }, []);

  const testDnsLatency = useCallback(
    async (serverId: string) => {
      try {
        const ms = await invoke<number>("test_dns_latency", { serverId });
        await refreshDashboard();
        return ms;
      } catch (e) {
        pushToast(`测速失败: ${e}`, "err");
        return null;
      }
    },
    [pushToast, refreshDashboard]
  );

  const addCustomDns = useCallback(
    async (server: DnsServerPreset) => {
      const snap = await invoke<DashboardSnapshot>("add_custom_dns_server", { server });
      setDashboard(snap);
      pushToast("已添加自定义 DNS", "ok");
    },
    [pushToast]
  );

  const clearDnsCache = useCallback(async () => {
    await invoke("clear_dns_cache");
    await refreshDashboard();
    pushToast("DNS 缓存已清空", "ok");
  }, [pushToast, refreshDashboard]);

  const applySystemDnsPort53 = useCallback(async () => {
    try {
      const snap = await invoke<DashboardSnapshot>("apply_system_dns_port53");
      setDashboard(snap);
      pushToast("系统网卡 DNS 已指向 127.0.0.1:53", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const restoreSystemDns = useCallback(async () => {
    try {
      const snap = await invoke<DashboardSnapshot>("restore_system_dns");
      setDashboard(snap);
      pushToast("系统网卡 DNS 已恢复 DHCP", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const installRootCa = useCallback(async () => {
    try {
      const cert = await invoke<CertStatus>("install_root_ca");
      setDashboard((prev) => (prev ? { ...prev, certStatus: cert } : prev));
      pushToast(cert.installed ? "根 CA 证书安装成功！" : "安装未完成", cert.installed ? "ok" : "err");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const uninstallRootCa = useCallback(async () => {
    try {
      const cert = await invoke<CertStatus>("uninstall_root_ca");
      setDashboard((prev) => (prev ? { ...prev, certStatus: cert } : prev));
      pushToast("根 CA 证书已卸载", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const regenerateRootCa = useCallback(async () => {
    try {
      const cert = await invoke<CertStatus>("regenerate_root_ca");
      setDashboard((prev) => (prev ? { ...prev, certStatus: cert } : prev));
      pushToast("已重新生成 Root CA（请重新安装以信任）", "info");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const exportRootCa = useCallback(
    async (targetPath: string) => {
      try {
        await invoke("export_root_ca", { targetPath });
        pushToast(`已导出至 ${targetPath}`, "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const setFirefoxEnterpriseRoots = useCallback(
    async (enabled: boolean) => {
      try {
        const cert = await invoke<CertStatus>("set_firefox_enterprise_roots", { enabled });
        setDashboard((prev) => (prev ? { ...prev, certStatus: cert } : prev));
        pushToast(
          enabled
            ? "已启用 Firefox 自动信任 Windows 根证书（重启 Firefox 生效）"
            : "已关闭 Firefox 根证书自动信任策略",
          "ok"
        );
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const clearPinnedBypass = useCallback(async () => {
    try {
      const next = await invoke<string[]>("clear_pinned_bypass");
      setDashboard((prev) => (prev ? { ...prev, pinnedHosts: next } : prev));
      pushToast("已清空自动透传列表", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const updateNetwork = useCallback(
    async (network: NetworkSettings) => {
      const snap = await invoke<DashboardSnapshot>("update_network_settings", { network });
      setDashboard(snap);
    },
    []
  );

  const emergencyResetProxy = useCallback(async () => {
    try {
      const snap = await invoke<DashboardSnapshot>("emergency_reset_proxy");
      setDashboard(snap);
      pushToast("Windows 系统代理已紧急重置为直连", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const updateOutboundProxy = useCallback(
    async (outboundProxy: OutboundProxySettings) => {
      try {
        const snap = await invoke<DashboardSnapshot>("update_outbound_proxy", { outboundProxy });
        setDashboard(snap);
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const detectLocalProxy = useCallback(async () => {
    try {
      const found = await invoke<string | null>("detect_local_proxy");
      await refreshDashboard();
      if (found) pushToast(`检测到本机代理: ${found}（已自动串联防冲突）`, "ok");
      else pushToast("未检测到运行中的其他本机代理", "info");
      return found;
    } catch (e) {
      pushToast(String(e), "err");
      return null;
    }
  }, [pushToast, refreshDashboard]);

  const testUpstreamProxy = useCallback(
    async (uri: string) => {
      try {
        const ms = await invoke<number>("test_upstream_proxy", { uri });
        pushToast(`上游代理连通正常：${ms} ms`, "ok");
        return ms;
      } catch (e) {
        pushToast(`上游代理测试失败: ${e}`, "err");
        return null;
      }
    },
    [pushToast]
  );

  const updateAppFiltering = useCallback(
    async (exeName: string, exePath: string, filterTraffic: boolean, filterHttps: boolean) => {
      const list = await invoke<ManagedApp[]>("update_app_filtering", {
        exeName,
        exePath,
        filterTraffic,
        filterHttps,
      });
      setApps(list);
    },
    []
  );

  const removeManagedApp = useCallback(async (exeName: string) => {
    const list = await invoke<ManagedApp[]>("remove_managed_app", { exeName });
    setApps(list);
  }, []);

  const toggleExtension = useCallback(
    async (id: string, enabled: boolean) => {
      const list = await invoke<UserScriptItem[]>("toggle_extension", { id, enabled });
      setDashboard((prev) =>
        prev ? { ...prev, settings: { ...prev.settings, extensions: list } } : prev
      );
    },
    []
  );

  const saveExtension = useCallback(
    async (id: string | null, code: string, enabled: boolean) => {
      const list = await invoke<UserScriptItem[]>("save_extension", { id, code, enabled });
      setDashboard((prev) =>
        prev ? { ...prev, settings: { ...prev.settings, extensions: list } } : prev
      );
      pushToast("扩展脚本已保存", "ok");
    },
    [pushToast]
  );

  const installExtensionUrl = useCallback(
    async (url: string) => {
      try {
        const list = await invoke<UserScriptItem[]>("install_extension_url", { url });
        setDashboard((prev) =>
          prev ? { ...prev, settings: { ...prev.settings, extensions: list } } : prev
        );
        pushToast("已从 URL 安装扩展", "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const deleteExtension = useCallback(async (id: string) => {
    const list = await invoke<UserScriptItem[]>("delete_extension", { id });
    setDashboard((prev) =>
      prev ? { ...prev, settings: { ...prev.settings, extensions: list } } : prev
    );
  }, []);

  const clearLogs = useCallback(async () => {
    await invoke("clear_filtering_logs");
    setLogs([]);
  }, []);

  const getStatistics = useCallback(
    (range: string) => invoke<StatisticsBundle>("get_statistics", { range }),
    []
  );

  const clearStatistics = useCallback(async () => {
    await invoke("clear_statistics");
    await refreshDashboard();
    pushToast("统计数据已清空", "ok");
  }, [pushToast, refreshDashboard]);

  const openLocalPath = useCallback(
    async (path: string, selectFile = false) => {
      try {
        await invoke("open_local_path", { path, selectFile });
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const exportDiagnostics = useCallback(
    async (targetPath: string) => {
      try {
        await invoke("export_diagnostics", { targetPath });
        pushToast(`诊断包已导出至 ${targetPath}`, "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  return {
    dashboard,
    loading,
    protectionTransition,
    logs,
    logsPaused,
    setLogsPaused,
    apps,
    toasts,
    pushToast,
    refreshDashboard,
    refreshApps,
    refreshLogs,
    toggleProtection,
    saveSettings,
    toggleSubscription,
    addSubscription,
    removeSubscription,
    updateAllFilters,
    updateSingleFilter,
    saveUserRules,
    addQuickRule,
    saveAllowlist,
    setAdBlockerEnabled,
    updateStealth,
    updateBrowsingSecurity,
    updateThreatList,
    getTempBypasses,
    removeTempBypass,
    updateDns,
    testDnsLatency,
    addCustomDns,
    clearDnsCache,
    applySystemDnsPort53,
    restoreSystemDns,
    installRootCa,
    uninstallRootCa,
    regenerateRootCa,
    exportRootCa,
    setFirefoxEnterpriseRoots,
    clearPinnedBypass,
    updateNetwork,
    emergencyResetProxy,
    updateOutboundProxy,
    detectLocalProxy,
    testUpstreamProxy,
    updateAppFiltering,
    removeManagedApp,
    toggleExtension,
    saveExtension,
    installExtensionUrl,
    deleteExtension,
    clearLogs,
    getStatistics,
    clearStatistics,
    openLocalPath,
    exportDiagnostics,
  };
}
