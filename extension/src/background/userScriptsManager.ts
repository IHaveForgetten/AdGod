import type { UserScriptConfig } from "../shared/types";

const ID_PREFIX = "rg-us-";

export function isUserScriptsAvailable(): boolean {
  try {
    // Chrome 138+ throws on property access unless "Allow User Scripts" is enabled
    const api = chrome.userScripts;
    return Boolean(api && typeof api.register === "function");
  } catch {
    return false;
  }
}

export async function syncUserScripts(scripts: UserScriptConfig[]): Promise<{
  available: boolean;
  registered: number;
}> {
  if (!isUserScriptsAvailable()) {
    return { available: false, registered: 0 };
  }

  try {
    const existing = await chrome.userScripts.getScripts();
    const managedIds = existing.map((s) => s.id).filter((id) => id.startsWith(ID_PREFIX));
    if (managedIds.length > 0) {
      await chrome.userScripts.unregister({ ids: managedIds });
    }

    const toRegister: chrome.userScripts.RegisteredUserScript[] = scripts
      .filter((s) => s.enabled && s.code.trim().length > 0)
      .map((s) => ({
        id: `${ID_PREFIX}${s.id.replace(/^_+/, "s-")}`,
        matches: s.matches.length > 0 ? s.matches : ["http://*/*", "https://*/*"],
        excludeMatches: s.excludes.length > 0 ? s.excludes : undefined,
        runAt: s.runAt,
        js: [{ code: s.code }],
      }));

    if (toRegister.length > 0) {
      await chrome.userScripts.register(toRegister);
    }
    return { available: true, registered: toRegister.length };
  } catch (err) {
    console.warn("[AdGod] userScripts sync skipped:", err);
    return { available: false, registered: 0 };
  }
}
