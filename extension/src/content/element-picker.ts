(() => {
  const HOST_ID = "adgod-picker-host";
  // Toggle off if already running
  const prev = document.getElementById(HOST_ID);
  if (prev) {
    prev.remove();
    return;
  }

  interface CandidateInfo {
    el: HTMLElement;
    selector: string;
    width: number;
    height: number;
    isIframe: boolean;
    isHtmlChild: boolean;
    isPointerNone: boolean;
    hasInlineImportant: boolean;
    isShadowHost: boolean;
    iframeOriginHost: string | null;
  }

  let candidates: CandidateInfo[] = [];
  let candidateIdx = 0;
  let selectedEl: HTMLElement | null = null;
  let originalEl: HTMLElement | null = null;
  let depth = 0;
  let previewHidden = false;
  let locked = false;
  let savedInlineStyle: {
    display: [string, string];
    visibility: [string, string];
    pointerEvents: [string, string];
    opacity: [string, string];
  } | null = null;

  const host = document.createElement("div");
  host.id = HOST_ID;
  host.style.cssText =
    "all: initial; position: fixed; inset: 0; pointer-events: none; z-index: 2147483647;";
  const shadow = host.attachShadow({ mode: "open" });

  const style = document.createElement("style");
  style.textContent = `
    .shield {
      position: fixed;
      inset: 0;
      z-index: 1;
      pointer-events: auto;
      cursor: crosshair;
      background: transparent;
    }
    .shield.locked {
      pointer-events: none;
    }
    .highlight {
      position: fixed;
      z-index: 2;
      pointer-events: none;
      border: 2px solid #6ed084;
      background: rgba(110, 208, 132, 0.16);
      border-radius: 4px;
      box-sizing: border-box;
      transition: all 55ms ease;
    }
    .tag {
      position: fixed;
      z-index: 2;
      pointer-events: none;
      max-width: 72vw;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      background: #181a20;
      color: #6ed084;
      font: 600 11px/1.2 "Cascadia Mono", Consolas, monospace;
      padding: 4px 8px;
      border-radius: 4px;
      border: 1px solid rgba(110, 208, 132, 0.55);
      box-shadow: 0 4px 14px rgba(0, 0, 0, 0.45);
    }
    .panel {
      position: fixed;
      right: 20px;
      bottom: 20px;
      width: 380px;
      max-width: calc(100vw - 24px);
      z-index: 3;
      pointer-events: auto;
      background: rgba(24, 26, 32, 0.97);
      color: #f3f4f6;
      border: 1px solid rgba(110, 208, 132, 0.48);
      border-radius: 14px;
      padding: 15px 16px;
      font-family: "Segoe UI", "Microsoft YaHei UI", system-ui, sans-serif;
      box-shadow: 0 20px 56px rgba(0, 0, 0, 0.58);
    }
    h3 { margin: 0 0 5px; font-size: 14.5px; font-weight: 600; color: #6ed084; }
    p { margin: 0 0 9px; font-size: 12px; color: #b4bcc8; line-height: 1.45; }
    .layer-bar {
      display: flex;
      align-items: center;
      gap: 6px;
      margin-bottom: 8px;
      font-size: 11.5px;
      color: #d1d5db;
    }
    .layer-label {
      flex: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-family: "Cascadia Mono", Consolas, monospace;
      font-size: 11px;
      color: #93c5fd;
    }
    .chips {
      display: flex;
      flex-wrap: wrap;
      gap: 4px;
      margin-bottom: 8px;
    }
    .chip {
      font: 600 10px/1 "Cascadia Mono", Consolas, monospace;
      padding: 3px 6px;
      border-radius: 4px;
      background: rgba(255, 255, 255, 0.08);
      color: #e5e7eb;
      border: 1px solid rgba(255, 255, 255, 0.14);
    }
    .chip.warn {
      background: rgba(245, 158, 11, 0.18);
      color: #fbbf24;
      border-color: rgba(245, 158, 11, 0.4);
    }
    .chip.accent {
      background: rgba(110, 208, 132, 0.16);
      color: #6ed084;
      border-color: rgba(110, 208, 132, 0.4);
    }
    .selector-input {
      width: 100%;
      box-sizing: border-box;
      font: 500 11.5px/1.4 "Cascadia Mono", Consolas, monospace;
      background: rgba(0, 0, 0, 0.42);
      border: 1px solid rgba(255, 255, 255, 0.16);
      border-radius: 7px;
      padding: 7px 9px;
      color: #d1fae5;
      margin-bottom: 9px;
      outline: none;
    }
    .selector-input:focus {
      border-color: #6ed084;
    }
    .row { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; font-size: 12px; }
    input[type="range"] { flex: 1; accent-color: #6ed084; }
    .actions { display: flex; gap: 8px; justify-content: flex-end; margin-top: 4px; }
    button {
      border-radius: 7px;
      border: 1px solid rgba(255, 255, 255, 0.16);
      background: rgba(255, 255, 255, 0.07);
      color: #f3f4f6;
      padding: 5px 11px;
      font-size: 12px;
      font-weight: 500;
      cursor: pointer;
    }
    button:hover { background: rgba(255, 255, 255, 0.14); }
    button:disabled { opacity: 0.4; cursor: default; }
    button.mini { padding: 3px 7px; font-size: 11px; }
    button.primary { background: #6ed084; color: #0a170d; border-color: #6ed084; font-weight: 600; }
  `;

  const shield = document.createElement("div");
  shield.className = "shield";

  const highlight = document.createElement("div");
  highlight.className = "highlight";
  highlight.style.display = "none";

  const tag = document.createElement("div");
  tag.className = "tag";
  tag.style.display = "none";

  const panel = document.createElement("div");
  panel.className = "panel";

  const title = document.createElement("h3");
  title.textContent = "AdGod 增强元素选择器";

  const hint = document.createElement("p");
  hint.textContent = "悬停目标，滚轮或 ↑/↓ 可穿透全屏 iframe / 警示框切换图层，点击锁定（Esc 退出）";

  const layerBar = document.createElement("div");
  layerBar.className = "layer-bar";
  layerBar.style.display = "none";
  const prevLayerBtn = document.createElement("button");
  prevLayerBtn.type = "button";
  prevLayerBtn.className = "mini";
  prevLayerBtn.textContent = "上一层";
  const layerLabel = document.createElement("span");
  layerLabel.className = "layer-label";
  const nextLayerBtn = document.createElement("button");
  nextLayerBtn.type = "button";
  nextLayerBtn.className = "mini";
  nextLayerBtn.textContent = "下一层";
  layerBar.append(prevLayerBtn, layerLabel, nextLayerBtn);

  const chipsBox = document.createElement("div");
  chipsBox.className = "chips";
  chipsBox.style.display = "none";

  const selectorInput = document.createElement("input");
  selectorInput.type = "text";
  selectorInput.className = "selector-input";
  selectorInput.style.display = "none";
  selectorInput.spellcheck = false;

  const controls = document.createElement("div");
  controls.style.display = "none";

  const sliderRow = document.createElement("div");
  sliderRow.className = "row";
  const sliderLabel = document.createElement("span");
  sliderLabel.textContent = "父级范围:";
  const slider = document.createElement("input");
  slider.type = "range";
  slider.min = "0";
  slider.max = "5";
  slider.value = "0";
  sliderRow.append(sliderLabel, slider);

  const previewRow = document.createElement("label");
  previewRow.className = "row";
  previewRow.style.cursor = "pointer";
  const previewCheck = document.createElement("input");
  previewCheck.type = "checkbox";
  const previewText = document.createElement("span");
  previewText.textContent = "预览隐藏效果（强力覆盖 inline !important）";
  previewRow.append(previewCheck, previewText);

  const domainRow = document.createElement("label");
  domainRow.className = "row";
  domainRow.style.cursor = "pointer";
  domainRow.style.display = "none";
  const domainCheck = document.createElement("input");
  domainCheck.type = "checkbox";
  domainCheck.checked = true;
  const domainText = document.createElement("span");
  domainRow.append(domainCheck, domainText);

  controls.append(sliderRow, previewRow, domainRow);

  const actions = document.createElement("div");
  actions.className = "actions";
  const reselectBtn = document.createElement("button");
  reselectBtn.type = "button";
  reselectBtn.textContent = "重选";
  reselectBtn.style.display = "none";

  const cancelBtn = document.createElement("button");
  cancelBtn.type = "button";
  cancelBtn.textContent = "取消";

  const blockBtn = document.createElement("button");
  blockBtn.type = "button";
  blockBtn.className = "primary";
  blockBtn.textContent = "屏蔽此元素";
  blockBtn.style.display = "none";

  actions.append(reselectBtn, cancelBtn, blockBtn);
  panel.append(title, hint, layerBar, chipsBox, selectorInput, controls, actions);
  shadow.append(style, shield, highlight, tag, panel);
  document.documentElement.appendChild(host);

  function thirdPartyOriginHost(rawUrl: string | null): string | null {
    if (!rawUrl || !/^https?:\/\//i.test(rawUrl)) return null;
    try {
      const u = new URL(rawUrl, location.href);
      const h = u.hostname.toLowerCase();
      const cur = location.hostname.toLowerCase();
      if (h && h !== cur && !h.endsWith(`.${cur}`) && !cur.endsWith(`.${h}`)) {
        return h;
      }
      return null;
    } catch {
      return null;
    }
  }

  function computeSelector(el: HTMLElement): string {
    const tagName = el.tagName.toLowerCase();

    // Direct <html> > <iframe> hostile overlay
    if (el.parentElement === document.documentElement && tagName === "iframe") {
      const srcHost = thirdPartyOriginHost(el.getAttribute("src"));
      return srcHost ? `html > iframe[src*="${srcHost}"]` : "html > iframe";
    }

    // Cloudreve rainbow ad-region border wrapper / sub-elements
    if (Array.from(el.classList).some((c) => c.startsWith("cloudreve-ad-region"))) {
      return '[class*="cloudreve-ad-region"]';
    }

    // Prioritize semantic data-* attributes
    const semanticAttrs = [
      "data-cloudreve-ad-control",
      "data-cloudreve-vignette-frame",
      "data-cloudreve-ad-region",
      "data-ad-slot",
      "data-zone",
      "data-ad",
      "data-testid",
    ];
    for (const attr of semanticAttrs) {
      if (el.hasAttribute(attr)) {
        const val = el.getAttribute(attr);
        if (
          attr === "data-cloudreve-ad-control" ||
          attr === "data-cloudreve-vignette-frame" ||
          attr === "data-cloudreve-ad-region"
        ) {
          return `${tagName === "aside" ? "aside" : ""}[${attr}]`;
        }
        if (val && val.length < 48 && !/[\s"']/.test(val)) {
          return `${tagName}[${attr}="${val}"]`;
        }
        return `${tagName}[${attr}]`;
      }
    }

    // Body <iframe> with third-party src or max z-index floating inline style
    if (tagName === "iframe") {
      const srcHost = thirdPartyOriginHost(el.getAttribute("src"));
      if (srcHost) {
        return `iframe[src*="${srcHost}"]`;
      }
      if (
        el.parentElement === document.body &&
        /2147483647/.test(el.getAttribute("style") || "")
      ) {
        return 'body > iframe[style*="2147483647"]';
      }
    }

    if (el.id && /^[a-zA-Z][\w-]*$/.test(el.id)) {
      return `#${CSS.escape(el.id)}`;
    }

    const classes = Array.from(el.classList)
      .filter((c) => c && c.length < 48 && !c.startsWith("adgod-"))
      .slice(0, 3);
    if (classes.length > 0) {
      return `${tagName}.${classes.map((c) => CSS.escape(c)).join(".")}`;
    }

    const parts: string[] = [];
    let cur: HTMLElement | null = el;
    let steps = 0;
    while (cur && cur !== document.body && cur !== document.documentElement && steps < 3) {
      let seg = cur.tagName.toLowerCase();
      if (cur.id && /^[a-zA-Z][\w-]*$/.test(cur.id)) {
        parts.unshift(`#${CSS.escape(cur.id)}`);
        break;
      }
      const parent: HTMLElement | null = cur.parentElement;
      if (parent) {
        const idx = Array.from(parent.children).indexOf(cur) + 1;
        seg += `:nth-child(${idx})`;
      }
      parts.unshift(seg);
      if (parent === document.documentElement) {
        parts.unshift("html");
        break;
      }
      cur = parent;
      steps++;
    }
    return parts.join(" > ") || tagName;
  }

  function describeCandidate(el: HTMLElement): CandidateInfo {
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    const isIframe = el.tagName === "IFRAME";
    const isHtmlChild = el.parentElement === document.documentElement;
    const isPointerNone = cs.pointerEvents === "none";
    const rawStyle = el.getAttribute("style") || "";
    const hasInlineImportant = /!important/i.test(rawStyle);
    const isShadowHost = Boolean(el.shadowRoot);
    const iframeOriginHost = isIframe ? thirdPartyOriginHost(el.getAttribute("src")) : null;
    return {
      el,
      selector: computeSelector(el),
      width: Math.round(r.width),
      height: Math.round(r.height),
      isIframe,
      isHtmlChild,
      isPointerNone,
      hasInlineImportant,
      isShadowHost,
      iframeOriginHost,
    };
  }

  function collectCandidatesAtPoint(x: number, y: number): CandidateInfo[] {
    const prevDisplay = host.style.getPropertyValue("display");
    const prevPrio = host.style.getPropertyPriority("display");
    host.style.setProperty("display", "none", "important");

    const seen = new Set<HTMLElement>();
    const collected: HTMLElement[] = [];

    const addEl = (raw: Element | null) => {
      let cur: Element | null = raw;
      if (cur instanceof SVGElement) {
        while (cur && !(cur instanceof HTMLElement)) {
          cur = cur.parentElement;
        }
      }
      if (!(cur instanceof HTMLElement)) return;
      if (cur === host || cur === document.documentElement || cur === document.body) return;
      if (host.contains(cur) || seen.has(cur)) return;
      seen.add(cur);
      collected.push(cur);
    };

    try {
      // 1. Standard hit-test stack (captures html > iframe, iframe, normal nodes, shadow hosts)
      const stack = document.elementsFromPoint(x, y);
      for (const el of stack) {
        addEl(el);
        if (el.shadowRoot && typeof el.shadowRoot.elementsFromPoint === "function") {
          for (const inner of el.shadowRoot.elementsFromPoint(x, y)) {
            // Keep the light-DOM host represented so selectors stay valid from document root
            if (inner.shadowRoot) addEl(el);
          }
        }
      }

      // 2. Geometric scan for pointer-events: none / fixed / html-child / rainbow border overlays skipped by elementsFromPoint
      const overlayNodes = document.querySelectorAll(
        '[data-cloudreve-ad-control], [data-cloudreve-vignette-frame], [data-cloudreve-ad-region], [class*="cloudreve-ad-region"], html > *, body > *, [style*="pointer-events"], [style*="fixed"]'
      );
      overlayNodes.forEach((node) => {
        if (node === host || node === document.body || node === document.documentElement) {
          return;
        }
        const r = node.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0) return;
        if (x < r.left || x > r.right || y < r.top || y > r.bottom) return;
        const cs = getComputedStyle(node);
        if (cs.display === "none" || cs.visibility === "hidden") return;
        if (cs.pointerEvents === "none" || cs.position === "fixed" || node.parentElement === document.documentElement) {
          addEl(node);
        }
      });
    } finally {
      if (prevDisplay) host.style.setProperty("display", prevDisplay, prevPrio);
      else host.style.removeProperty("display");
    }

    const infos = collected.map(describeCandidate);
    // Prioritize specific/hostile overlays: smaller pointer-events:none cards and iframes first
    infos.sort((a, b) => {
      const score = (c: CandidateInfo) => {
        let s = 0;
        if (c.isPointerNone) s -= 40;
        if (c.isIframe) s -= 30;
        if (c.isHtmlChild) s -= 20;
        if (c.hasInlineImportant) s -= 10;
        return s;
      };
      const sa = score(a);
      const sb = score(b);
      if (sa !== sb) return sa - sb;
      return a.width * a.height - b.width * b.height;
    });
    return infos;
  }

  function restorePreviewStyle(): void {
    if (!selectedEl || !savedInlineStyle) return;
    const applyPrev = (prop: string, pair: [string, string]) => {
      if (pair[0]) selectedEl!.style.setProperty(prop, pair[0], pair[1]);
      else selectedEl!.style.removeProperty(prop);
    };
    applyPrev("display", savedInlineStyle.display);
    applyPrev("visibility", savedInlineStyle.visibility);
    applyPrev("pointer-events", savedInlineStyle.pointerEvents);
    applyPrev("opacity", savedInlineStyle.opacity);
    savedInlineStyle = null;
  }

  function applyPreviewStyle(el: HTMLElement): void {
    restorePreviewStyle();
    savedInlineStyle = {
      display: [el.style.getPropertyValue("display"), el.style.getPropertyPriority("display")],
      visibility: [el.style.getPropertyValue("visibility"), el.style.getPropertyPriority("visibility")],
      pointerEvents: [el.style.getPropertyValue("pointer-events"), el.style.getPropertyPriority("pointer-events")],
      opacity: [el.style.getPropertyValue("opacity"), el.style.getPropertyPriority("opacity")],
    };
    el.style.setProperty("display", "none", "important");
    el.style.setProperty("visibility", "hidden", "important");
    el.style.setProperty("pointer-events", "none", "important");
    el.style.setProperty("opacity", "0", "important");
  }

  function paintChips(info: CandidateInfo): void {
    chipsBox.innerHTML = "";
    const addChip = (text: string, cls = "") => {
      const span = document.createElement("span");
      span.className = `chip${cls ? ` ${cls}` : ""}`;
      span.textContent = text;
      chipsBox.appendChild(span);
    };
    addChip(`${info.width}×${info.height}`);
    if (info.isIframe) addChip("IFRAME", "accent");
    if (info.isHtmlChild) addChip("html顶层", "warn");
    if (info.isPointerNone) addChip("pointer-events: none", "warn");
    if (info.hasInlineImportant) addChip("inline !important", "warn");
    if (info.isShadowHost) addChip("Shadow Host", "accent");
  }

  function paintHighlight(info: CandidateInfo | null): void {
    if (!info) {
      highlight.style.display = "none";
      tag.style.display = "none";
      layerBar.style.display = "none";
      chipsBox.style.display = "none";
      return;
    }
    const r = info.el.getBoundingClientRect();
    highlight.style.display = "block";
    highlight.style.left = `${Math.max(0, r.left)}px`;
    highlight.style.top = `${Math.max(0, r.top)}px`;
    highlight.style.width = `${Math.max(2, r.width)}px`;
    highlight.style.height = `${Math.max(2, r.height)}px`;

    const flags: string[] = [];
    if (info.isIframe) flags.push("IFRAME");
    if (info.isHtmlChild) flags.push("html顶层");
    if (info.isPointerNone) flags.push("penetrate");
    const layerText =
      candidates.length > 1 ? `[${candidateIdx + 1}/${candidates.length}] ` : "";
    tag.style.display = "block";
    tag.style.left = `${Math.max(4, Math.min(window.innerWidth - 180, r.left))}px`;
    tag.style.top = `${Math.max(4, r.top - 26)}px`;
    tag.textContent = `${layerText}${info.selector} (${info.width}×${info.height}${flags.length ? ` · ${flags.join(" · ")}` : ""})`;

    layerBar.style.display = candidates.length > 1 ? "flex" : "none";
    layerLabel.textContent = `图层 ${candidateIdx + 1}/${candidates.length}: ${info.selector}`;
    prevLayerBtn.disabled = candidateIdx <= 0;
    nextLayerBtn.disabled = candidateIdx >= candidates.length - 1;

    chipsBox.style.display = "flex";
    paintChips(info);
  }

  function applyDepth(): void {
    if (!originalEl) return;
    if (previewHidden) restorePreviewStyle();
    let cur: HTMLElement = originalEl;
    for (let i = 0; i < depth; i++) {
      if (cur.parentElement && cur.parentElement !== document.body && cur.parentElement !== document.documentElement) {
        cur = cur.parentElement;
      }
    }
    selectedEl = cur;
    const info = describeCandidate(cur);
    selectorInput.value = info.selector;
    paintHighlight(info);

    if (info.iframeOriginHost) {
      domainRow.style.display = "flex";
      domainCheck.checked = true;
      domainText.textContent = `同时屏蔽来源域名 ||${info.iframeOriginHost}^`;
    } else {
      domainRow.style.display = "none";
      domainCheck.checked = false;
    }

    if (previewHidden) {
      applyPreviewStyle(selectedEl);
    }
  }

  function selectCandidateAt(nextIdx: number): void {
    if (candidates.length === 0) return;
    const clamped = Math.max(0, Math.min(candidates.length - 1, nextIdx));
    candidateIdx = clamped;
    const info = candidates[clamped];
    if (locked) {
      originalEl = info.el;
      depth = 0;
      slider.value = "0";
      applyDepth();
    } else {
      paintHighlight(info);
    }
  }

  function cleanup(): void {
    if (previewHidden) restorePreviewStyle();
    window.removeEventListener("keydown", onKey, true);
    host.remove();
  }

  function onMove(e: MouseEvent): void {
    if (locked) return;
    candidates = collectCandidatesAtPoint(e.clientX, e.clientY);
    candidateIdx = Math.min(candidateIdx, Math.max(0, candidates.length - 1));
    paintHighlight(candidates[candidateIdx] ?? null);
  }

  function onWheel(e: WheelEvent): void {
    if (candidates.length <= 1) return;
    e.preventDefault();
    e.stopPropagation();
    selectCandidateAt(candidateIdx + (e.deltaY > 0 ? 1 : -1));
  }

  function onClick(e: MouseEvent): void {
    if (locked) return;
    e.preventDefault();
    e.stopPropagation();
    candidates = collectCandidatesAtPoint(e.clientX, e.clientY);
    const chosen = candidates[Math.min(candidateIdx, Math.max(0, candidates.length - 1))];
    if (!chosen) return;
    locked = true;
    shield.classList.add("locked");
    originalEl = chosen.el;
    depth = 0;
    slider.value = "0";
    hint.textContent = "已锁定目标：可切换图层、直接编辑选择器并预览隐藏";
    selectorInput.style.display = "block";
    controls.style.display = "block";
    reselectBtn.style.display = "inline-flex";
    blockBtn.style.display = "inline-flex";
    applyDepth();
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === "Escape") {
      cleanup();
    } else if (e.key === "ArrowUp" && candidates.length > 1) {
      e.preventDefault();
      selectCandidateAt(candidateIdx - 1);
    } else if (e.key === "ArrowDown" && candidates.length > 1) {
      e.preventDefault();
      selectCandidateAt(candidateIdx + 1);
    }
  }

  prevLayerBtn.addEventListener("click", () => selectCandidateAt(candidateIdx - 1));
  nextLayerBtn.addEventListener("click", () => selectCandidateAt(candidateIdx + 1));

  slider.addEventListener("input", () => {
    depth = Number(slider.value) || 0;
    applyDepth();
  });

  previewCheck.addEventListener("change", () => {
    if (!selectedEl) return;
    if (previewCheck.checked) {
      previewHidden = true;
      applyPreviewStyle(selectedEl);
    } else {
      restorePreviewStyle();
      previewHidden = false;
    }
  });

  reselectBtn.addEventListener("click", () => {
    if (previewHidden) restorePreviewStyle();
    locked = false;
    previewHidden = false;
    previewCheck.checked = false;
    shield.classList.remove("locked");
    selectorInput.style.display = "none";
    controls.style.display = "none";
    domainRow.style.display = "none";
    reselectBtn.style.display = "none";
    blockBtn.style.display = "none";
    hint.textContent = "悬停目标，滚轮或 ↑/↓ 可穿透全屏 iframe / 警示框切换图层，点击锁定（Esc 退出）";
  });

  cancelBtn.addEventListener("click", cleanup);

  blockBtn.addEventListener("click", async () => {
    if (!selectedEl) return;
    const selector = selectorInput.value.trim() || computeSelector(selectedEl);
    const curInfo = describeCandidate(selectedEl);
    applyPreviewStyle(selectedEl);
    if (selectedEl.tagName === "IFRAME" && selectedEl.parentElement === document.documentElement) {
      selectedEl.setAttribute("src", "about:blank");
      selectedEl.remove();
    }

    await chrome.runtime.sendMessage({
      type: "ADD_COSMETIC_RULE",
      domain: location.hostname,
      selector,
    });

    if (domainCheck.checked && curInfo.iframeOriginHost) {
      await chrome.runtime.sendMessage({
        type: "ADD_QUICK_RULE",
        rule: `||${curInfo.iframeOriginHost}^`,
        comment: "Blocked third-party iframe origin via Element Picker",
      });
    }

    previewHidden = false;
    savedInlineStyle = null;
    cleanup();
  });

  shield.addEventListener("mousemove", onMove);
  shield.addEventListener("wheel", onWheel, { passive: false });
  shield.addEventListener("click", onClick);
  window.addEventListener("keydown", onKey, true);
})();
