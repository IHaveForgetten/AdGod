import { getOrCreateClientId } from "../shared/storage";
import type {
  DesktopIntegrationMode,
  DesktopStatisticsBundle,
  DesktopStats24h,
  UserRule,
} from "../shared/types";

export interface BridgeStatusApiResponse {
  online: boolean;
  version: string;
  bridgePort: number;
  protectionEnabled: boolean;
  chainedUpstream: string | null;
  adBlockerEnabled: boolean;
  stealthEnabled: boolean;
  browsingSecurityEnabled: boolean;
  totalAdRules: number;
  totalDnsRules: number;
  userRulesCount: number;
  allowlistCount: number;
  siteAllowlisted: boolean;
  stats24h: DesktopStats24h;
}

export interface BridgeSyncApiResponse {
  ok: boolean;
  userRules: Array<{
    id?: string;
    rule: string;
    enabled: boolean;
    comment?: string | null;
  }>;
  allowlist: string[];
  addedToDesktopRules: number;
  addedToDesktopAllowlist: number;
  syncedAtMs: number;
}

function detectBrowserTag(): "chrome" | "edge" | "firefox" {
  const ua = typeof navigator !== "undefined" ? navigator.userAgent : "";
  if (/firefox/i.test(ua)) return "firefox";
  if (/edg\//i.test(ua)) return "edge";
  return "chrome";
}

function getExtensionVersion(): string {
  try {
    return chrome.runtime.getManifest().version || "1.0.0";
  } catch {
    return "1.0.0";
  }
}

async function fetchBridgeJson<T>(
  port: number,
  mode: DesktopIntegrationMode,
  path: string,
  init: RequestInit = {},
  timeoutMs = 1200
): Promise<T | null> {
  const safePort = Number.isInteger(port) && port > 0 && port <= 65535 ? port : 18081;
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const clientId = await getOrCreateClientId();
    const browser = detectBrowserTag();
    const version = getExtensionVersion();
    const headers: Record<string, string> = {
      "X-AdGod-Client": `${browser}:${version}:${clientId}`,
      "X-AdGod-Mode": mode,
      ...(init.body ? { "Content-Type": "application/json" } : {}),
    };
    const resp = await fetch(`http://127.0.0.1:${safePort}${path}`, {
      ...init,
      headers,
      cache: "no-store",
      signal: controller.signal,
    });
    if (!resp.ok) return null;
    return (await resp.json()) as T;
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export async function probeDesktopStatus(
  port: number,
  mode: DesktopIntegrationMode,
  domain?: string
): Promise<BridgeStatusApiResponse | null> {
  const qs = domain ? `?domain=${encodeURIComponent(domain)}` : "";
  return fetchBridgeJson<BridgeStatusApiResponse>(port, mode, `/api/v1/status${qs}`);
}

export async function setDesktopProtection(
  port: number,
  mode: DesktopIntegrationMode,
  enabled: boolean
): Promise<BridgeStatusApiResponse | null> {
  return fetchBridgeJson<BridgeStatusApiResponse>(
    port,
    mode,
    "/api/v1/protection",
    {
      method: "POST",
      body: JSON.stringify({ enabled }),
    },
    5000
  );
}

export async function setDesktopAllowlist(
  port: number,
  mode: DesktopIntegrationMode,
  domain: string,
  allowlisted: boolean
): Promise<{ ok: boolean; allowlist: string[]; siteAllowlisted: boolean } | null> {
  return fetchBridgeJson(
    port,
    mode,
    "/api/v1/allowlist",
    {
      method: "POST",
      body: JSON.stringify({ domain, allowlisted }),
    },
    4000
  );
}

export async function pushDesktopRule(
  port: number,
  mode: DesktopIntegrationMode,
  rule: string,
  comment?: string
): Promise<{ ok: boolean; added: boolean; totalUserRules: number } | null> {
  return fetchBridgeJson(
    port,
    mode,
    "/api/v1/rules",
    {
      method: "POST",
      body: JSON.stringify({ rule, comment: comment ?? null }),
    },
    4000
  );
}

export async function syncWithDesktopApi(
  port: number,
  mode: DesktopIntegrationMode,
  userRules: UserRule[],
  allowlist: string[]
): Promise<BridgeSyncApiResponse | null> {
  return fetchBridgeJson<BridgeSyncApiResponse>(
    port,
    mode,
    "/api/v1/sync",
    {
      method: "POST",
      body: JSON.stringify({
        userRules: userRules.map((r) => ({
          id: r.id,
          rule: r.rule,
          enabled: r.enabled,
          comment: r.comment ?? null,
        })),
        allowlist,
      }),
    },
    6000
  );
}

export async function openDesktopPage(
  port: number,
  mode: DesktopIntegrationMode,
  page?: string
): Promise<boolean> {
  const res = await fetchBridgeJson<{ ok: boolean }>(port, mode, "/api/v1/open", {
    method: "POST",
    body: JSON.stringify({ page: page ?? null }),
  });
  return Boolean(res?.ok);
}

export async function fetchDesktopStats(
  port: number,
  mode: DesktopIntegrationMode,
  range: "24h" | "7d" | "30d" | "all" = "24h"
): Promise<DesktopStatisticsBundle | null> {
  return fetchBridgeJson<DesktopStatisticsBundle>(
    port,
    mode,
    `/api/v1/stats?range=${encodeURIComponent(range)}`,
    {},
    4000
  );
}

export async function clearDesktopStats(
  port: number,
  mode: DesktopIntegrationMode
): Promise<boolean> {
  const res = await fetchBridgeJson<{ ok: boolean }>(
    port,
    mode,
    "/api/v1/stats/clear",
    { method: "POST" },
    4000
  );
  return Boolean(res?.ok);
}

export async function setDesktopModules(
  port: number,
  mode: DesktopIntegrationMode,
  patch: { adBlocker?: boolean; stealth?: boolean; browsingSecurity?: boolean }
): Promise<BridgeStatusApiResponse | null> {
  return fetchBridgeJson<BridgeStatusApiResponse>(
    port,
    mode,
    "/api/v1/modules",
    {
      method: "POST",
      body: JSON.stringify(patch),
    },
    4000
  );
}
