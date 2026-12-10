//! Real Tailwind CSS v4 compiler bridge (`tailwindcss@4.x` via Node ESM `compile()`).
//!
//! Compiles actual official Tailwind CSS v4 stylesheets (real `theme.css` OKLCH colors,
//! `preflight.css`, `utilities.css`, `@property`, `@container`, variants, `divide-*`, `space-*`)
//! for `iss-parity` HTML documents rendered in headless Chromium.
//! Zero self-referential `iss_core::to_inline_css()` output is ever used.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

static TW_DIR_CACHE: OnceLock<PathBuf> = OnceLock::new();
static CSS_CACHE: OnceLock<Mutex<HashMap<u64, String>>> = OnceLock::new();

/// Locates the local official `tailwindcss@4.x` installation directory containing `dist/lib.mjs`
/// and `index.css`.
pub fn tailwind_v4_dir() -> &'static Path {
    TW_DIR_CACHE.get_or_init(|| {
        if let Ok(env_dir) = std::env::var("ISS_TAILWIND_V4_DIR") {
            let p = PathBuf::from(env_dir);
            if is_valid_tw4_dir(&p) {
                return p;
            }
            panic!(
                "ISS_TAILWIND_V4_DIR='{}' does not contain dist/lib.mjs + index.css",
                p.display()
            );
        }

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for rel in [
            "../../node_modules/tailwindcss",
            "../../website/node_modules/tailwindcss",
        ] {
            let p = manifest_dir.join(rel);
            if is_valid_tw4_dir(&p) {
                return p;
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            let p = cwd.join("node_modules/tailwindcss");
            if is_valid_tw4_dir(&p) {
                return p;
            }
        }

        let home_dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);

        if let Some(home_path) = home_dir {
            // Prefer exact 4.3.5 in bun cache, then scan bun cache for any tailwindcss@4.*.
            let preferred = home_path.join(".bun/install/cache/tailwindcss@4.3.5@@@1");
            if is_valid_tw4_dir(&preferred) {
                return preferred;
            }

            let bun_cache = home_path.join(".bun/install/cache");
            if let Ok(entries) = std::fs::read_dir(&bun_cache) {
                let mut candidates: Vec<PathBuf> = entries
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with("tailwindcss@4."))
                            && is_valid_tw4_dir(p)
                    })
                    .collect();
                candidates.sort();
                if let Some(best) = candidates.pop() {
                    return best;
                }
            }
        }

        if let Some(node_path) = std::env::var_os("NODE_PATH") {
            for dir in std::env::split_paths(&node_path) {
                let p = dir.join("tailwindcss");
                if is_valid_tw4_dir(&p) {
                    return p;
                }
            }
        }

        if let Some(path_env) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_env) {
                for candidate in [
                    dir.join("node_modules/tailwindcss"),
                    dir.join("../lib/node_modules/tailwindcss"),
                    dir.join("../node_modules/tailwindcss"),
                ] {
                    if is_valid_tw4_dir(&candidate) {
                        return candidate;
                    }
                }
            }
        }

        panic!(
            "Could not locate local tailwindcss@4.x installation (checked ISS_TAILWIND_V4_DIR, \
             workspace node_modules/tailwindcss, website/node_modules/tailwindcss, \
             ~/.bun/install/cache, NODE_PATH, and PATH). \
             Install tailwindcss@4 or set ISS_TAILWIND_V4_DIR to a tailwindcss@4.x package directory."
        );
    })
}

fn is_valid_tw4_dir(dir: &Path) -> bool {
    dir.join("dist/lib.mjs").is_file() && dir.join("index.css").is_file()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn hash_compile_key(extra_css: &str, candidates: &[String]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    extra_css.hash(&mut h);
    candidates.hash(&mut h);
    h.finish()
}

const NODE_COMPILE_SCRIPT: &str = r#"
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

let raw = "";
process.stdin.setEncoding("utf8");
for await (const chunk of process.stdin) {
  raw += chunk;
}
const { twDir, cssInput, candidates } = JSON.parse(raw);
const { compile } = await import(pathToFileURL(path.join(twDir, "dist/lib.mjs")).href);

const compiled = await compile(cssInput, {
  loadStylesheet: async (id, base) => {
    if (id === "tailwindcss") {
      const p = path.join(twDir, "index.css");
      return { path: p, base: twDir, content: fs.readFileSync(p, "utf8") };
    }
    const resolved = path.resolve(base, id);
    return {
      path: resolved,
      base: path.dirname(resolved),
      content: fs.readFileSync(resolved, "utf8"),
    };
  },
});

const css = compiled.build(candidates);
process.stdout.write(css);
"#;

/// Compiles a real Tailwind CSS v4 stylesheet for the given utility `candidates` and optional
/// `@custom-variant` / `@theme` CSS directives.
///
/// Always pins `--font-sans`, `--font-serif`, and `--font-mono` to the exact embedded SIL OFL
/// fonts (`Inter`, `Liberation Serif`, `Liberation Mono`) so Chromium and Iced share 1:1 font
/// metrics while every color, spacing, layout, border, shadow, filter, mask, transform, and
/// variant comes directly from official `tailwindcss@4.x`.
pub fn compile_tailwind_v4(extra_directives: &str, raw_candidates: &[String]) -> String {
    let mut candidates: Vec<String> = raw_candidates
        .iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    candidates.sort();
    candidates.dedup();

    let key = hash_compile_key(extra_directives, &candidates);
    let cache = CSS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().expect("lock tw4 css cache").get(&key).cloned() {
        return hit;
    }

    let tw_dir = tailwind_v4_dir();
    let css_input = format!(
        "@import \"tailwindcss\";\n\
         @theme {{\n\
           --font-sans: 'Inter', sans-serif;\n\
           --font-serif: 'Liberation Serif', serif;\n\
           --font-mono: 'Liberation Mono', monospace;\n\
         }}\n\
         {extra_directives}\n"
    );

    let mut payload = String::with_capacity(css_input.len() + candidates.len() * 16 + 128);
    payload.push_str("{\"twDir\":");
    payload.push_str(&json_escape(&tw_dir.to_string_lossy()));
    payload.push_str(",\"cssInput\":");
    payload.push_str(&json_escape(&css_input));
    payload.push_str(",\"candidates\":[");
    for (i, c) in candidates.iter().enumerate() {
        if i > 0 {
            payload.push(',');
        }
        payload.push_str(&json_escape(c));
    }
    payload.push_str("]}");

    let node_bin = std::env::var("ISS_NODE_BIN").unwrap_or_else(|_| String::from("node"));
    let mut child = Command::new(&node_bin)
        .arg("--input-type=module")
        .arg("-e")
        .arg(NODE_COMPILE_SCRIPT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn '{node_bin}' for Tailwind v4 compilation: {e}"));

    child
        .stdin
        .take()
        .expect("stdin pipe")
        .write_all(payload.as_bytes())
        .expect("write payload to tailwind v4 compiler");

    let output = child
        .wait_with_output()
        .expect("wait for tailwind v4 compiler");
    assert!(
        output.status.success(),
        "Tailwind CSS v4 compilation failed: status={:?}, stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let css = String::from_utf8(output.stdout).expect("tailwind v4 output is valid UTF-8");
    cache
        .lock()
        .expect("lock tw4 css cache")
        .insert(key, css.clone());
    css
}
