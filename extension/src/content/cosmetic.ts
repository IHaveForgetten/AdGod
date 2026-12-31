import { parseCosmeticRule } from "../shared/adblockParser";
import { getSettings, isDomainAllowlisted } from "../shared/storage";

interface StarterCosmetic {
  globalSelectors: string[];
  domainSelectors: Record<string, string[]>;
}

const STYLE_ID = "adgod-ext-cosmetic";
const TOAST_HOST_ID = "adgod-ext-toast-host";
const PICKER_HOST_ID = "adgod-picker-host";
const WEBRTC_GUARD_ID = "adgod-ext-webrtc-guard";

let shieldObserver: MutationObserver | null = null;
let shieldRafPending = false;
let shieldApplying = false;
let activeEnforcedSelectors: string[] = [];
let activeHostname = "";

function hostMatches(hostname: string, target: string): boolean {
  const h = hostname.toLowerCase();
  const t = target.toLowerCase();
  return h === t || h.endsWith(`.${t}`);
}

function isExtensionOwned(el: Element): boolean {
  if (el.id === PICKER_HOST_ID || el.id === TOAST_HOST_ID || el.id === STYLE_ID) {
    return true;
  }
  const picker = document.getElementById(PICKER_HOST_ID);
  if (picker && picker.contains(el)) return true;
  const toast = document.getElementById(TOAST_HOST_ID);
  if (toast && toast.contains(el)) return true;
  return false;
}

function isThirdPartyUrl(rawUrl: string, hostname: string): boolean {
  if (!rawUrl || !/^https?:\/\//i.test(rawUrl)) return false;
  try {
    const u = new URL(rawUrl, location.href);
    const targetHost = u.hostname.toLowerCase();
    const cur = hostname.toLowerCase();
    return targetHost !== cur && !targetHost.endsWith(`.${cur}`) && !cur.endsWith(`.${targetHost}`);
  } catch {
    return false;
  }
}

function forceHideElement(el: Element): void {
  if (isExtensionOwned(el)) return;
  if (el instanceof HTMLElement || el instanceof SVGElement) {
    el.setAttribute("data-adgod-ext-hidden", "1");
    if (el.style.getPropertyValue("display") !== "none" || el.style.getPropertyPriority("display") !== "important") {
      el.style.setProperty("display", "none", "important");
    }
    el.style.setProperty("visibility", "hidden", "important");
    el.style.setProperty("pointer-events", "none", "important");
    el.style.setProperty("opacity", "0", "important");
    if (el.tagName === "IFRAME") {
      const parent = el.parentElement;
      const cs = getComputedStyle(el);
      const z = parseInt(cs.zIndex, 10) || 0;
      if (
        parent === document.documentElement ||
        (parent === document.body && cs.position === "fixed" && z >= 2147483640)
      ) {
        el.setAttribute("src", "about:blank");
        el.remove();
      }
    }
  } else {
    el.remove();
  }
}

function enforceDomShield(): void {
  if (shieldApplying || !document.documentElement) return;
  shieldApplying = true;
  try {
    // 1. Built-in Anti-Vignette / Monetag DOM Guard
    document.querySelectorAll("meta#cloudreve-vignette-original, script[data-cloudreve-ad-script]").forEach((el) => {
      el.remove();
    });

    document.querySelectorAll("script[data-zone]").forEach((el) => {
      const src = el.getAttribute("src") || "";
      const isKnownAdScript = /vignette\.min\.js|tag\.min\.js|nap5k\.com|n6wxm\.com|monetag|propeller|rtmark\.net|ldrws\.com|jhnwr\.com/i.test(src);
      if (isKnownAdScript || (hostMatches(activeHostname, "pan.huang1111.cn") && isThirdPartyUrl(src, activeHostname))) {
        el.remove();
      }
    });

    document
      .querySelectorAll(
        '[data-cloudreve-ad-control], [data-cloudreve-vignette-frame], [data-cloudreve-ad-region], [class*="cloudreve-ad-region"]'
      )
      .forEach((el) => {
        if (!isExtensionOwned(el)) {
          forceHideElement(el);
        }
      });

    // 2. Neutralize hostile fixed <html> > <iframe> overlays of ANY size (fullscreen vignette + top-right 420×190 push ads)
    //    and on pan.huang1111.cn also neutralize direct <body> > <iframe> with fixed + z-index >= 2147483640
    const isHuang1111 = hostMatches(activeHostname, "pan.huang1111.cn");
    const iframeSelector = isHuang1111 ? "html > iframe, body > iframe" : "html > iframe";
    document.querySelectorAll(iframeSelector).forEach((el) => {
      if (isExtensionOwned(el) || !(el instanceof HTMLIFrameElement)) return;
      const cs = getComputedStyle(el);
      const z = parseInt(cs.zIndex, 10) || 0;
      const isHtmlChild = el.parentElement === document.documentElement;
      if (
        (isHtmlChild && isHuang1111) ||
        (cs.position === "fixed" && z >= 2147483640)
      ) {
        forceHideElement(el);
      }
    });

    // 3. Enforce domain-specific & user cosmetic selectors with inline !important
    for (const selector of activeEnforcedSelectors) {
      try {
        document.querySelectorAll(selector).forEach((el) => {
          forceHideElement(el);
        });
      } catch {
        // ignore invalid user selector syntax
      }
    }
  } finally {
    shieldApplying = false;
  }
}

function scheduleShieldEnforce(): void {
  if (shieldRafPending) return;
  shieldRafPending = true;
  requestAnimationFrame(() => {
    shieldRafPending = false;
    enforceDomShield();
  });
}

function ensureShieldObserver(): void {
  if (shieldObserver || !document.documentElement) return;
  shieldObserver = new MutationObserver(() => {
    if (!shieldApplying) {
      scheduleShieldEnforce();
    }
  });
  shieldObserver.observe(document.documentElement, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ["style", "class"],
  });
}

