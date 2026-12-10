//! Automated workspace hygiene, Cargo feature-graph isolation, and CI separation gates.
//!
//! Pure-Rust integration test running automatically in `cargo test --workspace` with zero
//! external tool dependencies and zero extra crates.

use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    // `CARGO_MANIFEST_DIR` is `<workspace>/crates/iss`.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root two levels above crates/iss")
        .to_path_buf()
}

fn collect_source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let file_name = entry.file_name();
        if path.is_dir() {
            if file_name == "target" || file_name == ".git" || file_name == "node_modules" {
                continue;
            }
            collect_source_files(&path, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if matches!(ext, "rs" | "toml" | "wgsl") {
                out.push(path);
            }
        }
    }
}

/// Strips TOML `#` comments outside single/double-quoted string literals.
fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else {
            match ch {
                '"' => in_double = true,
                '\'' => in_single = true,
                '#' => return &line[..idx],
                _ => {}
            }
        }
    }
    line
}

#[test]
fn workspace_path_and_source_hygiene() {
    let root = workspace_root();
    let crates_dir = root.join("crates");
    let mut files = Vec::new();
    collect_source_files(&crates_dir, &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "expected source files under {}",
        crates_dir.display()
    );

    // Construct needles via `concat!` so this file itself passes its own scan cleanly.
    let forbidden: &[(&str, &str)] = &[
        ("unix home path", concat!("/", "home/")),
        ("macos home path", concat!("/", "Users/")),
        ("windows home path", concat!("C:\\", "Users\\")),
        ("private project layout", concat!("work/", "Projects")),
        ("hardcoded temp dir literal", concat!("\"", "/", "tmp/")),
        ("debug macro call", concat!("dbg", "!(")),
        ("em-dash character", "\u{2014}"),
    ];

    let mut violations = Vec::new();
    for file in &files {
        let content = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        for (line_idx, line) in content.lines().enumerate() {
            for &(label, needle) in forbidden {
                if line.contains(needle) {
                    violations.push(format!("{}:{}: forbidden {label}", rel.display(), line_idx + 1));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "workspace hygiene violations detected:\n{}",
        violations.join("\n")
    );
}

#[test]
fn cargo_feature_web_colors_isolation() {
    let root = workspace_root();
    let crates_dir = root.join("crates");
    let mut manifests = Vec::new();
    let entries = fs::read_dir(&crates_dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", crates_dir.display()));
    for entry in entries {
        let entry = entry.expect("crates dir entry");
        let manifest = entry.path().join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest);
        }
    }
    manifests.sort();
    assert!(
        !manifests.is_empty(),
        "expected workspace crate Cargo.toml manifests under {}",
        crates_dir.display()
    );

    let iss_manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let mut saw_iss_web_colors_feature_def = false;
    let mut violations = Vec::new();

    for manifest_path in &manifests {
        let raw = fs::read_to_string(manifest_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));
        let rel = manifest_path.strip_prefix(&root).unwrap_or(manifest_path);
        let is_iss_manifest = manifest_path == &iss_manifest_path;

        let mut current_section = String::new();
        let mut active_feature_key: Option<String> = None;

        for (line_idx, raw_line) in raw.lines().enumerate() {
            let line = strip_toml_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') && !line.starts_with("[[") {
                current_section = line[1..line.len() - 1].trim().to_string();
                active_feature_key = None;
                continue;
            }

            let is_dep_section = current_section == "dependencies"
                || current_section == "dev-dependencies"
                || current_section == "build-dependencies"
                || current_section.starts_with("dependencies.")
                || current_section.starts_with("dev-dependencies.")
                || current_section.starts_with("build-dependencies.")
                || current_section.contains(".dependencies")
                || current_section.contains(".dev-dependencies")
                || current_section.contains(".build-dependencies");

            if is_dep_section && line.contains("web-colors") {
                violations.push(format!(
                    "{}:{} under [{}]: {}",
                    rel.display(),
                    line_idx + 1,
                    current_section,
                    line
                ));
            }

            if current_section == "features" {
                if let Some(key) = active_feature_key.as_deref() {
                    if line.contains("web-colors") {
                        if key == "default" {
                            violations.push(format!(
                                "{}:{} `default` feature enables `web-colors`: {line}",
                                rel.display(),
                                line_idx + 1
                            ));
                        } else if key != "web-colors" {
                            violations.push(format!(
                                "{}:{} non-opt-in feature `{key}` pulls `web-colors`: {line}",
                                rel.display(),
                                line_idx + 1
                            ));
                        }
                    }
                    if line.contains(']') {
                        active_feature_key = None;
                    }
                } else if let Some((lhs, rhs)) = line.split_once('=') {
                    let key = lhs.trim();
                    let val = rhs.trim();
                    if key == "web-colors" {
                        if is_iss_manifest {
                            saw_iss_web_colors_feature_def = true;
                            assert!(
                                val.starts_with('[') && val.contains("iced/web-colors"),
                                "expected `web-colors` feature in {} to forward to `iced/web-colors`, got: {line}",
                                rel.display()
                            );
                        }
                    } else if key == "default" && val.contains("web-colors") {
                        violations.push(format!(
                            "{}:{} `default` feature enables `web-colors`: {line}",
                            rel.display(),
                            line_idx + 1
                        ));
                    } else if val.contains("web-colors") {
                        violations.push(format!(
                            "{}:{} non-opt-in feature `{key}` pulls `web-colors`: {line}",
                            rel.display(),
                            line_idx + 1
                        ));
                    }
                    if val.contains('[') && !val.contains(']') {
                        active_feature_key = Some(key.to_string());
                    }
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "unconditional `web-colors` feature pollution detected across workspace manifests:\n{}",
        violations.join("\n")
    );
    assert!(
        saw_iss_web_colors_feature_def,
        "expected optional `web-colors = [...]` definition under [features] in crates/iss/Cargo.toml"
    );
}

#[test]
fn external_oracle_parity_tests_are_ignored_for_ci() {
    let parity_path = workspace_root().join("crates/iss-parity/src/tests/parity_pages.rs");
    if !parity_path.is_file() {
        return;
    }
    let raw = fs::read_to_string(&parity_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", parity_path.display()));

    let lines: Vec<&str> = raw.lines().collect();
    let mut total_external_oracle_tests = 0usize;
    let mut unignored_tests = Vec::new();
    let mut attr_has_test = false;
    let mut attr_has_ignore = false;

    for (line_idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with("#[") {
            if line == "#[test]" || line.contains("::test]") {
                attr_has_test = true;
            }
            if line.starts_with("#[ignore") {
                attr_has_ignore = true;
            }
            continue;
        }
        if line.starts_with("fn ") || line.starts_with("pub fn ") || line.starts_with("async fn ") {
            if attr_has_test {
                // Collect function body until balanced closing brace to detect external oracle calls.
                let mut brace_depth = 0i32;
                let mut saw_open = false;
                let mut uses_external_oracle = line.contains("fn parity_");
                for body_line in &lines[line_idx..] {
                    if body_line.contains("assert_fixture_parity")
                        || body_line.contains("run_fixture_dual")
                        || body_line.contains("run_fixture(")
                        || body_line.contains("render_html")
                        || body_line.contains("tailwind_v4")
                    {
                        uses_external_oracle = true;
                    }
                    for ch in body_line.chars() {
                        if ch == '{' {
                            brace_depth += 1;
                            saw_open = true;
                        } else if ch == '}' {
                            brace_depth -= 1;
                        }
                    }
                    if saw_open && brace_depth <= 0 {
                        break;
                    }
                }
                if uses_external_oracle {
                    total_external_oracle_tests += 1;
                    if !attr_has_ignore {
                        unignored_tests.push(format!("parity_pages.rs:{}: {line}", line_idx + 1));
                    }
                }
            }
            attr_has_test = false;
            attr_has_ignore = false;
        } else {
            attr_has_test = false;
            attr_has_ignore = false;
        }
    }

    assert!(
        total_external_oracle_tests >= 50,
        "expected >= 50 Chromium/Tailwind-v4 parity tests in parity_pages.rs, found {total_external_oracle_tests}"
    );
    assert!(
        unignored_tests.is_empty(),
        "every Chromium/Tailwind-v4 parity #[test] in parity_pages.rs must be paired with #[ignore] for pure-Rust CI:\n{}",
        unignored_tests.join("\n")
    );
}
