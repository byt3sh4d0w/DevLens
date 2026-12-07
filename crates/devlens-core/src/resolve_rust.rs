//! AST-informed Rust import and module resolution.
use crate::{
    metadata::{clean_rel, normalize_rust_ident, CargoMetadata, RustCrateInfo},
    model::{FileReport, ImportClassification},
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub(crate) struct ResolvedTarget {
    pub classification: ImportClassification,
    pub target: Option<String>,
    pub candidates: Vec<String>,
    pub reason: String,
    pub confidence: &'static str,
}

/// Split top-level comma-separated items respecting nested `{...}` braces.
fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in input.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let slice = input[start..i].trim();
                if !slice.is_empty() {
                    parts.push(slice);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn strip_alias(segment: &str) -> &str {
    // Strip ` as <alias>` only when not inside braces.
    if let Some(idx) = segment.find(" as ") {
        if !segment[..idx].contains('{') {
            return segment[..idx].trim();
        }
    }
    segment.trim()
}

/// Expand nested/grouped Rust `use` paths into flat `::`-separated paths.
pub(crate) fn expand_use_tree(raw: &str) -> Vec<Vec<String>> {
    let mut text = raw.trim();
    if let Some(rest) = text.strip_prefix("pub ") {
        text = rest.trim();
    } else if text.starts_with("pub(") {
        if let Some(end) = text.find(')') {
            text = text[end + 1..].trim();
        }
    }
    if let Some(rest) = text.strip_prefix("use ") {
        text = rest.trim();
    }
    text = text.trim_end_matches(';').trim();

    fn expand_inner(expr: &str, prefix: Vec<String>, out: &mut Vec<Vec<String>>) {
        let expr = strip_alias(expr);
        if expr.is_empty() {
            return;
        }
        if let Some(brace_open) = expr.find('{') {
            if let Some(brace_close) = expr.rfind('}') {
                let head = expr[..brace_open].trim().trim_end_matches("::");
                let mut next_prefix = prefix;
                for seg in head.split("::") {
                    let s = seg.trim();
                    if !s.is_empty() {
                        next_prefix.push(s.to_owned());
                    }
                }
                let inner = &expr[brace_open + 1..brace_close];
                for item in split_top_level_commas(inner) {
                    expand_inner(item, next_prefix.clone(), out);
                }
                return;
            }
        }
        let mut path = prefix;
        for seg in expr.split("::") {
            let s = strip_alias(seg);
            if s.is_empty() || s == "self" && !path.is_empty() {
                continue;
            }
            if s == "*" {
                break;
            }
            path.push(s.to_owned());
        }
        if !path.is_empty() {
            out.push(path);
        }
    }

    let mut results = Vec::new();
    expand_inner(text, Vec::new(), &mut results);
    results
}

fn find_owning_crate<'a>(
    parent: &Path,
    cargo: &'a CargoMetadata,
) -> (PathBuf, Option<&'a RustCrateInfo>) {
    if let Some(src_dir) = parent
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "src"))
    {
        let info = cargo.crates_by_src.get(src_dir);
        return (src_dir.to_path_buf(), info);
    }
    (parent.to_path_buf(), None)
}

fn resolve_segments_in_dir(
    start_dir: &Path,
    segments: &[String],
    paths: &BTreeSet<String>,
    self_path: &str,
) -> Option<String> {
    let mut base = start_dir.to_path_buf();
    let mut candidates = Vec::new();
    for part in segments {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            break;
        }
        candidates.push(base.join(format!("{part}.rs")));
        candidates.push(base.join(part).join("mod.rs"));
        base.push(part);
    }
    candidates.reverse();
    candidates
        .into_iter()
        .filter_map(|p| clean_rel(&p))
        .find(|p| paths.contains(p) && p != self_path)
}

