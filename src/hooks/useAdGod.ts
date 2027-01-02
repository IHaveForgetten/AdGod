import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AdGodHomeProbeResult,
  ApplyHomeImportRequest,
  ApplyHomeImportResult,
  AppSettings,
  BrowsingSecuritySettings,
  CertStatus,
  DashboardSnapshot,
  DnsServerPreset,
  DnsSettings,
  FilterCategory,
  FilterLogEvent,
  HomeImportProfile,
  ManagedApp,
  NetworkSettings,
  OutboundProxySettings,
  PageId,
  PortableConfigImportResult,
  StatisticsBundle,
  StealthSettings,
  TempBypassEntry,
  UserRuleEntry,
  UserScriptItem,
  WebDavBackupEntry,
  WebDavBackupResult,
  WebDavDeleteResult,
  WebDavRestoreResult,
  WebDavSettings,
  WebDavSyncResult,
  WebDavTestResult,
  WinDivertStatus,
} from "../types/ipc";

const LOG_LIMIT = 2000;

function mergeLogs(newer: FilterLogEvent[], older: FilterLogEvent[]) {
  const seen = new Set<string>();
  const result: FilterLogEvent[] = [];
  for (const item of [...newer, ...older]) {
    if (seen.has(item.id)) continue;
    seen.add(item.id);
    result.push(item);
    if (result.length === LOG_LIMIT) break;
  }
  return result;
}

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
  const [homeImportProfile, setHomeImportProfile] = useState<HomeImportProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [initError, setInitError] = useState<string | null>(null);

  const pushToast = useCallback((text: string, kind: "ok" | "err" | "info" = "ok") => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev.slice(-3), { id, text, kind }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const refreshDashboard = useCallback(async (withRetry = false): Promise<boolean> => {
    const delays = withRetry ? [0, 300, 600, 1200, 2000, 3000] : [0];
    let lastErr = "";
    for (const delay of delays) {
      if (delay > 0) {
        await new Promise((resolve) => window.setTimeout(resolve, delay));
      }
      try {
        const snap = await invoke<DashboardSnapshot>("get_dashboard_state");
        setDashboard(snap);
        setInitError(null);
        setLoading(false);
        return true;
      } catch (e) {
        lastErr = String(e);
      }
    }
    setInitError(lastErr || "无法连接 AdGod 后台服务");
    if (!withRetry) {
      pushToast(lastErr, "err");
    }
    setLoading(false);
    return false;
  }, [pushToast]);

  const refreshApps = useCallback(async () => {
    try {
      const list = await invoke<ManagedApp[]>("get_managed_apps");
      setApps(list);
    } catch {
      // ignore
    }
  }, []);

  const paused = useRef(logsPaused);
  useEffect(() => { paused.current = logsPaused; }, [logsPaused]);

  const refreshLogs = useCallback(async () => {
    try {
      const list = await invoke<FilterLogEvent[]>("get_filtering_logs", { limit: LOG_LIMIT });
      // Live batches can arrive while the initial snapshot crosses IPC.
      setLogs((prev) => mergeLogs(prev, list));
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const openHomeImportFromRaw = useCallback(
    async (raw: string) => {
      try {
        const parsed = await invoke<HomeImportProfile>("parse_home_import_payload", { raw });
        setHomeImportProfile(parsed);
        return true;
      } catch (e) {
        pushToast(`导入链接解析失败: ${e}`, "err");
        return false;
      }
    },
    [pushToast]
  );

  const dismissHomeImport = useCallback(async () => {
    setHomeImportProfile(null);
    try {
      await invoke("clear_pending_home_import");
    } catch {
      // ignore
    }
  }, []);

  const applyHomeImport = useCallback(
    async (request: ApplyHomeImportRequest) => {
      const res = await invoke<ApplyHomeImportResult>("apply_home_import_profile", { request });
      setDashboard(res.dashboard);
      setHomeImportProfile(null);
      if (res.syncError) {
        pushToast(
          `已启用 AdGod Home DNS，但规则同步失败: ${res.syncError}`,
          "info"
        );
      } else if (res.syncedConfig && res.syncSummary) {
        const s = res.syncSummary;
        pushToast(
          `已接入 AdGod Home 并同步规则（DNS规则 +${s.dnsUserRulesAdded}，DNS列表 +${s.dnsFiltersAdded}，用户规则 +${s.userRulesAdded}，白名单 +${s.allowlistAdded}）`,
          "ok"
        );
      } else {
        pushToast("已导入并启用 AdGod Home 上游 DNS", "ok");
      }
      return res;
    },
    [pushToast]
  );

  const exportPortableConfigV1 = useCallback(
    async (targetPath: string) => {
      try {
        await invoke("export_portable_config_v1", { targetPath });
        pushToast(`已导出跨端配置至 ${targetPath}`, "ok");
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

  const importPortableConfigV1 = useCallback(
    async (rawJson: string) => {
      try {
        const res = await invoke<PortableConfigImportResult>("import_portable_config_v1", {
          rawJson,
        });
        setDashboard(res.dashboard);
        const s = res.summary;
        const skippedNote =
          s.dnsUpstreamsSkipped > 0 ? `，跳过不兼容上游 ${s.dnsUpstreamsSkipped}` : "";
        pushToast(
          `跨端配置已合并（订阅 +${s.subscriptionsAdded}，规则 +${s.userRulesAdded}，白名单 +${s.allowlistAdded}，DNS上游 +${s.dnsUpstreamsAdded}，DNS规则 +${s.dnsUserRulesAdded}${skippedNote}）`,
          "ok"
        );
        return res;
      } catch (e) {
        pushToast(String(e), "err");
        return null;
      }
    },
    [pushToast]
  );

  useEffect(() => {
    invoke("mark_frontend_ready").catch(() => {
      // ignore in browser preview
    });
    void refreshDashboard(true);
    refreshApps();
    invoke<string | null>("get_pending_home_import")
      .then((pending) => {
        if (pending && pending.trim()) {
          openHomeImportFromRaw(pending);
        }
      })
      .catch(() => {
        // ignore
      });
  }, [refreshDashboard, refreshApps, openHomeImportFromRaw]);

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const register = (unlisten: () => void) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    };

    listen<FilterLogEvent[]>("filtering-log-batch", (event) => {
      if (disposed || paused.current || !event.payload.length) return;
      const incoming = [...event.payload].reverse();
      setLogs((prev) => mergeLogs(incoming, prev));
    }).then((unlisten) => {
      register(unlisten);
      if (!disposed) void refreshLogs();
    });

    listen<StatisticsBundle>("stats-tick", (event) => {
      setDashboard((prev) => (prev ? { ...prev, stats24h: event.payload } : prev));
    }).then(register);

    listen<boolean>("protection-changed", () => {
      refreshDashboard();
    }).then(register);

    listen<boolean>("filters-updated", () => {
      refreshDashboard();
      pushToast("Filters updated", "ok");
    }).then(register);

    listen<boolean>("engine-ready", () => {
      refreshDashboard();
    }).then(register);

    listen<boolean>("settings-synced", () => {
      refreshDashboard();
    }).then(register);

    listen<boolean>("settings-updated", () => {
      refreshDashboard();
    }).then(register);

    listen<boolean>("extension-clients-changed", () => {
      refreshDashboard();
    }).then(register);

    const navigatePending = async () => {
      if (disposed) return;
      const page = await invoke<PageId | null>("take_navigation");
      if (!disposed && page) onNavigate?.(page);
    };
    listen("navigation-pending", navigatePending).then((unlisten) => {
      register(unlisten);
      void navigatePending();
    });

    listen<string>("adgod-home-import", (event) => {
      if (event.payload && event.payload.trim()) {
        openHomeImportFromRaw(event.payload);
      }
    }).then(register);

    listen<boolean>("window-shown", () => {
      invoke("mark_frontend_ready").catch(() => {});
      void refreshDashboard(false);
    }).then(register);

    return () => {
      disposed = true;
      unlisteners.forEach((u) => u());
    };
  }, [onNavigate, pushToast, refreshDashboard, refreshLogs, openHomeImportFromRaw]);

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

  const probeAdGodHome = useCallback(
    async (address: string, apiToken: string, allowInsecureTls: boolean) => {
      try {
        const res = await invoke<AdGodHomeProbeResult>("probe_adgod_home", {
          address,
          apiToken: apiToken.trim() || null,
          allowInsecureTls,
        });
        pushToast(`已检测到 ${res.name} v${res.version}`, "ok");
        return res;
      } catch (e) {
        pushToast(String(e), "err");
        return null;
      }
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

  const detectLocalProxy = useCallback(async (silent = false) => {
    try {
      const found = await invoke<string | null>("detect_local_proxy");
      await refreshDashboard();
      if (!silent) {
        if (found) pushToast(`检测到本机代理: ${found}（已自动串联防冲突）`, "ok");
        else pushToast("未检测到运行中的其他本机代理", "info");
      }
      return found;
    } catch (e) {
      if (!silent) pushToast(String(e), "err");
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

  const downloadWinDivertDriver = useCallback(async () => {
    try {
      const wd = await invoke<WinDivertStatus>("download_windivert_driver");
      setDashboard((prev) => (prev ? { ...prev, windivertStatus: wd } : prev));
      pushToast("WinDivert 官方签名驱动已下载就绪", "ok");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

  const relaunchAsAdmin = useCallback(async () => {
    try {
      await invoke("relaunch_as_admin");
    } catch (e) {
      pushToast(String(e), "err");
    }
  }, [pushToast]);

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

  const configureAutostart = useCallback(
    async (enabled: boolean, elevated: boolean) => {
      try {
        const snap = await invoke<DashboardSnapshot>("configure_autostart", {
          enabled,
          elevated,
        });
        setDashboard(snap);
        pushToast(
          enabled
            ? snap.autostartElevated
              ? "已开启管理员提权开机自启动（支持 WinDivert）"
              : "已开启开机自启动"
            : "已关闭开机自启动",
          "ok"
        );
      } catch (e) {
        pushToast(String(e), "err");
      }
    },
    [pushToast]
  );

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

  const updateWebDavSettings = useCallback(
    async (webdav: WebDavSettings): Promise<boolean> => {
      try {
        const snap = await invoke<DashboardSnapshot>("update_webdav_settings", { webdav });
        setDashboard(snap);
        pushToast("WebDAV 配置已保存", "ok");
        return true;
      } catch (e) {
        pushToast(String(e), "err");
        return false;
      }
    },
    [pushToast]
  );

  const testWebDavConnection = useCallback(
    async (draft: WebDavSettings): Promise<WebDavTestResult | null> => {
      const res = await invoke<WebDavTestResult>("test_webdav_connection", { webdavCfg: draft });
      pushToast(res.message, res.ok ? "ok" : "err");
      return res;
    },
    [pushToast]
  );

  const webDavBackupNow = useCallback(async (): Promise<WebDavBackupResult | null> => {
    try {
      const res = await invoke<WebDavBackupResult>("webdav_backup_now");
      setDashboard(res.dashboard);
      const prunedNote =
        res.deletedOldCount > 0 ? `，已清理 ${res.deletedOldCount} 份旧 desktop 备份` : "";
      pushToast(`云端备份成功：${res.fileName}${prunedNote}`, "ok");
      return res;
    } catch (e) {
      pushToast(String(e), "err");
      await refreshDashboard(false);
      return null;
    }
  }, [pushToast, refreshDashboard]);

  const webDavListBackups = useCallback(async (): Promise<WebDavBackupEntry[] | null> => {
    return invoke<WebDavBackupEntry[]>("webdav_list_backups");
  }, []);

  const webDavRestoreBackup = useCallback(
    async (
      fileName: string,
      decryptionPassword?: string
    ): Promise<WebDavRestoreResult | null> => {
      const res = await invoke<WebDavRestoreResult>("webdav_restore_backup", {
        fileName,
        decryptionPassword: decryptionPassword ?? null,
      });
      setDashboard(res.dashboard);
      const s = res.summary;
      pushToast(
        `已恢复备份 ${res.fileName}（订阅 +${s.subscriptionsAdded}，规则 +${s.userRulesAdded}，白名单 +${s.allowlistAdded}，DNS规则 +${s.dnsUserRulesAdded}）`,
        "ok"
      );
      return res;
    },
    [pushToast]
  );

  const webDavDeleteBackup = useCallback(
    async (fileName: string): Promise<WebDavDeleteResult | null> => {
      try {
        const res = await invoke<WebDavDeleteResult>("webdav_delete_backup", { fileName });
        pushToast(`已删除云端备份：${res.fileName}`, "ok");
        return res;
      } catch (e) {
        pushToast(String(e), "err");
        return null;
      }
    },
    [pushToast]
  );

  const webDavSyncNow = useCallback(
    async (encryptionPassword?: string): Promise<WebDavSyncResult> => {
      const res = await invoke<WebDavSyncResult>("webdav_sync_now", {
        encryptionPassword: encryptionPassword ?? null,
      });
      await refreshDashboard(false);
      if (res.uploaded || res.appliedLocal) {
        pushToast(
          `双向同步完成 (#${res.revision})：拉取 ${res.pulledChanges} 项，推送 ${res.pushedChanges} 项`,
          "ok"
        );
      } else {
        pushToast(`云端与本机已完全一致 (#${res.revision})，跳过上传`, "ok");
      }
      return res;
    },
    [pushToast, refreshDashboard]
  );

  const webDavResetSyncBaseline = useCallback(async (): Promise<boolean> => {
    try {
      await invoke("webdav_reset_sync_baseline");
      await refreshDashboard(false);
      pushToast("本地同步基线已重置（云端文件未受影响）", "ok");
      return true;
    } catch (e) {
      pushToast(String(e), "err");
      return false;
    }
  }, [pushToast, refreshDashboard]);

  return {
    dashboard,
    loading,
    initError,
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
    probeAdGodHome,
    homeImportProfile,
    openHomeImportFromRaw,
    dismissHomeImport,
    applyHomeImport,
    exportPortableConfigV1,
    importPortableConfigV1,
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
    downloadWinDivertDriver,
    relaunchAsAdmin,
    configureAutostart,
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
    updateWebDavSettings,
    testWebDavConnection,
    webDavBackupNow,
    webDavListBackups,
    webDavRestoreBackup,
    webDavDeleteBackup,
    webDavSyncNow,
    webDavResetSyncBaseline,
  };
}
