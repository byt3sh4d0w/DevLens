//! Bounded, read-only static analysis. Edges point from importer to imported file.
use anyhow::{anyhow, Context, Result};
use ignore::WalkBuilder;
use petgraph::{algo::kosaraju_scc, graph::DiGraph};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::{Language, Node, Parser};

const MAX_FILES: usize = 5000;
const MAX_BYTES: u64 = 1024 * 1024;
const TOTAL_BYTES: u64 = 64 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub line: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub rule: String,
    pub severity: String,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileReport {
    pub path: String,
    pub language: String,
    pub lines: usize,
    pub branches: usize,
    pub syntax_errors: bool,
    pub symbols: Vec<Symbol>,
    pub imports: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub from: String,
    pub to: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub files: Vec<FileReport>,
    pub edges: Vec<Edge>,
    pub cycles: Vec<Vec<String>>,
    pub findings: Vec<Finding>,
    pub warnings: Vec<String>,
    pub languages: BTreeMap<String, usize>,
    pub unresolved_imports: usize,
    #[serde(default)]
    pub external_or_builtin_imports: usize,
    #[serde(default)]
    pub non_file_imports: usize,
}
// Select the parser grammar from the source-file extension.
fn language(path: &Path) -> Option<(&'static str, Language)> {
    match path.extension()?.to_str()? {
        "rs" => Some(("Rust", tree_sitter_rust::LANGUAGE.into())),
        "py" => Some(("Python", tree_sitter_python::LANGUAGE.into())),
        "js" | "jsx" | "mjs" => Some(("JavaScript", tree_sitter_javascript::LANGUAGE.into())),
        "ts" => Some((
            "TypeScript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        )),
        "tsx" => Some(("TypeScript", tree_sitter_typescript::LANGUAGE_TSX.into())),
        _ => None,
    }
}
// Walk named AST nodes with a depth limit; collect symbols, imports and branch counts.
fn inspect_node(node: Node<'_>, src: &[u8], report: &mut FileReport, depth: usize) {
    if depth > 512 {
        report.syntax_errors = true;
        return;
    }
    let kind = node.kind();
    if matches!(
        kind,
        "if_statement"
            | "if_expression"
            | "for_statement"
            | "for_expression"
            | "while_statement"
            | "while_expression"
            | "match_arm"
            | "case_clause"
            | "except_clause"
            | "catch_clause"
            | "conditional_expression"
            | "ternary_expression"
    ) {
        report.branches += 1;
    }
    if matches!(
        kind,
        "function_item"
            | "function_definition"
            | "function_declaration"
            | "method_definition"
            | "class_definition"
            | "class_declaration"
            | "struct_item"
            | "enum_item"
            | "trait_item"
    ) {
        if let Some(name) = node
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(src).ok())
        {
            report.symbols.push(Symbol {
                name: name.to_owned(),
                kind: kind.to_owned(),
                line: node.start_position().row + 1,
            });
        }
    }
    if matches!(
        kind,
        "import_statement"
            | "import_from_statement"
            | "use_declaration"
            | "mod_item"
            | "export_statement"
    ) {
        if let Ok(text) = node.utf8_text(src) {
            report.imports.push(text.chars().take(4096).collect());
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        inspect_node(child, src, report, depth + 1);
    }
}
// Normalize repository-relative paths without allowing traversal above the root.
fn clean(path: &Path) -> Option<String> {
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
// Resolve candidate source paths using language-specific rules.
fn resolve(
    file: &FileReport,
    import: &str,
    paths: &BTreeSet<String>,
    quoted: &Regex,
    packages: &BTreeMap<String, PathBuf>,
) -> Vec<String> {
    let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
    let mut candidates = Vec::<PathBuf>::new();
    match file.language.as_str() {
        "JavaScript" | "TypeScript" => {
            if let Some(m) = quoted.captures(import).and_then(|c| c.get(1)) {
                if m.as_str().starts_with('.') {
                    let base = parent.join(m.as_str());
                    candidates.push(base.clone());
                    for ext in ["ts", "tsx", "js", "jsx", "mjs"] {
                        candidates.push(base.with_extension(ext));
                        candidates.push(base.join(format!("index.{ext}")));
                    }
                }
            }
        }
        "Python" => {
            let module = if let Some(s) = import.strip_prefix("from ") {
                s.split_whitespace().next()
            } else {
                import
                    .strip_prefix("import ")
                    .and_then(|s| s.split(|c: char| c.is_whitespace() || c == ',').next())
            };
            if let Some(module) = module {
                let dots = module.chars().take_while(|c| *c == '.').count();
                let rest = module.trim_start_matches('.').replace('.', "/");
                let mut base = if dots > 0 {
                    parent.to_path_buf()
                } else {
                    PathBuf::new()
                };
                for _ in 1..dots {
                    base.push("..");
                }
                base.push(rest);
                candidates.push(base.with_extension("py"));
                candidates.push(base.join("__init__.py"));
            }
        }
        "Rust" => {
            let stem = Path::new(&file.path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let module_dir = if matches!(stem, "lib" | "main" | "mod") {
                parent.to_path_buf()
            } else {
                parent.join(stem)
            };
            let root = parent
                .ancestors()
                .find(|p| p.file_name().is_some_and(|n| n == "src"))
                .unwrap_or(parent);
            if let Some(module) = import
                .trim()
                .strip_prefix("pub mod ")
                .or_else(|| import.trim().strip_prefix("mod "))
                .and_then(|s| s.strip_suffix(';'))
            {
                candidates.push(module_dir.join(format!("{module}.rs")));
                candidates.push(module_dir.join(module).join("mod.rs"));
            }
            if let Some(use_path) = import
                .trim()
                .strip_prefix("use ")
                .or_else(|| import.trim().strip_prefix("pub use "))
            {
                let mut segments = use_path.trim_end_matches(';').split("::").peekable();
                let mut base = match segments.peek().copied() {
                    Some("crate") => {
                        segments.next();
                        root.to_path_buf()
                    }
                    Some("self") => {
                        segments.next();
                        module_dir.clone()
                    }
                    Some("super") => {
                        let mut b = module_dir.clone();
                        while segments.peek() == Some(&"super") {
                            segments.next();
                            b.pop();
                        }
                        b
                    }
                    Some(name) => {
                        if let Some(package) = packages.get(name) {
                            segments.next();
                            candidates.push(package.join("lib.rs"));
                            package.clone()
                        } else {
                            return vec![];
                        }
                    }
                    None => return vec![],
                };
                let mut local = Vec::new();
                for part in segments {
                    if part.is_empty()
                        || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        break;
                    }
                    local.push(base.join(format!("{part}.rs")));
                    local.push(base.join(part).join("mod.rs"));
                    base.push(part);
                }
                local.reverse();
                local.extend(candidates);
                candidates = local;
            }
        }
        _ => {}
    }
    candidates
        .into_iter()
        .filter_map(|p| clean(&p))
        .filter(|p| paths.contains(p) && p != &file.path)
        .take(1)
        .collect()
}
// Scan the repository within configured limits and build the analysis report.
pub fn analyze(root: &Path) -> Result<Report> {
    let root = root.canonicalize().context("Cannot open repository")?;
    if !root.is_dir() {
        return Err(anyhow!("Repository must be a directory"));
    }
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
    };
    let secret =
        Regex::new(r#"(?i)(api[_-]?key|secret|password|token)\s*[:=]\s*["'][^"'\r\n]{12,}["']"#)?;
    let danger = Regex::new(r"\b(eval|exec)\s*\(")?;
    let quoted = Regex::new(r#"['"]([^'"]+)['"]"#)?;
    let mut total = 0;
    let mut visited = 0;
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
        let Some((lang, grammar)) = language(entry.path()) else {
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
        let Some(path) = entry.path().strip_prefix(&root).ok().and_then(clean) else {
            continue;
        };
        let Ok(metadata) = fs::metadata(&canonical) else {
            continue;
        };
        if metadata.len() > MAX_BYTES {
            if report.warnings.len() < 100 {
                report
                    .warnings
                    .push(format!("Skipped oversized file: {path}"));
            }
            continue;
        }
        use std::io::Read;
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
        let mut parser = Parser::new();
        parser
            .set_language(&grammar)
            .context("Grammar incompatible")?;
        parser.set_timeout_micros(1_000_000);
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
        };
        inspect_node(tree.root_node(), src.as_bytes(), &mut file, 0);
        for (i, line) in src.lines().enumerate() {
            if report.findings.len() >= 2000 {
                break;
            }
            if secret.is_match(line) {
                report.findings.push(Finding {
                    path: path.clone(),
                    line: i + 1,
                    rule: "possible-hardcoded-secret".into(),
                    severity: "review".into(),
                    message: "Possible hardcoded credential; value redacted. Verify manually."
                        .into(),
                });
            }
            if danger.is_match(line) {
                report.findings.push(Finding {
                    path: path.clone(),
                    line: i + 1,
                    rule: "dynamic-execution".into(),
                    severity: "review".into(),
                    message: "Dynamic execution pattern; review input trust and context.".into(),
                });
            }
        }
        *report.languages.entry(lang.into()).or_default() += 1;
        report.files.push(file);
    }
    report.files.sort_by(|a, b| a.path.cmp(&b.path));
    let paths: BTreeSet<_> = report.files.iter().map(|f| f.path.clone()).collect();
    let mut packages: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for file in &report.files {
        if file.language != "Rust" {
            continue;
        }
        let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
        if let Some(src) = parent
            .ancestors()
            .find(|p| p.file_name().is_some_and(|n| n == "src"))
        {
            if let Some(base) = src.parent() {
                let manifest = root.join(base).join("Cargo.toml");
                if let Ok(canonical) = manifest.canonicalize() {
                    if canonical.starts_with(&root)
                        && fs::metadata(&canonical)
                            .is_ok_and(|m| m.is_file() && m.len() < MAX_BYTES)
                    {
                        if let Ok(text) = fs::read_to_string(canonical) {
                            if let Ok(doc) = text.parse::<toml::Value>() {
                                if let Some(name) = doc
                                    .get("package")
                                    .and_then(|p| p.get("name"))
                                    .and_then(|n| n.as_str())
                                {
                                    let name = doc
                                        .get("lib")
                                        .and_then(|p| p.get("name"))
                                        .and_then(|n| n.as_str())
                                        .unwrap_or(name)
                                        .replace('-', "_");
                                    if packages.get(&name).is_some_and(|old| old.as_path() != src) {
                                        ambiguous.insert(name.clone());
                                    }
                                    packages.insert(name, src.to_path_buf());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for name in ambiguous {
        packages.remove(&name);
    }
    let mut edges = BTreeSet::new();
    for file in &report.files {
        for import in &file.imports {
            let targets = resolve(file, import, &paths, &quoted, &packages);
            if targets.is_empty() {
                let text = import.trim();
                if file.language == "Rust"
                    && (text.starts_with("use std::")
                        || text.starts_with("use core::")
                        || text.starts_with("use alloc::"))
                {
                    report.external_or_builtin_imports += 1;
                } else if (file.language == "Rust" && text.contains('{') && !text.contains("use "))
                    || matches!(file.language.as_str(), "JavaScript" | "TypeScript")
                        && !quoted.is_match(text)
                {
                    report.non_file_imports += 1;
                } else {
                    report.unresolved_imports += 1;
                }
            }
            for to in targets {
                edges.insert(Edge {
                    from: file.path.clone(),
                    to,
                });
            }
        }
    }
    report.edges = edges.into_iter().collect();
    report.cycles = cycles(&report.files, &report.edges);
    // Raw import text can contain sensitive literals. Do not expose it in reports.
    for f in &mut report.files {
        f.imports.clear();
    }
    Ok(report)
}
// Find strongly connected components in the resolved dependency graph.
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
// Traverse reverse dependencies to estimate the impact of changing a file.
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
    fn create_test_workspace() -> tempfile::TempDir {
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
        assert!(clean(Path::new("../secret")).is_none());
        assert_eq!(clean(Path::new("a/../b")), Some("b".into()));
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
        };
        let paths = BTreeSet::from([
            "crates/gui/src/state.rs".into(),
            "src/state.rs".into(),
            "crates/core/src/model.rs".into(),
        ]);
        let packages = BTreeMap::from([("engine".into(), PathBuf::from("crates/core/src"))]);
        let quoted = Regex::new("x").unwrap();
        assert_eq!(
            resolve(
                &file,
                "use crate::state::State;",
                &paths,
                &quoted,
                &packages
            ),
            vec!["crates/gui/src/state.rs"]
        );
        assert_eq!(
            resolve(
                &file,
                "use engine::model::Model;",
                &paths,
                &quoted,
                &packages
            ),
            vec!["crates/core/src/model.rs"]
        );
        assert!(resolve(
            &file,
            "use unknown::state::State;",
            &paths,
            &quoted,
            &packages
        )
        .is_empty());
    }
}
