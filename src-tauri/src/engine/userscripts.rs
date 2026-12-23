use crate::config::models::UserScriptItem;
use regex::Regex;
use std::collections::HashMap;

pub fn parse_userscript(
    id: String,
    code: &str,
    source_url: Option<String>,
    enabled: bool,
) -> UserScriptItem {
    let mut name = "Unnamed Script".to_string();
    let mut namespace = "https://adgod.local".to_string();
    let mut version = "1.0.0".to_string();
    let mut description = String::new();
    let mut matches = Vec::new();
    let mut excludes = Vec::new();
    let mut run_at = "document-end".to_string();

    let mut in_meta = false;
    for line in code.lines() {
        let trimmed = line.trim();
        if trimmed.contains("==UserScript==") {
            in_meta = true;
            continue;
        }
        if trimmed.contains("==/UserScript==") {
            break;
        }
        if !in_meta {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("//") else {
            continue;
        };
        let rest = rest.trim();
        let Some(at_rest) = rest.strip_prefix('@') else {
            continue;
        };
        let mut parts = at_rest.splitn(2, char::is_whitespace);
        let key = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let value = parts.next().unwrap_or("").trim();
        if value.is_empty() {
            continue;
        }
        match key.as_str() {
            "name" => name = value.to_string(),
            "namespace" => namespace = value.to_string(),
            "version" => version = value.to_string(),
            "description" => description = value.to_string(),
            "match" | "include" => matches.push(value.to_string()),
            "exclude" => excludes.push(value.to_string()),
            "run-at" => run_at = value.to_string(),
            _ => {}
        }
    }

    if matches.is_empty() {
        matches.push("*://*/*".to_string());
    }

    UserScriptItem {
        id,
        name,
        namespace,
        version,
        description,
        enabled,
        matches,
        excludes,
        run_at,
        source_url,
        code: code.to_string(),
    }
}

fn pattern_to_regex(pattern: &str) -> Option<Regex> {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') && trimmed.ends_with('/') && trimmed.len() > 2 {
        return Regex::new(&trimmed[1..trimmed.len() - 1]).ok();
    }
    // Convert standard Userscript @match / @include glob into regex
    let mut out = String::from("^");
    if let Some(rest) = trimmed.strip_prefix("*://") {
        out.push_str("https?://");
        push_glob_segment(&mut out, rest);
    } else {
        push_glob_segment(&mut out, trimmed);
    }
    out.push('$');
    Regex::new(&out).ok()
}

fn push_glob_segment(out: &mut String, seg: &str) {
    for ch in seg.chars() {
        match ch {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '.' | '+' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
}

pub fn matching_scripts<'a>(
    scripts: &'a [UserScriptItem],
    url: &str,
) -> Vec<&'a UserScriptItem> {
    let mut cache: HashMap<String, Option<Regex>> = HashMap::new();
    let mut matched = Vec::new();
    for script in scripts {
        if !script.enabled {
            continue;
        }
        let is_match = script.matches.iter().any(|p| {
            let re = cache
                .entry(p.clone())
                .or_insert_with(|| pattern_to_regex(p));
            re.as_ref().map(|r| r.is_match(url)).unwrap_or(false)
        });
        if !is_match {
            continue;
        }
        let is_excluded = script.excludes.iter().any(|p| {
            let re = cache
                .entry(p.clone())
                .or_insert_with(|| pattern_to_regex(p));
            re.as_ref().map(|r| r.is_match(url)).unwrap_or(false)
        });
        if !is_excluded {
            matched.push(script);
        }
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_matches_userscript() {
        let raw = r#"
// ==UserScript==
// @name         Demo Cleaner
// @namespace    https://adgod.local
// @version      2.1.0
// @description  Removes banners
// @match        *://*.example.com/*
// @exclude      *://admin.example.com/*
// @run-at       document-start
// ==/UserScript==
console.log("hi");
"#;
        let item = parse_userscript("s1".into(), raw, None, true);
        assert_eq!(item.name, "Demo Cleaner");
        assert_eq!(item.version, "2.1.0");
        assert_eq!(item.run_at, "document-start");
        let list = vec![item];
        assert_eq!(
            matching_scripts(&list, "https://news.example.com/article").len(),
            1
        );
        assert_eq!(
            matching_scripts(&list, "https://admin.example.com/dashboard").len(),
            0
        );
        assert_eq!(matching_scripts(&list, "https://other.org/").len(), 0);
    }
}