function disconnectShieldObserver(): void {
  if (shieldObserver) {
    shieldObserver.disconnect();
    shieldObserver = null;
  }
  activeEnforcedSelectors = [];
}

function restoreHiddenElements(): void {
  disconnectShieldObserver();
  document.getElementById(STYLE_ID)?.remove();
  document.getElementById(WEBRTC_GUARD_ID)?.remove();
  document.querySelectorAll("[data-adgod-ext-hidden]").forEach((el) => {
    if (el instanceof HTMLElement || el instanceof SVGElement) {
      el.style.removeProperty("display");
      el.style.removeProperty("visibility");
      el.style.removeProperty("pointer-events");
      el.style.removeProperty("opacity");
    }
    el.removeAttribute("data-adgod-ext-hidden");
  });
}

async function applyCosmeticStyles(): Promise<void> {
  try {
    const existing = document.getElementById(STYLE_ID);
    const hostname = location.hostname;
    activeHostname = hostname;

    let settings = await getSettings();
    let enabled = settings.protectionEnabled && !isDomainAllowlisted(hostname, settings);
    try {
      const res = await chrome.runtime.sendMessage({
        type: "GET_COSMETIC_STATE",
        hostname,
      });
      if (res?.ok) {
        enabled = Boolean(res.enabled);
        if (res.settings) settings = res.settings;
      }
    } catch {
      // fallback to local settings only if background worker is unavailable
    }

    if (!enabled) {
      restoreHiddenElements();
      return;
    }

    const selectors = new Set<string>();
    const enforced = new Set<string>();
    const exceptions = new Set<string>();

    // Load bundled cosmetic starter selectors
    try {
      const resp = await fetch(chrome.runtime.getURL("rules/cosmetic_starter.json"));
      if (resp.ok) {
        const starter = (await resp.json()) as StarterCosmetic;
        for (const s of starter.globalSelectors ?? []) selectors.add(s);
        for (const [dom, list] of Object.entries(starter.domainSelectors ?? {})) {
          if (hostMatches(hostname, dom)) {
            for (const s of list) {
              selectors.add(s);
              enforced.add(s);
            }
          }
        }
      }
    } catch {
      // ignore fetch errors on restricted frames
    }

    // Apply user cosmetic rules (all active user cosmetic rules are also inline-enforced)
    for (const entry of settings.userRules) {
      if (!entry.enabled) continue;
      const parsed = parseCosmeticRule(entry.rule);
      if (!parsed) continue;
      const matchesHere =
        parsed.domains.length === 0 || parsed.domains.some((d) => hostMatches(hostname, d));
      if (!matchesHere) continue;
      if (parsed.isException) exceptions.add(parsed.selector);
      else {
        selectors.add(parsed.selector);
        enforced.add(parsed.selector);
      }
    }

    for (const exc of exceptions) {
      selectors.delete(exc);
      enforced.delete(exc);
    }

    const finalList = Array.from(selectors);
    activeEnforcedSelectors = Array.from(enforced);

    if (finalList.length > 0) {
      let styleEl = existing as HTMLStyleElement | null;
      if (!styleEl) {
        styleEl = document.createElement("style");
        styleEl.id = STYLE_ID;
        (document.head || document.documentElement).appendChild(styleEl);
      }
      const chunks: string[] = [];
      for (let i = 0; i < finalList.length; i += 100) {
        chunks.push(
          `${finalList.slice(i, i + 100).join(", ")} { display: none !important; visibility: hidden !important; pointer-events: none !important; }`
        );
      }
      styleEl.textContent = chunks.join("\n");
    } else if (existing) {
      existing.remove();
    }

    // Start active inline-!important enforcer + MutationObserver
    enforceDomShield();
    ensureShieldObserver();

    // Batch dynamic unfilled ad cleanup without blocking main thread
    if (document.body) {
      const unfilled = Array.from(
        document.querySelectorAll<HTMLElement>('ins.adsbygoogle[data-ad-status="unfilled"]')
      );
      const BATCH = 20;
      for (let i = 0; i < unfilled.length; i += BATCH) {
        const slice = unfilled.slice(i, i + BATCH);
        await new Promise<void>((resolve) =>
          requestAnimationFrame(() => {
            for (const el of slice) el.style.setProperty("display", "none", "important");
            resolve();
          })
        );
        const sched = (globalThis as { scheduler?: { yield?: () => Promise<void> } }).scheduler;
        if (sched?.yield) await sched.yield();
      }
    }

    // Optional WebRTC marker
    if (settings.stealth.blockWebrtc && !document.getElementById(WEBRTC_GUARD_ID)) {
      const marker = document.createElement("meta");
      marker.id = WEBRTC_GUARD_ID;
      marker.setAttribute("name", "adgod-webrtc-shield");
      marker.setAttribute("content", "active");
      (document.head || document.documentElement).appendChild(marker);
    }
  } catch {
    // ignore errors on detached/restricted documents
  }
}

