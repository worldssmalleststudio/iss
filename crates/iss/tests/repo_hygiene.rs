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

/// Strips `//` line comments outside double-quoted string literals.
fn strip_rust_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn zero_unsafe_code_across_core_crates() {
    let root = workspace_root();
    let crate_libs = [
        "crates/iss-core/src/lib.rs",
        "crates/iss-macros/src/lib.rs",
        "crates/iss/src/lib.rs",
    ];
    for rel in crate_libs {
        let path = root.join(rel);
        let raw = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        assert!(
            raw.contains("#![forbid(unsafe_code)]"),
            "{rel} must declare #![forbid(unsafe_code)]"
        );
    }

    let mut files = Vec::new();
    for dir in ["crates/iss-core/src", "crates/iss-macros/src", "crates/iss/src"] {
        collect_rs_files(&root.join(dir), &mut files);
    }
    files.sort();

    let unsafe_patterns = [
        "unsafe {",
        "unsafe fn ",
        "unsafe trait ",
        "unsafe impl ",
        "unsafe extern ",
    ];
    let mut violations = Vec::new();
    for file in &files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        for (idx, line) in raw.lines().enumerate() {
            let code = strip_rust_line_comment(line);
            for pat in unsafe_patterns {
                if code.contains(pat) {
                    violations.push(format!("{}:{}: forbidden `{pat}`", rel.display(), idx + 1));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "unsafe code detected in core ISS crates:\n{}",
        violations.join("\n")
    );
}

#[test]
fn iss_core_zero_external_dependencies() {
    let manifest_path = workspace_root().join("crates/iss-core/Cargo.toml");
    let raw = fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));

    let mut current_section = String::new();
    let mut deps = Vec::new();
    for (idx, raw_line) in raw.lines().enumerate() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && !line.starts_with("[[") {
            current_section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        let is_runtime_dep_section = current_section == "dependencies"
            || current_section.starts_with("dependencies.")
            || (current_section.ends_with(".dependencies")
                && !current_section.contains("dev-dependencies")
                && !current_section.contains("build-dependencies"));
        if is_runtime_dep_section {
            deps.push(format!("crates/iss-core/Cargo.toml:{}: {line}", idx + 1));
        }
    }
    assert!(
        deps.is_empty(),
        "iss-core must maintain 0 external runtime dependencies, found:\n{}",
        deps.join("\n")
    );
}

#[test]
fn single_any_downcast_adapter_module() {
    let root = workspace_root();
    let iss_src = root.join("crates/iss/src");
    let mut files = Vec::new();
    collect_rs_files(&iss_src, &mut files);
    files.sort();

    let mut modules_with_any = Vec::new();
    for file in &files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let mut hits = Vec::new();
        for (idx, line) in raw.lines().enumerate() {
            let code = strip_rust_line_comment(line);
            // Allow Iced's required `Operation::custom(..., state: &mut dyn std::any::Any)` trait
            // method signature when forwarding without downcasting.
            if code.trim_start().starts_with("fn custom(") && code.contains("dyn std::any::Any") {
                continue;
            }
            if code.contains("dyn Any")
                || code.contains("dyn std::any::Any")
                || code.contains("dyn core::any::Any")
                || code.contains("TypeId::of")
            {
                hits.push(format!("{rel_str}:{}: {}", idx + 1, code.trim()));
            }
        }
        if !hits.is_empty() {
            modules_with_any.push((rel_str, hits));
        }
    }

    assert!(
        modules_with_any.len() <= 1,
        "at most 1 Any/TypeId adapter module is allowed in crates/iss/src (crates/iss/src/backend/mod.rs), found {}:\n{}",
        modules_with_any.len(),
        modules_with_any
            .iter()
            .map(|(m, h)| format!("  {m} ({} hits):\n    {}", h.len(), h.join("\n    ")))
            .collect::<Vec<_>>()
            .join("\n")
    );
    if let Some((sole_module, _)) = modules_with_any.first() {
        assert_eq!(
            sole_module, "crates/iss/src/backend/mod.rs",
            "the sole Any/TypeId adapter module must be crates/iss/src/backend/mod.rs, got {sole_module}"
        );
    }
}

