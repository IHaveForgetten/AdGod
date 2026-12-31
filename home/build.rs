use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn mime_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") || path.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".ico") {
        "image/x-icon"
    } else if path.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if path.ends_with(".woff2") {
        "font/woff2"
    } else {
        "application/octet-stream"
    }
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    items.sort_by_key(|e| e.path());
    for entry in items {
        let p = entry.path();
        if p.is_dir() {
            collect_files(base, &p, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                let web_path = format!("/{}", rel.to_string_lossy().replace('\\', "/"));
                out.push((web_path, p));
            }
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=web/dist");
    println!("cargo:rerun-if-changed=assets");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dist_dir = manifest_dir.join("web").join("dist");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let out_file = out_dir.join("embedded_web.rs");

    let mut files = Vec::new();
    if dist_dir.is_dir() {
        collect_files(&dist_dir, &dist_dir, &mut files);
    }

    let mut code = String::new();
    code.push_str("pub fn get_embedded_asset(path: &str) -> Option<(&'static [u8], &'static str)> {\n");
    if files.is_empty() {
        code.push_str("    match path {\n");
        code.push_str("        \"/\" | \"/index.html\" => Some((b\"<!doctype html><html><head><meta charset='utf-8'><title>AdGod Home</title></head><body><h1>AdGod Home</h1><p>Web UI bundle not found. Run python home/web/build.py.</p></body></html>\", \"text/html; charset=utf-8\")),\n");
        code.push_str("        _ => None,\n");
        code.push_str("    }\n");
    } else {
        code.push_str("    match path {\n");
        for (web_path, full_path) in &files {
            let escaped_path = full_path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
            let mime = mime_for(web_path);
            if web_path == "/index.html" {
                code.push_str(&format!(
                    "        \"/\" | \"/index.html\" => Some((include_bytes!(\"{escaped_path}\"), \"{mime}\")),\n"
                ));
            } else {
                code.push_str(&format!(
                    "        \"{web_path}\" => Some((include_bytes!(\"{escaped_path}\"), \"{mime}\")),\n"
                ));
            }
        }
        code.push_str("        _ => None,\n");
        code.push_str("    }\n");
    }
    code.push_str("}\n");

    fs::write(&out_file, code).expect("failed to write embedded_web.rs");
}