function showShadowToast(text: string, kind: "ok" | "err" | "info" = "ok"): void {
  if (!document.documentElement) return;
  let host = document.getElementById(TOAST_HOST_ID);
  if (!host) {
    host = document.createElement("div");
    host.id = TOAST_HOST_ID;
    host.style.cssText = "all: initial; position: fixed; top: 18px; right: 18px; z-index: 2147483647;";
    host.attachShadow({ mode: "open" });
    document.documentElement.appendChild(host);
  }
  const shadow = host.shadowRoot!;
  const accent = kind === "err" ? "#f26860" : kind === "info" ? "#60a5fa" : "#6ed084";
  const box = document.createElement("div");
  box.style.cssText = `
    font-family: "Segoe UI", system-ui, sans-serif;
    font-size: 13px;
    font-weight: 500;
    color: #f3f4f6;
    background: rgba(24, 25, 30, 0.94);
    border: 1px solid ${accent};
    border-radius: 10px;
    padding: 10px 14px;
    margin-bottom: 8px;
    box-shadow: 0 12px 32px rgba(0,0,0,0.4);
  `;
  box.textContent = text;
  shadow.appendChild(box);
  window.setTimeout(() => {
    box.remove();
    if (shadow.children.length === 0) host?.remove();
  }, 3000);
}

void applyCosmeticStyles();

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === "SHOW_TOAST") {
    showShadowToast(String(msg.text ?? ""), msg.kind ?? "ok");
    sendResponse({ ok: true });
    return true;
  }
  if (msg?.type === "REFRESH_COSMETIC") {
    void applyCosmeticStyles();
    sendResponse({ ok: true });
    return true;
  }
  return false;
});