#[test]
fn single_frame_context_thread_local() {
    let root = workspace_root();
    let iss_src = root.join("crates/iss/src");
    let mut files = Vec::new();
    collect_rs_files(&iss_src, &mut files);
    files.sort();

    let mut hits = Vec::new();
    for file in &files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        for (idx, line) in raw.lines().enumerate() {
            let code = strip_rust_line_comment(line);
            if code.contains("thread_local!") {
                hits.push((rel_str.clone(), idx + 1, code.trim().to_string()));
            }
        }
    }

    assert!(
        hits.len() <= 1,
        "at most 1 thread_local! root (FrameContext) is allowed in crates/iss/src, found {}:\n{}",
        hits.len(),
        hits.iter()
            .map(|(f, l, c)| format!("  {f}:{l}: {c}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    if let Some((sole_file, _, _)) = hits.first() {
        assert_eq!(
            sole_file, "crates/iss/src/frame_context.rs",
            "the sole thread_local! root must live in crates/iss/src/frame_context.rs, got {sole_file}"
        );
    }
}

#[test]
fn paint_plan_backend_and_typography_strict_lint_hygiene() {
    let root = workspace_root();

    // 1. `paint_plan.rs` must remain 100% backend-agnostic (zero backend feature #[cfg]s).
    let paint_plan_path = root.join("crates/iss/src/paint_plan.rs");
    let paint_plan_raw = fs::read_to_string(&paint_plan_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", paint_plan_path.display()));
    for (idx, line) in paint_plan_raw.lines().enumerate() {
        let code = strip_rust_line_comment(line);
        assert!(
            !code.contains("feature = \"wgpu\"") && !code.contains("feature = \"tiny-skia\""),
            "crates/iss/src/paint_plan.rs:{} must not contain backend feature cfg guards: {}",
            idx + 1,
            code.trim()
        );
    }

    // 2. DisplayList and backend modules must enforce strict #![deny(...)] headers.
    let required_deny_files = [
        "crates/iss/src/paint_plan.rs",
        "crates/iss/src/backend/mod.rs",
        "crates/iss/src/backend/wgpu.rs",
        "crates/iss/src/backend/skia.rs",
    ];
    for rel in required_deny_files {
        let raw = fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"));
        for lint in [
            "clippy::wildcard_enum_match_arm",
            "unreachable_patterns",
            "unused_variables",
            "dead_code",
        ] {
            assert!(
                raw.contains(lint),
                "{rel} must deny `{lint}` at crate/module top"
            );
        }
    }

    // 3. Zero forbidden dead-code / unused-variable / wildcard-match allow attributes
    //    across paint_plan, backend/, and typography/.
    let mut strict_files = vec![paint_plan_path];
    collect_rs_files(&root.join("crates/iss/src/backend"), &mut strict_files);
    collect_rs_files(&root.join("crates/iss/src/typography"), &mut strict_files);
    strict_files.sort();

    let forbidden_allows = [
        "dead_code",
        "unused_variables",
        "wildcard_enum_match_arm",
    ];
    let mut violations = Vec::new();
    for file in &strict_files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        for (idx, line) in raw.lines().enumerate() {
            let code = strip_rust_line_comment(line);
            if code.contains("#[allow(") || code.contains("#![allow(") {
                for lint in forbidden_allows {
                    if code.contains(lint) {
                        violations.push(format!(
                            "{}:{}: forbidden allow({lint}): {}",
                            rel.display(),
                            idx + 1,
                            code.trim()
                        ));
                    }
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "forbidden allow attributes in paint_plan/backend/typography:\n{}",
        violations.join("\n")
    );
}

#[test]
fn phase3b_unified_ir_and_jagrits_law_hygiene_gates() {
    let root = workspace_root();

    // (a) Zero occurrences of deleted string-escape-hatch types and dead_code allows
    //     across `crates/iss-core` and `crates/iss`.
    let forbidden_types = [
        concat!("TextStr", "Slot"),
        concat!("TextStr", "Chunk"),
        concat!("BgImage", "StrChunk"),
        concat!("Inline", "Str"),
    ];
    let allow_attr_a = concat!("#[", "allow(");
    let allow_attr_b = concat!("#![", "allow(");
    let dead_code_tok = concat!("dead", "_code");

    let mut scan_files = Vec::new();
    collect_rs_files(&root.join("crates/iss-core"), &mut scan_files);
    collect_rs_files(&root.join("crates/iss"), &mut scan_files);
    scan_files.sort();

    let mut violations = Vec::new();
    for file in &scan_files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let rel = file.strip_prefix(&root).unwrap_or(file);
        for (idx, line) in raw.lines().enumerate() {
            let code = strip_rust_line_comment(line);
            for tok in forbidden_types {
                if code.contains(tok) {
                    violations.push(format!(
                        "{}:{}: forbidden legacy IR token `{tok}`: {}",
                        rel.display(),
                        idx + 1,
                        code.trim()
                    ));
                }
            }
            if (code.contains(allow_attr_a) || code.contains(allow_attr_b))
                && code.contains(dead_code_tok)
            {
                violations.push(format!(
                    "{}:{}: forbidden allow(dead_code) attribute: {}",
                    rel.display(),
                    idx + 1,
                    code.trim()
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "Phase 3B forbidden legacy IR tokens or dead_code allows found:\n{}",
        violations.join("\n")
    );

    // (b) `crates/iss-macros/src/emit*.rs` combined LOC <= 120 LOC (EmitConst cutover).
    let macros_src = root.join("crates/iss-macros/src");
    let mut emit_loc = 0usize;
    let mut emit_files = Vec::new();
    for entry in fs::read_dir(&macros_src).expect("read crates/iss-macros/src") {
        let entry = entry.expect("dir entry");
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with("emit") && name_s.ends_with(".rs") {
            let raw = fs::read_to_string(entry.path()).expect("read emit file");
            let lines = raw.lines().count();
            emit_loc += lines;
            emit_files.push(format!("{name_s} ({lines} LOC)"));
        }
    }
    assert!(
        !emit_files.is_empty(),
        "expected at least one emit*.rs file in crates/iss-macros/src"
    );
    assert!(
        emit_loc <= 120,
        "crates/iss-macros/src/emit*.rs combined LOC must be <= 120, got {emit_loc} across {:?}",
        emit_files
    );

    // (c) Sealed `ConsumerWitness` internal builder seal token may appear ONLY in
    //     `crates/iss-core/src/schema.rs` and `crates/iss/src/runtime.rs`, and `runtime.rs`
    //     must enforce strict `#![deny(...)]` lints.
    let seal_token = concat!("__iss_internal_", "builder_seal");
    let mut seal_files = Vec::new();
    for file in &scan_files {
        let raw = fs::read_to_string(file).expect("read file");
        let rel = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        if raw.contains(seal_token) {
            seal_files.push(rel);
        }
    }
    seal_files.sort();
    assert_eq!(
        seal_files,
        vec![
            "crates/iss-core/src/schema.rs",
            "crates/iss/src/runtime.rs",
        ],
        "ConsumerWitness seal token must appear ONLY in schema.rs and runtime.rs"
    );

    let runtime_raw = fs::read_to_string(root.join("crates/iss/src/runtime.rs"))
        .expect("read crates/iss/src/runtime.rs");
    for lint in [
        "clippy::wildcard_enum_match_arm",
        "unreachable_patterns",
        "unused_variables",
        "dead_code",
    ] {
        assert!(
            runtime_raw.contains(lint),
            "crates/iss/src/runtime.rs must deny `{lint}`"
        );
    }
    // (d) Verify `IssRuntime` is actually consumed on the live widget path (not dead phantom code).
    let container_raw = fs::read_to_string(root.join("crates/iss/src/widgets/container.rs"))
        .expect("read crates/iss/src/widgets/container.rs");
    assert!(
        container_raw.contains("IssRuntime::consume_computed"),
        "IssRuntime must be invoked live by widgets/container.rs (not dead phantom code)"
    );
    assert!(
        runtime_raw.contains("self.overflow_clip_margin(&l.overflow_clip_margin)"),
        "IssRuntime::apply_computed must dispatch overflow_clip_margin"
    );
}
