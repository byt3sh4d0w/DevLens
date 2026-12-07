//! Session-cached repository metadata loaders (Cargo.toml, package.json, tsconfig.json, pyproject.toml, requirements).
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub(crate) struct RustCrateInfo {
    pub declared_deps: BTreeSet<String>,
    pub path_deps: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CargoMetadata {
    pub crates_by_src: BTreeMap<PathBuf, RustCrateInfo>,
    pub workspace_crates: BTreeMap<String, PathBuf>,
    pub ambiguous_workspace_crates: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TsConfigInfo {
    pub dir: PathBuf,
    pub base_url: Option<PathBuf>,
    pub paths: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct JsMetadata {
    pub declared_packages: BTreeSet<String>,
    pub tsconfigs: Vec<TsConfigInfo>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PythonMetadata {
    pub declared_packages: BTreeSet<String>,
    pub source_roots: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RepoMetadata {
    pub cargo: CargoMetadata,
    pub js: JsMetadata,
    pub python: PythonMetadata,
}

/// Normalize repository-relative paths without allowing traversal above the root.
pub(crate) fn clean_rel(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::Normal(p) => parts.push(p.to_str()?.to_owned()),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

fn read_bounded_within_root(root: &Path, candidate: &Path) -> Option<String> {
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(root) {
        return None;
    }
    let meta = fs::metadata(&canonical).ok()?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    fs::read_to_string(canonical).ok()
}

pub(crate) fn normalize_rust_ident(name: &str) -> String {
    name.trim().replace('-', "_")
}

pub(crate) fn normalize_python_pkg(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace(['-', '.'], "_")
}

/// Strip JSONC comments (`//`, `/* */`) and trailing commas while preserving string literals.
pub(crate) fn strip_jsonc(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            out.push(b as char);
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        out.push(b as char);
        i += 1;
    }

    // Remove trailing commas before `}` or `]`.
    let mut cleaned = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    in_string = false;
    escaped = false;
    let mut idx = 0;
    while idx < chars.len() {
        let c = chars[idx];
        if in_string {
            cleaned.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            idx += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            cleaned.push(c);
            idx += 1;
            continue;
        }
        if c == ',' {
            let mut lookahead = idx + 1;
            while lookahead < chars.len() && chars[lookahead].is_whitespace() {
                lookahead += 1;
            }
            if lookahead < chars.len() && matches!(chars[lookahead], '}' | ']') {
                idx += 1;
                continue;
            }
        }
        cleaned.push(c);
        idx += 1;
    }
    cleaned
}

fn collect_cargo_dep_table(
    table: &toml::map::Map<String, toml::Value>,
    manifest_dir: &Path,
    root: &Path,
    workspace_deps: &BTreeMap<String, Option<PathBuf>>,
    declared: &mut BTreeSet<String>,
    path_deps: &mut BTreeMap<String, PathBuf>,
) {
    for (dep_key, spec) in table {
        let local_alias = normalize_rust_ident(dep_key);
        declared.insert(local_alias.clone());
        if let Some(tbl) = spec.as_table() {
            if let Some(pkg) = tbl.get("package").and_then(|v| v.as_str()) {
                declared.insert(normalize_rust_ident(pkg));
            }
            if let Some(rel_path) = tbl.get("path").and_then(|v| v.as_str()) {
                let target_src = manifest_dir.join(rel_path).join("src");
                if let Some(clean_src) = clean_rel(&target_src) {
                    if root.join(&clean_src).is_dir() {
                        path_deps.insert(local_alias.clone(), PathBuf::from(clean_src));
                    }
                }
            } else if tbl.get("workspace").and_then(|v| v.as_bool()) == Some(true) {
                let lookup = tbl
                    .get("package")
                    .and_then(|v| v.as_str())
                    .map(normalize_rust_ident)
                    .unwrap_or_else(|| local_alias.clone());
                if let Some(Some(ws_path)) = workspace_deps.get(&lookup) {
                    path_deps.insert(local_alias, ws_path.clone());
                }
            }
        }
    }
}

fn parse_cargo_manifests(root: &Path, manifest_rel_paths: &[PathBuf]) -> CargoMetadata {
    let mut meta = CargoMetadata::default();
    let mut workspace_deps: BTreeMap<String, Option<PathBuf>> = BTreeMap::new();
    let mut parsed_docs: Vec<(PathBuf, toml::Value)> = Vec::new();

    for rel in manifest_rel_paths {
        let Some(text) = read_bounded_within_root(root, &root.join(rel)) else {
            continue;
        };
        let Ok(doc) = text.parse::<toml::Value>() else {
            continue;
        };
        let manifest_dir = rel.parent().unwrap_or(Path::new("")).to_path_buf();
        if let Some(ws_table) = doc
            .get("workspace")
            .and_then(|w| w.get("dependencies"))
            .and_then(|d| d.as_table())
        {
            for (k, v) in ws_table {
                let norm = normalize_rust_ident(k);
                let path_val = v
                    .as_table()
                    .and_then(|t| t.get("path"))
                    .and_then(|p| p.as_str())
                    .and_then(|p| clean_rel(&manifest_dir.join(p).join("src")))
                    .map(PathBuf::from);
                workspace_deps.insert(norm, path_val);
            }
        }
        parsed_docs.push((manifest_dir, doc));
    }

    for (manifest_dir, doc) in parsed_docs {
        let src_dir = manifest_dir.join("src");
        let Some(clean_src) = clean_rel(&src_dir) else {
            continue;
        };
        let src_buf = PathBuf::from(&clean_src);
        let mut crate_info = RustCrateInfo::default();

        if let Some(pkg_name) = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
        {
            let lib_name = doc
                .get("lib")
                .and_then(|l| l.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or(pkg_name);
            let norm = normalize_rust_ident(lib_name);
            if meta
                .workspace_crates
                .get(&norm)
                .is_some_and(|old| old != &src_buf)
            {
                meta.ambiguous_workspace_crates.insert(norm.clone());
            }
            meta.workspace_crates.insert(norm, src_buf.clone());
        }

        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(tbl) = doc.get(section).and_then(|v| v.as_table()) {
                collect_cargo_dep_table(
                    tbl,
                    &manifest_dir,
                    root,
                    &workspace_deps,
                    &mut crate_info.declared_deps,
                    &mut crate_info.path_deps,
                );
            }
        }

        if let Some(targets) = doc.get("target").and_then(|t| t.as_table()) {
            for target_spec in targets.values() {
                if let Some(target_tbl) = target_spec.as_table() {
                    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                        if let Some(tbl) = target_tbl.get(section).and_then(|v| v.as_table()) {
                            collect_cargo_dep_table(
                                tbl,
                                &manifest_dir,
                                root,
                                &workspace_deps,
                                &mut crate_info.declared_deps,
                                &mut crate_info.path_deps,
                            );
                        }
                    }
                }
            }
        }

        meta.crates_by_src.insert(src_buf, crate_info);
    }

    for dup in &meta.ambiguous_workspace_crates {
        meta.workspace_crates.remove(dup);
    }
    meta
}

fn parse_js_metadata(root: &Path, pkg_paths: &[PathBuf], tsconfig_paths: &[PathBuf]) -> JsMetadata {
    let mut js = JsMetadata::default();

    for rel in pkg_paths {
        let Some(text) = read_bounded_within_root(root, &root.join(rel)) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        for section in [
            "dependencies",
            "devDependencies",
            "peerDependencies",
            "optionalDependencies",
        ] {
            if let Some(obj) = val.get(section).and_then(|v| v.as_object()) {
                for key in obj.keys() {
                    js.declared_packages.insert(key.clone());
                }
            }
        }
    }

    for rel in tsconfig_paths {
        let Some(text) = read_bounded_within_root(root, &root.join(rel)) else {
            continue;
        };
        let stripped = strip_jsonc(&text);
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&stripped) else {
            continue;
        };
        let dir = rel.parent().unwrap_or(Path::new("")).to_path_buf();
        let Some(opts) = val.get("compilerOptions").and_then(|v| v.as_object()) else {
            continue;
        };
        let base_url = opts
            .get("baseUrl")
            .and_then(|v| v.as_str())
            .and_then(|b| clean_rel(&dir.join(b)))
            .map(PathBuf::from);
        let mut paths = Vec::new();
        if let Some(p_obj) = opts.get("paths").and_then(|v| v.as_object()) {
            for (pattern, targets) in p_obj {
                if let Some(arr) = targets.as_array() {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(|t| t.as_str().map(str::to_owned))
                        .collect();
                    if !list.is_empty() {
                        paths.push((pattern.clone(), list));
                    }
                }
            }
        }
        js.tsconfigs.push(TsConfigInfo {
            dir,
            base_url,
            paths,
        });
    }

    // Sort deepest directory first so nested tsconfig.json takes precedence.
    js.tsconfigs
        .sort_by_key(|a| std::cmp::Reverse(a.dir.components().count()));
    js
}

fn extract_pep508_name(spec: &str) -> Option<String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let name: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(normalize_python_pkg(&name))
    }
}

fn parse_python_metadata(
    root: &Path,
    pyproject_paths: &[PathBuf],
    requirement_paths: &[PathBuf],
) -> PythonMetadata {
    let mut py = PythonMetadata::default();
    let mut roots = BTreeSet::new();
    roots.insert(PathBuf::new());
    if root.join("src").is_dir() {
        roots.insert(PathBuf::from("src"));
    }

    for rel in pyproject_paths {
        if let Some(dir) = rel.parent() {
            if let Some(clean) = clean_rel(dir) {
                roots.insert(PathBuf::from(&clean));
                let src_sub = PathBuf::from(&clean).join("src");
                if root.join(&src_sub).is_dir() {
                    roots.insert(src_sub);
                }
            }
        }
        let Some(text) = read_bounded_within_root(root, &root.join(rel)) else {
            continue;
        };
        let Ok(doc) = text.parse::<toml::Value>() else {
            continue;
        };
        if let Some(deps) = doc
            .get("project")
            .and_then(|p| p.get("dependencies"))
            .and_then(|d| d.as_array())
        {
            for item in deps {
                if let Some(name) = item.as_str().and_then(extract_pep508_name) {
                    py.declared_packages.insert(name);
                }
            }
        }
        if let Some(opt) = doc
            .get("project")
            .and_then(|p| p.get("optional-dependencies"))
            .and_then(|d| d.as_table())
        {
            for group in opt.values() {
                if let Some(arr) = group.as_array() {
                    for item in arr {
                        if let Some(name) = item.as_str().and_then(extract_pep508_name) {
                            py.declared_packages.insert(name);
                        }
                    }
                }
            }
        }
        if let Some(poetry) = doc
            .get("tool")
            .and_then(|t| t.get("poetry"))
            .and_then(|p| p.get("dependencies"))
            .and_then(|d| d.as_table())
        {
            for key in poetry.keys() {
                if key != "python" {
                    py.declared_packages.insert(normalize_python_pkg(key));
                }
            }
        }
    }

    for rel in requirement_paths {
        let Some(text) = read_bounded_within_root(root, &root.join(rel)) else {
            continue;
        };
        for line in text.lines() {
            if let Some(name) = extract_pep508_name(line) {
                py.declared_packages.insert(name);
            }
        }
    }

    py.source_roots = roots.into_iter().collect();
    py.source_roots
        .sort_by_key(|a| std::cmp::Reverse(a.components().count()));
    py
}

pub(crate) fn load_repo_metadata(
    root: &Path,
    cargo_manifests: &[PathBuf],
    package_jsons: &[PathBuf],
    tsconfigs: &[PathBuf],
    pyprojects: &[PathBuf],
    requirements: &[PathBuf],
) -> RepoMetadata {
    RepoMetadata {
        cargo: parse_cargo_manifests(root, cargo_manifests),
        js: parse_js_metadata(root, package_jsons, tsconfigs),
        python: parse_python_metadata(root, pyprojects, requirements),
    }
}
