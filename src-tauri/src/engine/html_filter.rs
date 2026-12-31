#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrOp {
    Exists,
    Equals(String),
    Contains(String),
    StartsWith(String),
    EndsWith(String),
}

#[derive(Debug, Clone)]
pub struct AttrMatcher {
    pub name: String,
    pub op: AttrOp,
}

#[derive(Debug, Clone)]
pub struct HtmlFilterRule {
    pub domains: Vec<String>,
    pub not_domains: Vec<String>,
    pub is_exception: bool,
    pub tag: String,
    pub attrs: Vec<AttrMatcher>,
    pub tag_content: Option<String>,
    pub wildcard: Option<String>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub raw: String,
}

impl HtmlFilterRule {
    pub fn matches_host(&self, host: &str) -> bool {
        let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
        let host_hit = |d: &str| clean == d || clean.ends_with(&format!(".{d}"));
        if self.not_domains.iter().any(|d| host_hit(d)) {
            return false;
        }
        if self.domains.is_empty() {
            return true;
        }
        self.domains.iter().any(|d| host_hit(d))
    }

    fn matches_element(&self, tag_name: &str, open_tag: &str, inner_text: &str) -> bool {
        if !self.tag.is_empty() && self.tag != "*" && !self.tag.eq_ignore_ascii_case(tag_name) {
            return false;
        }
        if let Some(min_l) = self.min_length {
            if inner_text.len() < min_l {
                return false;
            }
        }
        if let Some(max_l) = self.max_length {
            if inner_text.len() > max_l {
                return false;
            }
        }
        if let Some(ref tc) = self.tag_content {
            if !inner_text.contains(tc) {
                return false;
            }
        }
        if let Some(ref wc) = self.wildcard {
            if !glob_match_ci(wc, inner_text) {
                return false;
            }
        }
        if !self.attrs.is_empty() {
            let parsed_attrs = parse_html_attrs(open_tag);
            for matcher in &self.attrs {
                let found = parsed_attrs
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&matcher.name));
                let Some((_, val)) = found else {
                    return false;
                };
                let ok = match &matcher.op {
                    AttrOp::Exists => true,
                    AttrOp::Equals(expected) => val == expected,
                    AttrOp::Contains(sub) => val.contains(sub),
                    AttrOp::StartsWith(pre) => val.starts_with(pre),
                    AttrOp::EndsWith(suf) => val.ends_with(suf),
                };
                if !ok {
                    return false;
                }
            }
        }
        true
    }
}

pub fn parse_html_filter_line(line: &str) -> Option<HtmlFilterRule> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('[') {
        return None;
    }
    let (sep_idx, is_exception) = if let Some(i) = trimmed.find("$@$") {
        (i, true)
    } else if let Some(i) = trimmed.find("$$") {
        // Ignore network filter rules containing $$ inside URL/regex (must start with domains or $$ directly)
        let before = &trimmed[..i];
        if before.contains('/') || before.contains("||") {
            return None;
        }
        (i, false)
    } else {
        return None;
    };

    let domains_part = trimmed[..sep_idx].trim();
    let selector = trimmed[sep_idx + if is_exception { 3 } else { 2 }..].trim();
    if selector.is_empty() {
        return None;
    }

    let mut domains = Vec::new();
    let mut not_domains = Vec::new();
    if !domains_part.is_empty() {
        for d in domains_part.split(',') {
            let dt = d.trim().to_ascii_lowercase();
            if dt.is_empty() {
                continue;
            }
            if let Some(neg) = dt.strip_prefix('~') {
                if !neg.is_empty() {
                    not_domains.push(neg.to_string());
                }
            } else {
                domains.push(dt);
            }
        }
    }

    // Parse tag name prefix before first '['
    let tag_end = selector.find('[').unwrap_or(selector.len());
    let tag = selector[..tag_end].trim().to_ascii_lowercase();
    if tag.is_empty() || tag.chars().any(|c| !c.is_ascii_alphanumeric() && c != '-' && c != '*') {
        return None;
    }

    let mut attrs = Vec::new();
    let mut tag_content = None;
    let mut wildcard = None;
    let mut min_length = None;
    let mut max_length = None;

    let mut rest = &selector[tag_end..];
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        let close = find_attr_close(after_open)?;
        let inside = after_open[..close].trim();
        rest = &after_open[close + 1..];
        if inside.is_empty() {
            continue;
        }

        if let Some((raw_name, raw_op, raw_val)) = split_attr_expr(inside) {
            let name = raw_name.trim().to_ascii_lowercase();
            let val = unquote_attr(raw_val.trim());
            match name.as_str() {
                "tag-content" => tag_content = Some(val),
                "wildcard" => wildcard = Some(val),
                "min-length" => min_length = val.parse::<usize>().ok(),
                "max-length" => max_length = val.parse::<usize>().ok(),
                _ => {
                    let op = match raw_op {
                        "=" => AttrOp::Equals(val),
                        "*=" => AttrOp::Contains(val),
                        "^=" => AttrOp::StartsWith(val),
                        "$=" => AttrOp::EndsWith(val),
                        _ => return None,
                    };
                    attrs.push(AttrMatcher { name, op });
                }
            }
        } else {
            attrs.push(AttrMatcher {
                name: inside.to_ascii_lowercase(),
                op: AttrOp::Exists,
            });
        }
    }

    if attrs.is_empty()
        && tag_content.is_none()
        && wildcard.is_none()
        && min_length.is_none()
        && max_length.is_none()
    {
        // Reject bare tag rules like `$$script` that would wipe entire pages safely
        return None;
    }

    Some(HtmlFilterRule {
        domains,
        not_domains,
        is_exception,
        tag,
        attrs,
        tag_content,
        wildcard,
        min_length,
        max_length,
        raw: trimmed.to_string(),
    })
}

