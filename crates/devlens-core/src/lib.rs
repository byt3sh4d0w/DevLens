//! Bounded, read-only static analysis. Edges point from importer to imported file.
mod classify;
mod extract;
mod metadata;
mod model;
mod resolve_js;
mod resolve_python;
mod resolve_rust;
mod security;

pub use model::{
    AnalysisTimings, Edge, FileReport, Finding, ImportClassification, ImportEvidence,
    ImportSummary, Report, Symbol,
};

use anyhow::{anyhow, Context, Result};
use ignore::WalkBuilder;
use petgraph::{algo::kosaraju_scc, graph::DiGraph};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Instant,
};
use tree_sitter::{Language, Parser};

static SECRET_RE: OnceLock<Regex> = OnceLock::new();

const MAX_FILES: usize = 5000;
const MAX_BYTES: u64 = 1024 * 1024;
const TOTAL_BYTES: u64 = 64 * 1024 * 1024;

fn language(path: &Path) -> Option<(&'static str, &'static str, Language)> {
    match path.extension()?.to_str()? {
        "rs" => Some(("Rust", "Rust", tree_sitter_rust::LANGUAGE.into())),
        "py" => Some(("Python", "Python", tree_sitter_python::LANGUAGE.into())),
        "js" | "jsx" | "mjs" | "cjs" => Some((
            "JavaScript",
            "JavaScript",
            tree_sitter_javascript::LANGUAGE.into(),
        )),
        "ts" | "mts" | "cts" => Some((
            "TypeScript",
            "TypeScript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        )),
        "tsx" => Some((
            "TypeScript",
            "TSX",
            tree_sitter_typescript::LANGUAGE_TSX.into(),
        )),
        _ => None,
    }
}

/// Scan the repository within configured limits and build the analysis report.
pub fn analyze(root: &Path) -> Result<Report> {
    let root = root.canonicalize().context("Cannot open repository")?;
    if !root.is_dir() {
        return Err(anyhow!("Repository must be a directory"));
    }

    let total_started = Instant::now();
    let mut report = Report {
        files: vec![],
        edges: vec![],
        cycles: vec![],
        findings: vec![],
        warnings: vec![],
        languages: BTreeMap::new(),
        unresolved_imports: 0,
        external_or_builtin_imports: 0,
        non_file_imports: 0,
        import_summary: ImportSummary::default(),
        import_evidence: vec![],
        timings: AnalysisTimings::default(),
    };

    let secret_re = SECRET_RE.get_or_init(|| {
        Regex::new(r#"(?i)(api[_-]?key|secret|password|token)\s*[:=]\s*["'][^"'\r\n]{12,}["']"#)
            .expect("constant secret regex")
    });
    let mut ast_parse_ns = 0u128;
    let mut security_ns = 0u128;

    let mut total = 0u64;
    let mut visited = 0usize;
    let mut cargo_manifests = Vec::new();
    let mut package_jsons = Vec::new();
    let mut tsconfigs = Vec::new();
    let mut pyprojects = Vec::new();
    let mut requirements = Vec::new();
    let mut parsers: BTreeMap<&'static str, Parser> = BTreeMap::new();

    let walker = WalkBuilder::new(&root)
        .hidden(true)
        .follow_links(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .require_git(false)
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some(
                    "node_modules"
                        | "target"
                        | "dist"
                        | "vendor"
                        | "build"
                        | "__pycache__"
                        | ".devlens-workspaces"
                )
            )
        })
        .build();

    for entry in walker {
        visited += 1;
        if visited > 100_000 {
            report.warnings.push("Directory entry limit reached".into());
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                if report.warnings.len() < 100 {
                    report.warnings.push("Unreadable directory entry".into());
                }
                continue;
            }
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }

        if let Some(rel_path) = entry
            .path()
            .strip_prefix(&root)
            .ok()
            .and_then(metadata::clean_rel)
        {
            let file_name = entry.file_name().to_str().unwrap_or("");
            match file_name {
                "Cargo.toml" => cargo_manifests.push(PathBuf::from(&rel_path)),
                "package.json" => package_jsons.push(PathBuf::from(&rel_path)),
                "tsconfig.json" => tsconfigs.push(PathBuf::from(&rel_path)),
                "pyproject.toml" => pyprojects.push(PathBuf::from(&rel_path)),
                n if n.starts_with("requirements") && n.ends_with(".txt") => {
                    requirements.push(PathBuf::from(&rel_path))
                }
                _ => {}
            }
        }

        let Some((lang, parser_key, grammar)) = language(entry.path()) else {
            continue;
        };
        if report.files.len() >= MAX_FILES {
            report.warnings.push("File limit reached".into());
            break;
        }
        let Ok(canonical) = entry.path().canonicalize() else {
            continue;
        };
        if !canonical.starts_with(&root) {
            continue;
        }
        let Some(path) = entry
            .path()
            .strip_prefix(&root)
            .ok()
            .and_then(metadata::clean_rel)
        else {
            continue;
        };
        let Ok(file_meta) = fs::metadata(&canonical) else {
            continue;
        };
        if file_meta.len() > MAX_BYTES {
            if report.warnings.len() < 100 {
                report
                    .warnings
                    .push(format!("Skipped oversized file: {path}"));
            }
            continue;
        }
        let mut bytes = Vec::new();
        if fs::File::open(&canonical)
            .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .is_err()
            || bytes.len() as u64 > MAX_BYTES
        {
            continue;
        }
        total += bytes.len() as u64;
        if total > TOTAL_BYTES {
            report
                .warnings
                .push("Total source byte limit reached".into());
            break;
        }
        let Ok(src) = String::from_utf8(bytes) else {
            continue;
        };

        let parser = match parsers.entry(parser_key) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let mut p = Parser::new();
                p.set_language(&grammar).context("Grammar incompatible")?;
                p.set_timeout_micros(1_000_000);
                e.insert(p)
            }
        };
        let parse_t0 = Instant::now();
        let Some(tree) = parser.parse(&src, None) else {
            if report.warnings.len() < 100 {
                report.warnings.push(format!("Parser timed out: {path}"));
            }
            continue;
        };

        let mut file = FileReport {
            path: path.clone(),
            language: lang.into(),
            lines: src.lines().count(),
            branches: 0,
            syntax_errors: tree.root_node().has_error(),
            symbols: vec![],
            imports: vec![],
            extracted_imports: vec![],
        };
        extract::inspect_node(tree.root_node(), src.as_bytes(), lang, &mut file, 0);
        ast_parse_ns += parse_t0.elapsed().as_nanos();

        let sec_t0 = Instant::now();
        security::scan_security_findings(
            &path,
            lang,
            &src,
            tree.root_node(),
            secret_re,
            &mut report.findings,
        );
        security_ns += sec_t0.elapsed().as_nanos();

        *report.languages.entry(lang.into()).or_default() += 1;
        report.files.push(file);
    }

    report.files.sort_by(|a, b| a.path.cmp(&b.path));
    let paths: BTreeSet<String> = report.files.iter().map(|f| f.path.clone()).collect();
    let manifest_t0 = Instant::now();
    let repo_metadata = metadata::load_repo_metadata(
        &root,
        &cargo_manifests,
        &package_jsons,
        &tsconfigs,
        &pyprojects,
        &requirements,
    );
    let manifest_ms = manifest_t0.elapsed().as_millis() as u64;

    let resolve_t0 = Instant::now();
    let (edges, summary, evidence) =
        classify::classify_all_imports(&report.files, &paths, &repo_metadata);
    let import_resolve_ms = resolve_t0.elapsed().as_millis() as u64;

    let graph_t0 = Instant::now();
    report.edges = edges.into_iter().collect();
    report.cycles = cycles(&report.files, &report.edges);
    let graph_ms = graph_t0.elapsed().as_millis() as u64;

    report.import_summary = summary;
    report.import_evidence = evidence;
    report.unresolved_imports = report.import_summary.unresolved + report.import_summary.ambiguous;
    report.external_or_builtin_imports =
        report.import_summary.declared_external + report.import_summary.standard_library;
    report.non_file_imports =
        report.import_summary.non_code_asset + report.import_summary.dynamic_or_unsupported;
    report.timings = AnalysisTimings {
        manifest_ms,
        ast_parse_ms: (ast_parse_ns / 1_000_000) as u64,
        security_ms: (security_ns / 1_000_000) as u64,
        import_resolve_ms,
        graph_ms,
        total_ms: total_started.elapsed().as_millis() as u64,
    };

    // Raw import text can contain sensitive literals. Do not expose it in FileReport.
    for f in &mut report.files {
        f.imports.clear();
    }
    Ok(report)
}