pub(crate) fn resolve_rust_mod(
    file: &FileReport,
    name: &str,
    path_attr: Option<&str>,
    is_inline: bool,
    cfg_gated: bool,
    paths: &BTreeSet<String>,
) -> ResolvedTarget {
    if is_inline {
        return ResolvedTarget {
            classification: ImportClassification::NonCodeAsset,
            target: None,
            candidates: Vec::new(),
            reason: format!("Inline module `mod {name} {{ ... }}`"),
            confidence: "high",
        };
    }
    let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
    if let Some(attr) = path_attr {
        if let Some(rel) = clean_rel(&parent.join(attr)) {
            if paths.contains(&rel) && rel != file.path {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(rel),
                    candidates: Vec::new(),
                    reason: "Resolved via #[path] attribute".into(),
                    confidence: "high",
                };
            }
        }
        return ResolvedTarget {
            classification: ImportClassification::Unresolved,
            target: None,
            candidates: Vec::new(),
            reason: if cfg_gated {
                "Target in #[path] attribute not found (cfg-gated)".into()
            } else {
                "Target in #[path] attribute not found".into()
            },
            confidence: if cfg_gated { "low" } else { "medium" },
        };
    }

    let stem = Path::new(&file.path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let module_dir = if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };
    let candidates = [
        module_dir.join(format!("{name}.rs")),
        module_dir.join(name).join("mod.rs"),
    ];
    for c in candidates {
        if let Some(rel) = clean_rel(&c) {
            if paths.contains(&rel) && rel != file.path {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(rel),
                    candidates: Vec::new(),
                    reason: "Resolved Rust child module".into(),
                    confidence: "high",
                };
            }
        }
    }
    ResolvedTarget {
        classification: ImportClassification::Unresolved,
        target: None,
        candidates: Vec::new(),
        reason: if cfg_gated {
            format!("Module `{name}` not found (cfg-gated)")
        } else {
            format!("Module `{name}` not found")
        },
        confidence: if cfg_gated { "low" } else { "medium" },
    }
}

