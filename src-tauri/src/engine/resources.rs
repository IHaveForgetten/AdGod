use adblock::resources::{MimeType, PermissionMask, Resource, ResourceType};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;

const TRANSPARENT_GIF_1X1: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xff, 0xff, 0xff, 0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3b,
];

// Minimal valid silent MPEG-1 Layer III frame (104 bytes)
const SILENT_MP3_FRAME: &[u8] = &[
    0xff, 0xf3, 0x40, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

// Minimal MP4 ftyp header stub
const EMPTY_MP4_STUB: &[u8] = &[
    0x00, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'm', b'p', b'4', b'2', 0x00, 0x00, 0x00,
    0x00, b'm', b'p', b'4', b'2', b'i', b's', b'o', b'm',
];

fn mime_text(name: &str, aliases: &[&str], mime: MimeType, body: &str) -> Resource {
    Resource {
        name: name.to_string(),
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        kind: ResourceType::Mime(mime),
        content: BASE64_STANDARD.encode(body.as_bytes()),
        dependencies: vec![],
        permission: PermissionMask::default(),
    }
}

fn mime_bytes(name: &str, aliases: &[&str], mime: MimeType, body: &[u8]) -> Resource {
    Resource {
        name: name.to_string(),
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        kind: ResourceType::Mime(mime),
        content: BASE64_STANDARD.encode(body),
        dependencies: vec![],
        permission: PermissionMask::default(),
    }
}

fn scriptlet(name: &str, aliases: &[&str], js: &str) -> Resource {
    Resource {
        name: name.to_string(),
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        kind: ResourceType::Template,
        content: BASE64_STANDARD.encode(js.as_bytes()),
        dependencies: vec![],
        permission: PermissionMask::default(),
    }
}

pub fn decode_redirect_data_uri(uri: &str) -> Option<(String, Vec<u8>)> {
    let rest = uri.strip_prefix("data:")?;
    let (meta, b64) = rest.split_once(',')?;
    let mime = meta.strip_suffix(";base64")?;
    let bytes = BASE64_STANDARD.decode(b64.trim()).ok()?;
    Some((mime.to_string(), bytes))
}

pub fn builtin_resources() -> Vec<Resource> {
    vec![
        // ---------------- $redirect stub resources ----------------
        mime_text("noopjs", &["noop.js", "empty", "blank-js"], MimeType::ApplicationJavascript, "(function(){})();"),
        mime_text("noopcss", &["noop.css", "blank-css"], MimeType::TextCss, "/* noop */"),
        mime_text("nooptext", &["noop.txt", "blank-text", "noopjson", "noop.json"], MimeType::TextPlain, ""),
        mime_text(
            "noophtml",
            &["noopframe", "noop.html", "blank-html"],
            MimeType::TextHtml,
            "<!doctype html><html><head></head><body></body></html>",
        ),
        mime_bytes(
            "1x1.gif",
            &["1x1-transparent.gif", "2x2.png", "3x2.png", "32x32.png"],
            MimeType::ImageGif,
            TRANSPARENT_GIF_1X1,
        ),
        mime_bytes("noopmp3-0.1s", &["noop-0.1s.mp3", "blank-mp3"], MimeType::AudioMp3, SILENT_MP3_FRAME),
        mime_bytes("noopmp4-1s", &["noop-1s.mp4", "blank-mp4"], MimeType::VideoMp4, EMPTY_MP4_STUB),
        mime_text(
            "googlesyndication_adsbygoogle.js",
            &["googlesyndication-adsbygoogle", "adsbygoogle.js"],
            MimeType::ApplicationJavascript,
            r#"(function(){
  if (!window.adsbygoogle) {
    window.adsbygoogle = {
      loaded: true,
      push: function() { return 0; }
    };
  }
})();"#,
        ),
        mime_text(
            "google-analytics_analytics.js",
            &["google-analytics", "analytics.js", "googletagmanager_gtm.js", "gtm.js", "google-analytics_ga.js"],
            MimeType::ApplicationJavascript,
            r#"(function(){
  var noop = function() {};
  if (!window.ga) { window.ga = noop; window.ga.q = []; window.ga.l = Date.now(); }
  if (!window.gtag) { window.gtag = noop; }
  if (!window.dataLayer) { window.dataLayer = { push: function() { return 0; } }; }
  if (!window._gat) { window._gat = { _getTracker: function() { return { _trackPageview: noop, _trackEvent: noop, _initData: noop }; } }; }
})();"#,
        ),
        mime_text(
            "googletagservices_gpt.js",
            &["googletagservices-gpt", "gpt.js"],
            MimeType::ApplicationJavascript,
            r#"(function(){
  var noop = function() { return slot; };
  var slot = {
    addService: noop, setTargeting: noop, clearTargeting: noop,
    defineSizeMapping: noop, setCollapseEmptyDiv: noop, getSlotElementId: function(){ return ''; }
  };
  var pubads = {
    enableSingleRequest: noop, collapseEmptyDivs: noop, setTargeting: noop,
    addEventListener: noop, refresh: noop, disableInitialLoad: noop,
    enableServices: noop, getSlots: function(){ return []; }
  };
  window.googletag = window.googletag || { cmd: [] };
  window.googletag.apiReady = true;
  window.googletag.pubads = function() { return pubads; };
  window.googletag.defineSlot = function() { return slot; };
  window.googletag.defineOutOfPageSlot = function() { return slot; };
  window.googletag.display = noop;
  window.googletag.enableServices = noop;
  window.googletag.sizeMapping = function() { return { addSize: function(){ return this; }, build: function(){ return []; } }; };
  if (Array.isArray(window.googletag.cmd)) {
    while (window.googletag.cmd.length) {
      try { window.googletag.cmd.shift()(); } catch (e) {}
    }
    window.googletag.cmd.push = function(fn) { try { if (typeof fn === 'function') fn(); } catch (e) {} return 0; };
  }
})();"#,
        ),
        mime_text(
            "google-ima.js",
            &["google-ima3", "ima3.js"],
            MimeType::ApplicationJavascript,
            r#"(function(){
  var noop = function() {};
  var EventTarget = function() { this.addEventListener = noop; this.removeEventListener = noop; };
  window.google = window.google || {};
  window.google.ima = window.google.ima || {
    AdDisplayContainer: function() { this.initialize = noop; this.destroy = noop; },
    AdsLoader: function() { EventTarget.call(this); this.requestAds = noop; this.contentComplete = noop; this.destroy = noop; this.getSettings = function(){ return { setLocale: noop, setVpaidMode: noop, setAutoPlayAdBreaks: noop }; }; },
    AdsRequest: function() {},
    AdsRenderingSettings: function() {},
    AdsManagerLoadedEvent: { Type: { ADS_MANAGER_LOADED: 'adsManagerLoaded' } },
    AdErrorEvent: { Type: { AD_ERROR: 'adError' } },
    AdEvent: { Type: { LOADED: 'loaded', STARTED: 'started', COMPLETE: 'complete', ALL_ADS_COMPLETED: 'allAdsCompleted', CONTENT_PAUSE_REQUESTED: 'contentPauseRequested', CONTENT_RESUME_REQUESTED: 'contentResumeRequested' } },
    ViewMode: { NORMAL: 'normal', FULLSCREEN: 'fullscreen' },
    ImaSdkSettings: { VpaidMode: { DISABLED: 0, ENABLED: 1, INSECURE: 2 } },
    OmidAccessMode: { FULL: 'full', DOMAIN: 'domain', LIMITED: 'limited' }
  };
})();"#,
        ),
        mime_text(
            "scorecardresearch_beacon.js",
            &["scorecardresearch-beacon"],
            MimeType::ApplicationJavascript,
            "window.COMSCORE = { purge: function(){}, beacon: function(){} };",
        ),
        mime_text(
            "amazon_apstag.js",
            &["amazon-apstag"],
            MimeType::ApplicationJavascript,
            "window.apstag = { init: function(){}, fetchBids: function(_, cb){ if (typeof cb === 'function') cb([]); }, setDisplayBids: function(){}, targetingKeys: function(){ return []; } };",
        ),
        mime_text(
            "prebid-ads.js",
            &["prebid", "hd-main.js"],
            MimeType::ApplicationJavascript,
            "window.canRunAds = true; window.isAdBlockActive = false; window.pbjs = window.pbjs || { que: [], requestBids: function(){}, setConfig: function(){}, addAdUnits: function(){} };",
        ),
        mime_text(
            "fuckadblock.js-3.2.0",
            &["nofab.js", "blockadblock"],
            MimeType::ApplicationJavascript,
            r#"(function(){
  var Fab = function() {};
  Fab.prototype = {
    check: function() { return false; },
    clearEvent: function() { return this; },
    emitEvent: function() { return this; },
    on: function(detected, fn) { if (!detected && typeof fn === 'function') { setTimeout(fn, 1); } return this; },
    onDetected: function() { return this; },
    onNotDetected: function(fn) { if (typeof fn === 'function') { setTimeout(fn, 1); } return this; },
    setOption: function() { return this; }
  };
  var inst = new Fab();
  window.fuckAdBlock = inst;
  window.FuckAdBlock = Fab;
  window.blockAdBlock = inst;
  window.BlockAdBlock = Fab;
  window.sniffAdBlock = inst;
  window.SniffAdBlock = Fab;
})();"#,
        ),
        mime_text(
            "baidu-hm.js",
            &["hm.baidu.com/hm.js"],
            MimeType::ApplicationJavascript,
            "window._hmt = window._hmt || { push: function(){ return 0; } };",
        ),

        // ---------------- Scriptlets (##+js(...) / #%#//scriptlet(...)) ----------------
        scriptlet(
            "set-constant",
            &["set", "set.js", "set-constant.js"],
            r#"(function(){
  var chain = '{{1}}';
  var rawVal = '{{2}}';
  if (!chain || chain === '{{1}}') return;
  var value;
  if (rawVal === 'true') value = true;
  else if (rawVal === 'false') value = false;
  else if (rawVal === 'undefined' || rawVal === '{{2}}') value = undefined;
  else if (rawVal === 'null') value = null;
  else if (rawVal === 'emptyObj') value = {};
  else if (rawVal === 'emptyArr') value = [];
  else if (rawVal === 'noopFunc') value = function() {};
  else if (rawVal === 'trueFunc') value = function() { return true; };
  else if (rawVal === 'falseFunc') value = function() { return false; };
  else if (rawVal === '0') value = 0;
  else if (rawVal === '1') value = 1;
  else if (rawVal === '-1') value = -1;
  else if (rawVal === "''") value = '';
  else if (/^-?\d+(\.\d+)?$/.test(rawVal)) value = Number(rawVal);
  else value = rawVal;
  var parts = chain.split('.');
  var cur = window;
  for (var i = 0; i < parts.length - 1; i++) {
    if (cur[parts[i]] === undefined || cur[parts[i]] === null) cur[parts[i]] = {};
    cur = cur[parts[i]];
  }
  var leaf = parts[parts.length - 1];
  try {
    Object.defineProperty(cur, leaf, {
      configurable: true,
      get: function() { return value; },
      set: function() {}
    });
  } catch (e) { try { cur[leaf] = value; } catch (e2) {} }
})();"#,
        ),
        scriptlet(
            "abort-on-property-read",
            &["aopr", "aopr.js", "abort-on-property-read.js"],
            r#"(function(){
  var chain = '{{1}}';
  if (!chain || chain === '{{1}}') return;
  var magic = String.fromCharCode(65 + Math.floor(Math.random() * 26)) + Math.random().toString(36).slice(2);
  var abort = function() { throw new ReferenceError(magic); };
  var parts = chain.split('.');
  var cur = window;
  for (var i = 0; i < parts.length - 1; i++) {
    if (!cur || typeof cur !== 'object') return;
    cur = cur[parts[i]];
  }
  var leaf = parts[parts.length - 1];
  try {
    Object.defineProperty(cur, leaf, { get: abort, set: function(){}, configurable: true });
  } catch (e) {}
  window.addEventListener('error', function(ev) {
    if (ev && ev.message && ev.message.indexOf(magic) !== -1) {
      ev.preventDefault();
      ev.stopImmediatePropagation();
      return true;
    }
  }, true);
})();"#,
        ),
        scriptlet(
            "abort-on-property-write",
            &["aopw", "aopw.js", "abort-on-property-write.js"],
            r#"(function(){
  var chain = '{{1}}';
  if (!chain || chain === '{{1}}') return;
  var magic = String.fromCharCode(65 + Math.floor(Math.random() * 26)) + Math.random().toString(36).slice(2);
  var parts = chain.split('.');
  var cur = window;
  for (var i = 0; i < parts.length - 1; i++) {
    if (!cur || typeof cur !== 'object') return;
    cur = cur[parts[i]];
  }
  var leaf = parts[parts.length - 1];
  try {
    var origVal = cur[leaf];
    Object.defineProperty(cur, leaf, {
      get: function() { return origVal; },
      set: function() { throw new ReferenceError(magic); },
      configurable: true
    });
  } catch (e) {}
  window.addEventListener('error', function(ev) {
    if (ev && ev.message && ev.message.indexOf(magic) !== -1) {
      ev.preventDefault();
      ev.stopImmediatePropagation();
      return true;
    }
  }, true);
})();"#,
        ),
        scriptlet(
            "abort-current-inline-script",
            &["acis", "acis.js", "abort-current-inline-script.js", "abort-current-script"],
            r#"(function(){
  var prop = '{{1}}';
  var search = '{{2}}';
  if (!prop || prop === '{{1}}') return;
  if (search === '{{2}}') search = '';
  var re = null;
  if (search) {
    try { re = (search[0] === '/' && search.lastIndexOf('/') > 0) ? new RegExp(search.slice(1, search.lastIndexOf('/')), search.slice(search.lastIndexOf('/') + 1)) : new RegExp(search.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var magic = 'adgod_acis_' + Math.random().toString(36).slice(2);
  var parts = prop.split('.');
  var cur = window;
  for (var i = 0; i < parts.length - 1; i++) {
    if (!cur || typeof cur !== 'object') return;
    cur = cur[parts[i]];
  }
  var leaf = parts[parts.length - 1];
  try {
    var val = cur[leaf];
    Object.defineProperty(cur, leaf, {
      configurable: true,
      get: function() {
        var cs = document.currentScript;
        if (cs && (!re || re.test(cs.textContent || ''))) throw new ReferenceError(magic);
        return val;
      },
      set: function(v) { val = v; }
    });
  } catch (e) {}
  window.addEventListener('error', function(ev) {
    if (ev && ev.message && ev.message.indexOf(magic) !== -1) {
      ev.preventDefault();
      ev.stopImmediatePropagation();
      return true;
    }
  }, true);
})();"#,
        ),
        scriptlet(
            "no-setTimeout-if",
            &["nostif", "nostif.js", "prevent-setTimeout", "setTimeout-defuser", "setTimeout-defuser.js"],
            r#"(function(){
  var needle = '{{1}}';
  var delay = '{{2}}';
  if (needle === '{{1}}') needle = '';
  if (delay === '{{2}}') delay = '';
  var re = null;
  if (needle) {
    try { re = (needle[0] === '/' && needle.lastIndexOf('/') > 0) ? new RegExp(needle.slice(1, needle.lastIndexOf('/')), needle.slice(needle.lastIndexOf('/') + 1)) : new RegExp(needle.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var orig = window.setTimeout;
  window.setTimeout = function(fn, t) {
    var src = String(fn);
    var matchNeedle = !re || re.test(src);
    var matchDelay = !delay || String(t) === delay;
    if (matchNeedle && matchDelay) return 0;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "no-setInterval-if",
            &["nosiif", "nosiif.js", "prevent-setInterval", "setInterval-defuser", "setInterval-defuser.js"],
            r#"(function(){
  var needle = '{{1}}';
  var delay = '{{2}}';
  if (needle === '{{1}}') needle = '';
  if (delay === '{{2}}') delay = '';
  var re = null;
  if (needle) {
    try { re = (needle[0] === '/' && needle.lastIndexOf('/') > 0) ? new RegExp(needle.slice(1, needle.lastIndexOf('/')), needle.slice(needle.lastIndexOf('/') + 1)) : new RegExp(needle.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var orig = window.setInterval;
  window.setInterval = function(fn, t) {
    var src = String(fn);
    var matchNeedle = !re || re.test(src);
    var matchDelay = !delay || String(t) === delay;
    if (matchNeedle && matchDelay) return 0;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "addEventListener-defuser",
            &["aeld", "aeld.js", "prevent-addEventListener", "no-addEventListener-if"],
            r#"(function(){
  var typePat = '{{1}}';
  var fnPat = '{{2}}';
  if (typePat === '{{1}}') typePat = '';
  if (fnPat === '{{2}}') fnPat = '';
  var makeRe = function(p) {
    if (!p) return null;
    try { return (p[0] === '/' && p.lastIndexOf('/') > 0) ? new RegExp(p.slice(1, p.lastIndexOf('/')), p.slice(p.lastIndexOf('/') + 1)) : new RegExp(p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) { return null; }
  };
  var typeRe = makeRe(typePat);
  var fnRe = makeRe(fnPat);
  var orig = EventTarget.prototype.addEventListener;
  EventTarget.prototype.addEventListener = function(type, listener, opts) {
    if ((!typeRe || typeRe.test(String(type))) && (!fnRe || fnRe.test(String(listener)))) return;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "window.open-defuser",
            &["nowoif", "nowoif.js", "prevent-window-open"],
            r#"(function(){
  var pat = '{{1}}';
  if (pat === '{{1}}') pat = '';
  var re = null;
  if (pat) {
    try { re = (pat[0] === '/' && pat.lastIndexOf('/') > 0) ? new RegExp(pat.slice(1, pat.lastIndexOf('/')), pat.slice(pat.lastIndexOf('/') + 1)) : new RegExp(pat.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var orig = window.open;
  window.open = function(url) {
    if (!re || re.test(String(url || ''))) return null;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "no-fetch-if",
            &["prevent-fetch", "no-fetch-if.js"],
            r#"(function(){
  var pat = '{{1}}';
  if (pat === '{{1}}') pat = '';
  var re = null;
  if (pat) {
    try { re = (pat[0] === '/' && pat.lastIndexOf('/') > 0) ? new RegExp(pat.slice(1, pat.lastIndexOf('/')), pat.slice(pat.lastIndexOf('/') + 1)) : new RegExp(pat.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var orig = window.fetch;
  if (!orig) return;
  window.fetch = function(input, init) {
    var u = typeof input === 'string' ? input : (input && input.url) || '';
    if (re && re.test(u)) return Promise.resolve(new Response('', { status: 200, statusText: 'OK' }));
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "no-xhr-if",
            &["prevent-xhr", "no-xhr-if.js"],
            r#"(function(){
  var pat = '{{1}}';
  if (pat === '{{1}}') pat = '';
  var re = null;
  if (pat) {
    try { re = (pat[0] === '/' && pat.lastIndexOf('/') > 0) ? new RegExp(pat.slice(1, pat.lastIndexOf('/')), pat.slice(pat.lastIndexOf('/') + 1)) : new RegExp(pat.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var origOpen = XMLHttpRequest.prototype.open;
  var origSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function(method, url) {
    this.__adgodBlockedXhr = !!(re && re.test(String(url || '')));
    return origOpen.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function() {
    if (this.__adgodBlockedXhr) return;
    return origSend.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "remove-attr",
            &["ra", "ra.js", "remove-attr.js"],
            r#"(function(){
  var attrs = '{{1}}';
  var sel = '{{2}}';
  if (!attrs || attrs === '{{1}}') return;
  if (sel === '{{2}}' || !sel) sel = '[' + attrs.split(/\s*\|\s*/).join('],[') + ']';
  var list = attrs.split(/\s*\|\s*/);
  var run = function() {
    try {
      var nodes = document.querySelectorAll(sel);
      for (var i = 0; i < nodes.length; i++) {
        for (var j = 0; j < list.length; j++) nodes[i].removeAttribute(list[j]);
      }
    } catch (e) {}
  };
  run();
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run);
  try { new MutationObserver(run).observe(document.documentElement || document, { childList: true, subtree: true, attributes: true }); } catch (e) {}
})();"#,
        ),
        scriptlet(
            "remove-class",
            &["rc", "rc.js", "remove-class.js"],
            r#"(function(){
  var classes = '{{1}}';
  var sel = '{{2}}';
  if (!classes || classes === '{{1}}') return;
  var list = classes.split(/\s*\|\s*/);
  if (sel === '{{2}}' || !sel) sel = '.' + list.join(',.');
  var run = function() {
    try {
      var nodes = document.querySelectorAll(sel);
      for (var i = 0; i < nodes.length; i++) {
        for (var j = 0; j < list.length; j++) nodes[i].classList.remove(list[j]);
      }
    } catch (e) {}
  };
  run();
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run);
  try { new MutationObserver(run).observe(document.documentElement || document, { childList: true, subtree: true, attributes: true }); } catch (e) {}
})();"#,
        ),
        scriptlet(
            "json-prune",
            &["json-prune.js"],
            r#"(function(){
  var propsRaw = '{{1}}';
  if (!propsRaw || propsRaw === '{{1}}') return;
  var paths = propsRaw.trim().split(/\s+/);
  var origParse = JSON.parse;
  var prune = function(obj, path) {
    var parts = path.split('.');
    var cur = obj;
    for (var i = 0; i < parts.length - 1; i++) {
      if (!cur || typeof cur !== 'object') return;
      cur = cur[parts[i]];
    }
    if (cur && typeof cur === 'object') delete cur[parts[parts.length - 1]];
  };
  JSON.parse = function() {
    var res = origParse.apply(this, arguments);
    if (res && typeof res === 'object') {
      for (var i = 0; i < paths.length; i++) {
        try { prune(res, paths[i]); } catch (e) {}
      }
    }
    return res;
  };
})();"#,
        ),
        scriptlet(
            "prevent-bab",
            &["bab-defuser", "bab-defuser.js", "nobab", "nobab.js"],
            r#"(function(){
  var orig = window.setTimeout;
  window.setTimeout = function(fn, t) {
    var s = String(fn);
    if (/BlockAdBlock|fuckAdBlock|adsbox|adBlockDetected/i.test(s)) return 0;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "noeval-if",
            &["prevent-eval-if", "noeval-silent", "noeval"],
            r#"(function(){
  var pat = '{{1}}';
  if (pat === '{{1}}') pat = '';
  var re = null;
  if (pat) {
    try { re = (pat[0] === '/' && pat.lastIndexOf('/') > 0) ? new RegExp(pat.slice(1, pat.lastIndexOf('/')), pat.slice(pat.lastIndexOf('/') + 1)) : new RegExp(pat.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')); } catch (e) {}
  }
  var orig = window.eval;
  window.eval = function(code) {
    if (!re || re.test(String(code || ''))) return undefined;
    return orig.apply(this, arguments);
  };
})();"#,
        ),
        scriptlet(
            "set-local-storage-item",
            &[],
            r#"(function(){
  var k = '{{1}}'; var v = '{{2}}';
  if (!k || k === '{{1}}') return;
  if (v === '{{2}}') v = '';
  try { localStorage.setItem(k, v); } catch (e) {}
})();"#,
        ),
        scriptlet(
            "set-session-storage-item",
            &[],
            r#"(function(){
  var k = '{{1}}'; var v = '{{2}}';
  if (!k || k === '{{1}}') return;
  if (v === '{{2}}') v = '';
  try { sessionStorage.setItem(k, v); } catch (e) {}
})();"#,
        ),
        scriptlet(
            "disable-newtab-links",
            &[],
            r#"(function(){
  document.addEventListener('click', function(ev) {
    var a = ev.target && ev.target.closest ? ev.target.closest('a[target="_blank"]') : null;
    if (a) a.removeAttribute('target');
  }, true);
})();"#,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use adblock::resources::InMemoryResourceStorage;

    #[test]
    fn all_builtin_resources_register_without_name_or_alias_collisions() {
        let mut storage = InMemoryResourceStorage::default();
        let list = builtin_resources();
        assert!(list.len() >= 30);
        for res in list {
            let name = res.name.clone();
            let res_add = storage.add_resource(res);
            assert!(res_add.is_ok(), "Duplicate/invalid resource {name}: {res_add:?}");
        }
    }

    #[test]
    fn decodes_redirect_data_uri() {
        let uri = format!("data:image/gif;base64,{}", BASE64_STANDARD.encode(TRANSPARENT_GIF_1X1));
        let (mime, bytes) = decode_redirect_data_uri(&uri).unwrap();
        assert_eq!(mime, "image/gif");
        assert_eq!(bytes, TRANSPARENT_GIF_1X1);
    }
}
