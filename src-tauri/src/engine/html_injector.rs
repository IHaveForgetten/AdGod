use flate2::read::{GzDecoder, ZlibDecoder};
use hyper::header::{HeaderMap, HeaderValue, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use std::io::Read;

const MAX_INJECT_BYTES: usize = 8 * 1024 * 1024;

pub fn is_html_response(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|ct| ct.to_ascii_lowercase().contains("text/html"))
        .unwrap_or(false)
}

pub fn decode_body(headers: &HeaderMap, raw: &[u8]) -> Option<Vec<u8>> {
    if raw.len() > MAX_INJECT_BYTES {
        return None;
    }
    let encoding = headers
        .get(CONTENT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut out = Vec::new();
    match encoding.as_str() {
        "" | "identity" => return Some(raw.to_vec()),
        "gzip" | "x-gzip" => {
            GzDecoder::new(raw).read_to_end(&mut out).ok()?;
        }
        "deflate" => {
            ZlibDecoder::new(raw).read_to_end(&mut out).ok()?;
        }
        "br" => {
            brotli::Decompressor::new(raw, 4096)
                .read_to_end(&mut out)
                .ok()?;
        }
        _ => return None,
    }
    if out.len() > MAX_INJECT_BYTES {
        return None;
    }
    Some(out)
}

pub fn build_dom_shield_script(domain_selectors: &[String], procedural_actions: &[String]) -> String {
    let selectors_json = serde_json::to_string(domain_selectors).unwrap_or_else(|_| "[]".into());
    let proc_json = serde_json::to_string(procedural_actions).unwrap_or_else(|_| "[]".into());
    format!(
        r#"(function() {{
  if (window.__adgodDomShieldActive) return;
  window.__adgodDomShieldActive = true;
  var SELECTORS = {selectors_json};
  var PROC_RULES = {proc_json}.map(function(s) {{ try {{ return JSON.parse(s); }} catch (e) {{ return null; }} }}).filter(Boolean);
  var HOST = (location.hostname || '').toLowerCase();
  var IS_HUANG1111 = HOST === 'pan.huang1111.cn' || HOST.endsWith('.pan.huang1111.cn');
  var applying = false;
  var pending = false;

  function isExtOwned(el) {{
    return !el || el.id === 'adgod-picker-host' || el.id === 'adgod-ext-toast-host';
  }}

  function isThirdParty(src) {{
    if (!src || !/^https?:\/\//i.test(src)) return false;
    try {{
      var h = new URL(src, location.href).hostname.toLowerCase();
      return h !== HOST && !h.endsWith('.' + HOST) && !HOST.endsWith('.' + h);
    }} catch (e) {{
      return false;
    }}
  }}

  function hideEl(el) {{
    if (isExtOwned(el)) return;
    if (el.style) {{
      el.style.setProperty('display', 'none', 'important');
      el.style.setProperty('visibility', 'hidden', 'important');
      el.style.setProperty('pointer-events', 'none', 'important');
      el.style.setProperty('opacity', '0', 'important');
    }}
    if (el.tagName === 'IFRAME') {{
      var parent = el.parentElement;
      var cs = getComputedStyle(el);
      var z = parseInt(cs.zIndex, 10) || 0;
      if (parent === document.documentElement || (parent === document.body && cs.position === 'fixed' && z >= 2147483640)) {{
        try {{ el.setAttribute('src', 'about:blank'); el.remove(); }} catch (e) {{}}
      }}
    }}
  }}

  function run() {{
    if (applying || !document.documentElement) return;
    applying = true;
    try {{
      var metas = document.querySelectorAll('meta#cloudreve-vignette-original, script[data-cloudreve-ad-script]');
      for (var i = 0; i < metas.length; i++) metas[i].remove();

      var zoned = document.querySelectorAll('script[data-zone]');
      for (var j = 0; j < zoned.length; j++) {{
        var s = zoned[j].getAttribute('src') || '';
        if (/vignette\.min\.js|tag\.min\.js|nap5k\.com|n6wxm\.com|monetag|propeller|rtmark\.net|ldrws\.com|jhnwr\.com/i.test(s) || (IS_HUANG1111 && isThirdParty(s))) {{
          zoned[j].remove();
        }}
      }}

      var frames = document.querySelectorAll('[data-cloudreve-ad-control], [data-cloudreve-vignette-frame], [data-cloudreve-ad-region], [class*="cloudreve-ad-region"]');
      for (var k = 0; k < frames.length; k++) hideEl(frames[k]);

      var iframeSel = IS_HUANG1111 ? 'html > iframe, body > iframe' : 'html > iframe';
      var floatingIframes = document.querySelectorAll(iframeSel);
      for (var m = 0; m < floatingIframes.length; m++) {{
        var f = floatingIframes[m];
        if (isExtOwned(f)) continue;
        var cs = getComputedStyle(f);
        var z = parseInt(cs.zIndex, 10) || 0;
        var isHtmlChild = f.parentElement === document.documentElement;
        if ((IS_HUANG1111 && isHtmlChild) || (cs.position === 'fixed' && z >= 2147483640)) {{
          hideEl(f);
        }}
      }}

      for (var n = 0; n < SELECTORS.length; n++) {{
        try {{
          var matched = document.querySelectorAll(SELECTORS[n]);
          for (var p = 0; p < matched.length; p++) hideEl(matched[p]);
        }} catch (e) {{}}
      }}

      for (var q = 0; q < PROC_RULES.length; q++) {{
        try {{
          var pr = PROC_RULES[q];
          var ops = pr.selector || [];
          if (!ops.length || ops[0].type !== 'css-selector') continue;
          var nodes = document.querySelectorAll(ops[0].arg);
          var act = pr.action;
          for (var r = 0; r < nodes.length; r++) {{
            var node = nodes[r];
            if (isExtOwned(node)) continue;
            var ok = true;
            for (var o = 1; o < ops.length; o++) {{
              var op = ops[o];
              if (op.type === 'has-text' && ((node.textContent || '').indexOf(op.arg) === -1)) {{ ok = false; break; }}
              if (op.type === 'min-text-length' && ((node.textContent || '').length < parseInt(op.arg, 10))) {{ ok = false; break; }}
            }}
            if (!ok) continue;
            if (!act) hideEl(node);
            else if (act.type === 'remove') {{ try {{ node.remove(); }} catch (e) {{}} }}
            else if (act.type === 'remove-attr' && act.arg) node.removeAttribute(act.arg);
            else if (act.type === 'remove-class' && act.arg) node.classList.remove(act.arg);
          }}
        }} catch (e) {{}}
      }}
    }} finally {{
      applying = false;
    }}
  }}

  function schedule() {{
    if (pending) return;
    pending = true;
    (window.requestAnimationFrame || setTimeout)(function() {{ pending = false; run(); }});
  }}

  run();
  try {{
    var mo = new MutationObserver(function() {{ if (!applying) schedule(); }});
    mo.observe(document.documentElement, {{ childList: true, subtree: true, attributes: true, attributeFilter: ['style', 'class'] }});
  }} catch (e) {{}}
}})();"#
    )
}

