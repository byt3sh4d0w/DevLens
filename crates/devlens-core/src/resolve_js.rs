//! JavaScript and TypeScript import classification and tsconfig/relative resolution.
use crate::{
    metadata::{clean_rel, JsMetadata},
    model::{FileReport, ImportClassification},
    resolve_rust::ResolvedTarget,
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const SOURCE_EXTS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const ASSET_EXTS: &[&str] = &[
    "css", "scss", "sass", "less", "json", "svg", "png", "jpg", "jpeg", "gif", "webp", "ico",
    "wasm", "md", "txt", "yaml", "yml",
];

const NODE_BUILTINS: &[&str] = &[
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

fn has_asset_ext(spec: &str) -> bool {
    let clean_spec = spec.split(['?', '#']).next().unwrap_or(spec);
    Path::new(clean_spec)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ASSET_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
}

fn try_resolve_base(base: &Path, paths: &BTreeSet<String>, self_path: &str) -> Option<String> {
    let mut candidates: Vec<PathBuf> = vec![base.to_path_buf()];
    // If import ends with `.js`/`.mjs` in TypeScript ESM, also try `.ts`/`.tsx`/`.mts`.
    if let Some(ext) = base.extension().and_then(|e| e.to_str()) {
        if matches!(ext, "js" | "jsx" | "mjs" | "cjs") {
            for ts_ext in ["ts", "tsx", "mts", "cts"] {
                candidates.push(base.with_extension(ts_ext));
            }
        }
    } else {
        for ext in SOURCE_EXTS {
            candidates.push(base.with_extension(ext));
            candidates.push(base.join(format!("index.{ext}")));
        }
    }
    candidates
        .into_iter()
        .filter_map(|p| clean_rel(&p))
        .find(|p| paths.contains(p) && p != self_path)
}

fn extract_npm_package_name(spec: &str) -> Option<&str> {
    if spec.starts_with('@') {
        let mut parts = spec.splitn(3, '/');
        let scope = parts.next()?;
        let pkg = parts.next()?;
        if scope.len() > 1 && !pkg.is_empty() {
            let end = scope.len() + 1 + pkg.len();
            return Some(&spec[..end]);
        }
        None
    } else {
        spec.split('/').next().filter(|s| !s.is_empty())
    }
}

fn resolve_via_tsconfig(
    file_dir: &Path,
    spec: &str,
    js: &JsMetadata,
    paths: &BTreeSet<String>,
    self_path: &str,
) -> Option<String> {
    for cfg in &js.tsconfigs {
        if !cfg.dir.as_os_str().is_empty() && !file_dir.starts_with(&cfg.dir) {
            continue;
        }
        let anchor = cfg.base_url.as_ref().unwrap_or(&cfg.dir);
        for (pattern, targets) in &cfg.paths {
            if let Some((pre, post)) = pattern.split_once('*') {
                if spec.starts_with(pre)
                    && spec.ends_with(post)
                    && spec.len() >= pre.len() + post.len()
                {
                    let matched = &spec[pre.len()..spec.len() - post.len()];
                    for target in targets {
                        let replaced = target.replace('*', matched);
                        if let Some(hit) =
                            try_resolve_base(&anchor.join(replaced), paths, self_path)
                        {
                            return Some(hit);
                        }
                    }
                }
            } else if pattern == spec {
                for target in targets {
                    if let Some(hit) = try_resolve_base(&anchor.join(target), paths, self_path) {
                        return Some(hit);
                    }
                }
            }
        }
        if let Some(base_url) = &cfg.base_url {
            if let Some(hit) = try_resolve_base(&base_url.join(spec), paths, self_path) {
                return Some(hit);
            }
        }
    }
    None
}

pub(crate) fn resolve_js_import(
    file: &FileReport,
    source: &str,
    is_dynamic: bool,
    paths: &BTreeSet<String>,
    js: &JsMetadata,
) -> ResolvedTarget {
    if is_dynamic && source.is_empty() {
        return ResolvedTarget {
            classification: ImportClassification::DynamicOrUnsupported,
            target: None,
            candidates: Vec::new(),
            reason: "Dynamic import expression with non-literal specifier".into(),
            confidence: "high",
        };
    }

    let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
    let clean_spec = source.split(['?', '#']).next().unwrap_or(source);

    if clean_spec.starts_with('.') {
        if has_asset_ext(clean_spec) {
            return ResolvedTarget {
                classification: ImportClassification::NonCodeAsset,
                target: Some(clean_spec.to_owned()),
                candidates: Vec::new(),
                reason: "Relative non-code or asset import".into(),
                confidence: "high",
            };
        }
        if let Some(hit) = try_resolve_base(&parent.join(clean_spec), paths, &file.path) {
            return ResolvedTarget {
                classification: ImportClassification::ResolvedInternal,
                target: Some(hit),
                candidates: Vec::new(),
                reason: if is_dynamic {
                    "Resolved static dynamic-import target".into()
                } else {
                    "Resolved relative JS/TS module".into()
                },
                confidence: "high",
            };
        }
        return ResolvedTarget {
            classification: ImportClassification::Unresolved,
            target: None,
            candidates: Vec::new(),
            reason: format!("Missing relative target `{clean_spec}`"),
            confidence: "high",
        };
    }

    // Check tsconfig.json paths/baseUrl BEFORE classifying as external package.
    if let Some(hit) = resolve_via_tsconfig(parent, clean_spec, js, paths, &file.path) {
        return ResolvedTarget {
            classification: ImportClassification::ResolvedInternal,
            target: Some(hit),
            candidates: Vec::new(),
            reason: format!("Resolved via tsconfig path/baseUrl alias `{clean_spec}`"),
            confidence: "high",
        };
    }

    if clean_spec.starts_with("node:") || NODE_BUILTINS.contains(&clean_spec) {
        return ResolvedTarget {
            classification: ImportClassification::StandardLibrary,
            target: Some(clean_spec.to_owned()),
            candidates: Vec::new(),
            reason: format!("Node.js built-in module `{clean_spec}`"),
            confidence: "high",
        };
    }

    if let Some(pkg) = extract_npm_package_name(clean_spec) {
        if js.declared_packages.contains(pkg) {
            return ResolvedTarget {
                classification: ImportClassification::DeclaredExternal,
                target: Some(pkg.to_owned()),
                candidates: Vec::new(),
                reason: format!("Declared in package.json (`{pkg}`)"),
                confidence: "high",
            };
        }
    }

    if has_asset_ext(clean_spec) {
        return ResolvedTarget {
            classification: ImportClassification::NonCodeAsset,
            target: Some(clean_spec.to_owned()),
            candidates: Vec::new(),
            reason: "Non-code or asset import".into(),
            confidence: "medium",
        };
    }

    ResolvedTarget {
        classification: ImportClassification::Unresolved,
        target: None,
        candidates: Vec::new(),
        reason: format!("Undeclared package or unresolved alias `{clean_spec}`"),
        confidence: "medium",
    }
}