pub(crate) fn resolve_rust_use_segments(
    file: &FileReport,
    segments: &[String],
    cfg_gated: bool,
    in_inline_mod: bool,
    paths: &BTreeSet<String>,
    cargo: &CargoMetadata,
) -> ResolvedTarget {
    if segments.is_empty() {
        return ResolvedTarget {
            classification: ImportClassification::Unresolved,
            target: None,
            candidates: Vec::new(),
            reason: "Empty Rust use path".into(),
            confidence: "low",
        };
    }

    let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
    let stem = Path::new(&file.path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let module_dir = if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };
    let (crate_src, crate_info) = find_owning_crate(parent, cargo);

    let first = segments[0].as_str();
    match first {
        "crate" => {
            if let Some(hit) =
                resolve_segments_in_dir(&crate_src, &segments[1..], paths, &file.path)
            {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(hit),
                    candidates: Vec::new(),
                    reason: "Resolved via crate:: path".into(),
                    confidence: "high",
                };
            }
            for entry in ["lib.rs", "main.rs"] {
                if let Some(root_file) = clean_rel(&crate_src.join(entry)) {
                    if paths.contains(&root_file) && root_file != file.path {
                        return ResolvedTarget {
                            classification: ImportClassification::ResolvedInternal,
                            target: Some(root_file),
                            candidates: Vec::new(),
                            reason: "Resolved to crate root symbol".into(),
                            confidence: "medium",
                        };
                    }
                }
            }
            ResolvedTarget {
                classification: ImportClassification::Unresolved,
                target: None,
                candidates: Vec::new(),
                reason: "Unresolved crate:: path".into(),
                confidence: if cfg_gated { "low" } else { "medium" },
            }
        }
        "self" => {
            if let Some(hit) =
                resolve_segments_in_dir(&module_dir, &segments[1..], paths, &file.path)
            {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(hit),
                    candidates: Vec::new(),
                    reason: "Resolved via self:: path".into(),
                    confidence: "high",
                };
            }
            ResolvedTarget {
                classification: ImportClassification::Unresolved,
                target: None,
                candidates: Vec::new(),
                reason: "Unresolved self:: path".into(),
                confidence: if cfg_gated { "low" } else { "medium" },
            }
        }
        "super" => {
            if in_inline_mod && segments.len() == 1 {
                return ResolvedTarget {
                    classification: ImportClassification::NonCodeAsset,
                    target: Some(file.path.clone()),
                    candidates: Vec::new(),
                    reason: "Inline module `use super::*` referencing enclosing file".into(),
                    confidence: "high",
                };
            }
            let mut base = module_dir.clone();
            let mut idx = 0;
            while idx < segments.len() && segments[idx] == "super" {
                idx += 1;
                if !base.pop() {
                    return ResolvedTarget {
                        classification: ImportClassification::Unresolved,
                        target: None,
                        candidates: Vec::new(),
                        reason: "super:: escapes crate root".into(),
                        confidence: "medium",
                    };
                }
            }
            if let Some(hit) = resolve_segments_in_dir(&base, &segments[idx..], paths, &file.path) {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(hit),
                    candidates: Vec::new(),
                    reason: "Resolved via super:: path".into(),
                    confidence: "high",
                };
            }
            if let Some(mod_rs) = clean_rel(&base.join("mod.rs")) {
                if paths.contains(&mod_rs) && mod_rs != file.path {
                    return ResolvedTarget {
                        classification: ImportClassification::ResolvedInternal,
                        target: Some(mod_rs),
                        candidates: Vec::new(),
                        reason: "Resolved to super:: module".into(),
                        confidence: "medium",
                    };
                }
            }
            ResolvedTarget {
                classification: ImportClassification::Unresolved,
                target: None,
                candidates: Vec::new(),
                reason: "Unresolved super:: path".into(),
                confidence: if cfg_gated { "low" } else { "medium" },
            }
        }
        other => {
            let norm = normalize_rust_ident(other);
            // 1. Check path dependency on the owning crate.
            if let Some(info) = crate_info {
                if let Some(dep_src) = info.path_deps.get(&norm) {
                    if let Some(hit) =
                        resolve_segments_in_dir(dep_src, &segments[1..], paths, &file.path)
                    {
                        return ResolvedTarget {
                            classification: ImportClassification::ResolvedWorkspace,
                            target: Some(hit),
                            candidates: Vec::new(),
                            reason: format!("Resolved via Cargo path dependency `{other}`"),
                            confidence: "high",
                        };
                    }
                    if let Some(lib) = clean_rel(&dep_src.join("lib.rs")) {
                        if paths.contains(&lib) && lib != file.path {
                            return ResolvedTarget {
                                classification: ImportClassification::ResolvedWorkspace,
                                target: Some(lib),
                                candidates: Vec::new(),
                                reason: format!("Resolved to Cargo path dependency `{other}` root"),
                                confidence: "high",
                            };
                        }
                    }
                }
            }

            // 2. Check workspace member crates.
            if cargo.ambiguous_workspace_crates.contains(&norm) {
                return ResolvedTarget {
                    classification: ImportClassification::Ambiguous,
                    target: None,
                    candidates: Vec::new(),
                    reason: format!("Multiple workspace crates share name `{other}`"),
                    confidence: "low",
                };
            }
            if let Some(ws_src) = cargo.workspace_crates.get(&norm) {
                if let Some(hit) =
                    resolve_segments_in_dir(ws_src, &segments[1..], paths, &file.path)
                {
                    return ResolvedTarget {
                        classification: ImportClassification::ResolvedWorkspace,
                        target: Some(hit),
                        candidates: Vec::new(),
                        reason: format!("Resolved workspace crate `{other}`"),
                        confidence: "high",
                    };
                }
                if let Some(lib) = clean_rel(&ws_src.join("lib.rs")) {
                    if paths.contains(&lib) && lib != file.path {
                        return ResolvedTarget {
                            classification: ImportClassification::ResolvedWorkspace,
                            target: Some(lib),
                            candidates: Vec::new(),
                            reason: format!("Resolved to workspace crate `{other}` lib.rs"),
                            confidence: "high",
                        };
                    }
                }
            }

            // 3. Check declared external dependency in owning Cargo.toml (handles local shadowing first? Checked above!).
            if let Some(info) = crate_info {
                if info.declared_deps.contains(&norm) {
                    return ResolvedTarget {
                        classification: ImportClassification::DeclaredExternal,
                        target: Some(other.to_owned()),
                        candidates: Vec::new(),
                        reason: format!("Declared in Cargo.toml (`{other}`)"),
                        confidence: "high",
                    };
                }
            }

            // 4. Standard library namespaces (after checking local/workspace shadowing).
            if matches!(other, "std" | "core" | "alloc") {
                return ResolvedTarget {
                    classification: ImportClassification::StandardLibrary,
                    target: Some(other.to_owned()),
                    candidates: Vec::new(),
                    reason: format!("Rust standard library `{other}`"),
                    confidence: "high",
                };
            }

            // 5. Fallback: local sibling module without explicit `self::` (2018+ or mod-local).
            if let Some(hit) = resolve_segments_in_dir(&module_dir, segments, paths, &file.path) {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(hit),
                    candidates: Vec::new(),
                    reason: "Resolved relative to current module directory".into(),
                    confidence: "medium",
                };
            }

            ResolvedTarget {
                classification: ImportClassification::Unresolved,
                target: None,
                candidates: Vec::new(),
                reason: if cfg_gated {
                    format!("Undeclared or cfg-gated crate `{other}`")
                } else {
                    format!("Undeclared crate or unresolved module `{other}`")
                },
                confidence: if cfg_gated { "low" } else { "medium" },
            }
        }
    }
}