pub fn inject_into_html(
    headers: &mut HeaderMap,
    raw_body: Vec<u8>,
    cosmetic_selectors: &[String],
    injected_css: &str,
    head_scripts: &[(&str, &str)],  // injected early (scriptlets)
    extra_scripts: &[(&str, &str)], // (name, js_code)
    html_rules: &[crate::engine::html_filter::HtmlFilterRule],
) -> (Vec<u8>, bool, usize) {
    let has_cosmetic = !cosmetic_selectors.is_empty() || !injected_css.trim().is_empty();
    let has_scripts = !head_scripts.is_empty() || !extra_scripts.is_empty();
    let has_html_rules = !html_rules.is_empty();
    if (!has_cosmetic && !has_scripts && !has_html_rules) || !is_html_response(headers) {
        return (raw_body, false, 0);
    }

    let Some(decoded) = decode_body(headers, &raw_body) else {
        return (raw_body, false, 0);
    };
    let Ok(mut html) = String::from_utf8(decoded) else {
        return (raw_body, false, 0);
    };

    let mut html_removed = 0usize;
    if has_html_rules {
        let refs: Vec<&crate::engine::html_filter::HtmlFilterRule> = html_rules.iter().collect();
        let (filtered, removed) = crate::engine::html_filter::apply_html_filters(&html, &refs);
        if removed > 0 {
            html = filtered;
            html_removed = removed;
        }
    }

    let mut head_snippet = String::new();
    for (name, code) in head_scripts {
        let safe_code = code.replace("</script", "<\\/script").replace("</SCRIPT", "<\\/SCRIPT");
        let safe_name = name.replace('"', "'");
        head_snippet.push_str(&format!(
            "<script data-adgod=\"1\" data-script-name=\"{safe_name}\">\ntry {{\n{safe_code}\n}} catch (e) {{ console.warn('[AdGod]', e); }}\n</script>\n"
        ));
    }

    let mut snippet = String::new();
    if has_cosmetic {
        snippet.push_str("\n<style id=\"adgod-cosmetic\">");
        for chunk in cosmetic_selectors.chunks(200) {
            if !chunk.is_empty() {
                snippet.push_str(&chunk.join(", "));
                snippet.push_str(" { display: none !important; visibility: hidden !important; }\n");
            }
        }
        if !injected_css.trim().is_empty() {
            snippet.push_str(injected_css);
            snippet.push('\n');
        }
        snippet.push_str("</style>\n");
    }

    for (name, code) in extra_scripts {
        let safe_code = code.replace("</script", "<\\/script").replace("</SCRIPT", "<\\/SCRIPT");
        let safe_name = name.replace('"', "'");
        snippet.push_str(&format!(
            "<script data-adgod=\"1\" data-script-name=\"{safe_name}\">\ntry {{\n{safe_code}\n}} catch (e) {{ console.warn('[AdGod]', e); }}\n</script>\n"
        ));
    }

    let mut updated = html;
    if !head_snippet.is_empty() {
        let lower = updated.to_ascii_lowercase();
        if let Some(pos) = lower.find("<head").and_then(|s| lower[s..].find('>').map(|o| s + o + 1)) {
            let mut s = String::with_capacity(updated.len() + head_snippet.len());
            s.push_str(&updated[..pos]);
            s.push('\n');
            s.push_str(&head_snippet);
            s.push_str(&updated[pos..]);
            updated = s;
        } else {
            snippet.insert_str(0, &head_snippet);
        }
    }

    if !snippet.is_empty() {
        let lower = updated.to_ascii_lowercase();
        updated = if let Some(idx) = lower.find("</head>") {
            let mut s = String::with_capacity(updated.len() + snippet.len());
            s.push_str(&updated[..idx]);
            s.push_str(&snippet);
            s.push_str(&updated[idx..]);
            s
        } else if let Some(idx) = lower.find("</body>") {
            let mut s = String::with_capacity(updated.len() + snippet.len());
            s.push_str(&updated[..idx]);
            s.push_str(&snippet);
            s.push_str(&updated[idx..]);
            s
        } else {
            format!("{snippet}{updated}")
        };
    }

    let bytes = updated.into_bytes();
    headers.remove(CONTENT_ENCODING);
    headers.remove(CONTENT_SECURITY_POLICY);
    headers.remove("content-security-policy-report-only");
    if let Ok(len_val) = HeaderValue::from_str(&bytes.len().to_string()) {
        headers.insert(CONTENT_LENGTH, len_val);
    }
    (bytes, true, html_removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn injects_into_plain_and_gzip_and_brotli_html() {
        let html = "<!doctype html><html><head><title>Hi</title></head><body><div class='ad-banner'>ad</div></body></html>";
        let selectors = vec![".ad-banner".to_string(), ".adsbygoogle".to_string()];
        let scripts = vec![("TestScript", "window.__rg = 1;")];

        // Plain
        let mut h_plain = HeaderMap::new();
        h_plain.insert(CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        h_plain.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'self'"));
        let (out, injected, _) = inject_into_html(&mut h_plain, html.as_bytes().to_vec(), &selectors, "", &[], &scripts, &[]);
        assert!(injected);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("id=\"adgod-cosmetic\""));
        assert!(text.contains(".ad-banner, .adsbygoogle"));
        assert!(text.contains("window.__rg = 1;"));
        assert!(h_plain.get(CONTENT_SECURITY_POLICY).is_none());

        // Gzip
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(html.as_bytes()).unwrap();
        let gz = enc.finish().unwrap();
        let mut h_gz = HeaderMap::new();
        h_gz.insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
        h_gz.insert(CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        let (out_gz, injected_gz, _) = inject_into_html(&mut h_gz, gz, &selectors, "", &[], &[], &[]);
        assert!(injected_gz);
        assert!(h_gz.get(CONTENT_ENCODING).is_none());
        assert!(String::from_utf8(out_gz).unwrap().contains("adgod-cosmetic"));

        // Brotli
        let mut br_buf = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut br_buf, 4096, 4, 22);
            writer.write_all(html.as_bytes()).unwrap();
        }
        let mut h_br = HeaderMap::new();
        h_br.insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
        h_br.insert(CONTENT_ENCODING, HeaderValue::from_static("br"));
        let (out_br, injected_br, _) = inject_into_html(&mut h_br, br_buf, &selectors, "", &[], &[], &[]);
        assert!(injected_br);
        assert!(String::from_utf8(out_br).unwrap().contains("adgod-cosmetic"));
    }

    #[test]
    fn dom_shield_script_contains_selectors_and_vignette_guards() {
        let sels = vec![
            "html > iframe".to_string(),
            "[data-cloudreve-ad-control]".to_string(),
        ];
        let js = build_dom_shield_script(&sels, &[]);
        assert!(js.contains("__adgodDomShieldActive"));
        assert!(js.contains("html > iframe"));
        assert!(js.contains("cloudreve-vignette-original"));
        assert!(js.contains("cloudreve-ad-region"));
        assert!(js.contains("body > iframe"));
        assert!(js.contains("data-cloudreve-ad-script"));
        assert!(js.contains("MutationObserver"));
    }
}