fn find_attr_close(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn split_attr_expr(inside: &str) -> Option<(&str, &str, &str)> {
    for op in ["*=", "^=", "$=", "="] {
        if let Some(idx) = inside.find(op) {
            return Some((&inside[..idx], op, &inside[idx + op.len()..]));
        }
    }
    None
}

fn unquote_attr(s: &str) -> String {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\'", "'")
            .replace("\\\\", "\\")
    } else {
        s.to_string()
    }
}

fn parse_html_attrs(open_tag: &str) -> Vec<(String, String)> {
    // Strip leading `<tag` and trailing `>` or `/>`
    let inner = open_tag
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches('/');
    let mut attrs = Vec::new();
    let bytes = inner.as_bytes();
    let mut i = 0;
    // Skip tag name
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        if name_start == i {
            i += 1;
            continue;
        }
        let name = inner[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                value = inner[v_start..i].to_string();
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = inner[v_start..i].to_string();
            }
        }
        attrs.push((name, value));
    }
    attrs
}

fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "meta" | "link" | "img" | "br" | "hr" | "input" | "source" | "area" | "base" | "col" | "embed" | "param" | "track" | "wbr"
    )
}

fn glob_match_ci(pattern: &str, text: &str) -> bool {
    let p = pattern.to_ascii_lowercase();
    let t = text.to_ascii_lowercase();
    let p_chars: Vec<char> = p.chars().collect();
    let t_chars: Vec<char> = t.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t_chars.len() {
        if pi < p_chars.len() && (p_chars[pi] == '?' || p_chars[pi] == t_chars[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p_chars.len() && p_chars[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p_chars.len() && p_chars[pi] == '*' {
        pi += 1;
    }
    pi == p_chars.len()
}

fn find_open_tag_end(html: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < html.len() {
        let b = html[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn find_raw_end_tag(html: &[u8], from: usize, tag: &str) -> Option<(usize, usize)> {
    let needle = format!("</{tag}");
    let nb = needle.as_bytes();
    let mut i = from;
    while i + nb.len() < html.len() {
        if html[i] == b'<'
            && html[i + 1] == b'/'
            && html[i..i + nb.len()].eq_ignore_ascii_case(nb)
        {
            let after = i + nb.len();
            if after < html.len() && (html[after] == b'>' || html[after].is_ascii_whitespace()) {
                if let Some(end) = find_open_tag_end(html, after) {
                    return Some((i, end));
                }
            }
        }
        i += 1;
    }
    None
}

fn find_matching_element_end(html: &[u8], tag_name: &str, open_end: usize) -> Option<(usize, usize)> {
    if tag_name == "script" || tag_name == "style" || tag_name == "title" || tag_name == "textarea" {
        return find_raw_end_tag(html, open_end, tag_name);
    }
    let open_needle = format!("<{tag_name}");
    let close_needle = format!("</{tag_name}");
    let ob = open_needle.as_bytes();
    let cb = close_needle.as_bytes();
    let mut depth = 1usize;
    let mut i = open_end;

    while i < html.len() {
        if html[i] == b'<' {
            if i + 3 < html.len() && &html[i..i + 4] == b"<!--" {
                if let Some(rel) = html[i + 4..].windows(3).position(|w| w == b"-->") {
                    i += 4 + rel + 3;
                    continue;
                }
                return None;
            }
            if i + cb.len() < html.len() && html[i..i + cb.len()].eq_ignore_ascii_case(cb) {
                let next = html[i + cb.len()];
                if next == b'>' || next.is_ascii_whitespace() {
                    if let Some(end) = find_open_tag_end(html, i + cb.len()) {
                        depth -= 1;
                        if depth == 0 {
                            return Some((i, end));
                        }
                        i = end;
                        continue;
                    }
                }
            } else if i + ob.len() < html.len() && html[i..i + ob.len()].eq_ignore_ascii_case(ob) {
                let next = html[i + ob.len()];
                if next == b'>' || next == b'/' || next.is_ascii_whitespace() {
                    if let Some(end) = find_open_tag_end(html, i + ob.len()) {
                        let self_closing = html[end - 2] == b'/';
                        if !self_closing {
                            depth += 1;
                        }
                        i = end;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    None
}

pub fn apply_html_filters(html: &str, rules: &[&HtmlFilterRule]) -> (String, usize) {
    let active_blocks: Vec<&HtmlFilterRule> = rules.iter().copied().filter(|r| !r.is_exception).collect();
    let exceptions: Vec<&HtmlFilterRule> = rules.iter().copied().filter(|r| r.is_exception).collect();
    if active_blocks.is_empty() {
        return (html.to_string(), 0);
    }

    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut removed_count = 0usize;
    let mut i = 0usize;
    let mut last_copied = 0usize;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // Skip HTML comments
        if i + 3 < bytes.len() && &bytes[i..i + 4] == b"<!--" {
            if let Some(rel) = bytes[i + 4..].windows(3).position(|w| w == b"-->") {
                i += 4 + rel + 3;
                continue;
            }
            break;
        }
        // Skip closing tags, declarations, doctypes
        if i + 1 >= bytes.len() || matches!(bytes[i + 1], b'/' | b'!' | b'?') {
            i += 1;
            continue;
        }
        // Extract ASCII tag name
        let name_start = i + 1;
        let mut name_end = name_start;
        while name_end < bytes.len()
            && (bytes[name_end].is_ascii_alphanumeric() || bytes[name_end] == b'-')
        {
            name_end += 1;
        }
        if name_end == name_start {
            i += 1;
            continue;
        }
        let tag_name = html[name_start..name_end].to_ascii_lowercase();
        let relevant_blocks: Vec<&&HtmlFilterRule> = active_blocks
            .iter()
            .filter(|r| r.tag == "*" || r.tag == tag_name)
            .collect();
        if relevant_blocks.is_empty() {
            i = name_end;
            continue;
        }
        let Some(open_end) = find_open_tag_end(bytes, name_end) else {
            break;
        };
        let open_tag = &html[i..open_end];
        let self_closing = open_end >= 2 && bytes[open_end - 2] == b'/';
        let (inner_text, elem_end) = if is_void_tag(&tag_name) || self_closing {
            ("", open_end)
        } else if let Some((close_start, close_end)) = find_matching_element_end(bytes, &tag_name, open_end) {
            (&html[open_end..close_start], close_end)
        } else {
            i = open_end;
            continue;
        };

        let matched = relevant_blocks
            .iter()
            .any(|r| r.matches_element(&tag_name, open_tag, inner_text));
        if matched {
            let exempted = exceptions
                .iter()
                .any(|ex| ex.matches_element(&tag_name, open_tag, inner_text));
            if !exempted {
                out.push_str(&html[last_copied..i]);
                last_copied = elem_end;
                i = elem_end;
                removed_count += 1;
                continue;
            }
        }
        i = open_end;
    }

    if removed_count == 0 {
        return (html.to_string(), 0);
    }
    out.push_str(&html[last_copied..]);
    (out, removed_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_applies_html_filters_with_utf8_and_exceptions() {
        let r1 = parse_html_filter_line(r#"pan.huang1111.cn$$script[data-cloudreve-ad-script]"#).unwrap();
        let r2 = parse_html_filter_line(r#"pan.huang1111.cn$$script[data-zone]"#).unwrap();
        let r3 = parse_html_filter_line(r#"pan.huang1111.cn$$meta[id="cloudreve-vignette-original"]"#).unwrap();
        let r4 = parse_html_filter_line(r#"example.com$$script[tag-content="adBlockProbe"]"#).unwrap();
        let ex = parse_html_filter_line(r#"pan.huang1111.cn$@$script[data-zone="keep"]"#).unwrap();
        let nested = parse_html_filter_line(r#"example.com$$div[class*="ad-wrap"]"#).unwrap();

        assert!(r1.matches_host("pan.huang1111.cn"));
        assert!(!r1.matches_host("example.com"));
        // Network rule with $$ must NOT be misparsed as HTML filter
        assert!(parse_html_filter_line("||ads.example.com/path?a=$$b").is_none());
        // Bare tag without predicate is rejected for safety
        assert!(parse_html_filter_line("example.com$$script").is_none());

        let html = r#"<!doctype html><html><head><title>中文网盘</title><meta id="cloudreve-vignette-original" content="x"><script data-zone="10209829" src="https://nap5k.com/tag.min.js" data-cloudreve-ad-script="true"></script><script data-zone="keep">window.ok=1;</script></head><body><p>正常内容你好世界</p></body></html>"#;
        let rules = vec![&r1, &r2, &r3, &ex];
        let (out, count) = apply_html_filters(html, &rules);
        assert_eq!(count, 2);
        assert!(!out.contains("cloudreve-vignette-original"));
        assert!(!out.contains("nap5k.com/tag.min.js"));
        assert!(out.contains("window.ok=1;"));
        assert!(out.contains("正常内容你好世界"));

        let html2 = r#"<html><body><div class="ad-wrap"><div><span>广告</span></div></div><script>if(x){adBlockProbe()}</script><p>保留</p></body></html>"#;
        let (out2, count2) = apply_html_filters(html2, &[&r4, &nested]);
        assert_eq!(count2, 2);
        assert!(!out2.contains("广告"));
        assert!(!out2.contains("adBlockProbe"));
        assert!(out2.contains("保留"));
    }
}