/// Find strongly connected components in the resolved dependency graph.
fn cycles(files: &[FileReport], edges: &[Edge]) -> Vec<Vec<String>> {
    let mut graph = DiGraph::<&str, ()>::new();
    let mut indices = BTreeMap::new();
    for f in files {
        indices.insert(f.path.as_str(), graph.add_node(f.path.as_str()));
    }
    for e in edges {
        if let (Some(a), Some(b)) = (indices.get(e.from.as_str()), indices.get(e.to.as_str())) {
            graph.add_edge(*a, *b, ());
        }
    }
    let mut result: Vec<Vec<String>> = kosaraju_scc(&graph)
        .into_iter()
        .filter(|c| c.len() > 1)
        .map(|c| {
            let mut names: Vec<_> = c.into_iter().map(|i| graph[i].to_owned()).collect();
            names.sort();
            names
        })
        .collect();
    result.sort();
    result
}

/// Traverse reverse dependencies to estimate the impact of changing a file.
pub fn impact(report: &Report, target: &str) -> Vec<String> {
    let mut reverse: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in &report.edges {
        reverse.entry(&e.to).or_default().push(&e.from);
    }
    let mut seen = BTreeSet::from([target]);
    let mut q = VecDeque::from([target]);
    while let Some(item) = q.pop_front() {
        if let Some(dependents) = reverse.get(item) {
            for &dependent in dependents {
                if seen.insert(dependent) {
                    q.push_back(dependent);
                }
            }
        }
    }
    seen.remove(target);
    seen.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Create a unique, writable temporary workspace with automatic cleanup on drop/panic.
    pub(crate) fn create_test_workspace() -> tempfile::TempDir {
        let mut candidates = Vec::new();
        if let Some(dir) = std::env::var_os("DEVLENS_TEST_TEMP") {
            candidates.push(PathBuf::from(dir));
        }
        candidates.push(std::env::temp_dir());
        candidates
            .push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/devlens-test-tmp"));

        let mut last_err = None;
        for base in candidates {
            if let Err(err) = fs::create_dir_all(&base) {
                last_err = Some(err);
                continue;
            }
            match tempfile::Builder::new()
                .prefix("devlens-test-")
                .tempdir_in(&base)
            {
                Ok(dir) => return dir,
                Err(err) => last_err = Some(err),
            }
        }
        panic!("Cannot create writable test workspace: {last_err:?}");
    }

    #[test]
    fn path_escape() {
        assert!(metadata::clean_rel(Path::new("../secret")).is_none());
        assert_eq!(metadata::clean_rel(Path::new("a/../b")), Some("b".into()));
    }

    #[test]
    fn graph_and_parser() {
        let workspace = create_test_workspace();
        let root = workspace.path();
        fs::write(
            root.join("a.py"),
            "import b\ndef hello():\n    if True: return 1\n",
        )
        .unwrap();
        fs::write(
            root.join("b.py"),
            "import a\npassword = 'abcdefghijklmnop'\n",
        )
        .unwrap();
        let r = analyze(root).unwrap();
        assert_eq!(r.edges.len(), 2);
        assert_eq!(r.cycles.len(), 1);
        assert_eq!(impact(&r, "a.py"), vec!["b.py"]);
        assert_eq!(r.files[0].symbols[0].name, "hello");
        assert_eq!(r.findings.len(), 1);
        assert!(!r.findings[0].message.contains("abcdefghijklmnop"));
    }

    #[test]
    fn test_workspace_is_unique_and_cleans_up() {
        let first = create_test_workspace();
        let second = create_test_workspace();
        assert_ne!(first.path(), second.path());
        let first_path = first.path().to_path_buf();
        let marker = first_path.join("marker.txt");
        fs::write(&marker, "ok").unwrap();
        assert!(marker.exists());
        drop(first);
        assert!(!first_path.exists());
    }

    #[test]
    fn test_workspace_cleans_up_on_panic() {
        let mut leaked_path = None;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let ws = create_test_workspace();
            leaked_path = Some(ws.path().to_path_buf());
            fs::write(ws.path().join("temp.py"), "x = 1\n").unwrap();
            panic!("simulated test failure");
        }));
        assert!(result.is_err());
        let path = leaked_path.expect("workspace path recorded before panic");
        assert!(!path.exists());
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;

    #[test]
    fn crate_root_is_not_repository_root() {
        let file = FileReport {
            path: "crates/gui/src/window.rs".into(),
            language: "Rust".into(),
            lines: 1,
            branches: 0,
            syntax_errors: false,
            symbols: vec![],
            imports: vec![],
            extracted_imports: vec![],
        };
        let paths = BTreeSet::from([
            "crates/gui/src/state.rs".into(),
            "src/state.rs".into(),
            "crates/core/src/model.rs".into(),
        ]);
        let mut cargo = metadata::CargoMetadata::default();
        cargo
            .workspace_crates
            .insert("engine".into(), PathBuf::from("crates/core/src"));

        let res1 = resolve_rust::resolve_rust_use_segments(
            &file,
            &["crate".into(), "state".into(), "State".into()],
            false,
            false,
            &paths,
            &cargo,
        );
        assert_eq!(res1.target.as_deref(), Some("crates/gui/src/state.rs"));

        let res2 = resolve_rust::resolve_rust_use_segments(
            &file,
            &["engine".into(), "model".into(), "Model".into()],
            false,
            false,
            &paths,
            &cargo,
        );
        assert_eq!(res2.target.as_deref(), Some("crates/core/src/model.rs"));

        let res3 = resolve_rust::resolve_rust_use_segments(
            &file,
            &["unknown".into(), "state".into(), "State".into()],
            false,
            false,
            &paths,
            &cargo,
        );
        assert_eq!(res3.classification, ImportClassification::Unresolved);
    }
}
