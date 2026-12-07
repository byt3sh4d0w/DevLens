//! Python import classification and src-layout/relative resolution.
use crate::{
    metadata::{clean_rel, normalize_python_pkg, PythonMetadata},
    model::{FileReport, ImportClassification},
    resolve_rust::ResolvedTarget,
};
use std::{collections::BTreeSet, path::Path};

const PYTHON_STDLIB: &[&str] = &[
    "abc",
    "argparse",
    "array",
    "ast",
    "asyncio",
    "base64",
    "binascii",
    "bisect",
    "builtins",
    "calendar",
    "cmath",
    "collections",
    "concurrent",
    "configparser",
    "contextlib",
    "copy",
    "csv",
    "ctypes",
    "dataclasses",
    "datetime",
    "decimal",
    "difflib",
    "dis",
    "email",
    "enum",
    "errno",
    "faulthandler",
    "fileinput",
    "fnmatch",
    "fractions",
    "functools",
    "gc",
    "getopt",
    "getpass",
    "glob",
    "gzip",
    "hashlib",
    "heapq",
    "hmac",
    "html",
    "http",
    "imaplib",
    "importlib",
    "inspect",
    "io",
    "ipaddress",
    "itertools",
    "json",
    "keyword",
    "linecache",
    "locale",
    "logging",
    "lzma",
    "math",
    "mimetypes",
    "mmap",
    "multiprocessing",
    "numbers",
    "operator",
    "os",
    "pathlib",
    "pickle",
    "pkgutil",
    "platform",
    "plistlib",
    "pprint",
    "profile",
    "queue",
    "random",
    "re",
    "readline",
    "reprlib",
    "resource",
    "secrets",
    "select",
    "selectors",
    "shelve",
    "shlex",
    "shutil",
    "signal",
    "site",
    "smtplib",
    "socket",
    "socketserver",
    "sqlite3",
    "ssl",
    "stat",
    "statistics",
    "string",
    "struct",
    "subprocess",
    "sys",
    "sysconfig",
    "tarfile",
    "tempfile",
    "textwrap",
    "threading",
    "time",
    "timeit",
    "tkinter",
    "token",
    "tokenize",
    "tomllib",
    "traceback",
    "tracemalloc",
    "types",
    "typing",
    "unicodedata",
    "unittest",
    "urllib",
    "uuid",
    "venv",
    "warnings",
    "wave",
    "weakref",
    "webbrowser",
    "xml",
    "xmlrpc",
    "zipfile",
    "zipimport",
    "zlib",
    "zoneinfo",
];

fn try_python_module_at_base(
    base: &Path,
    module_parts: &[&str],
    paths: &BTreeSet<String>,
    self_path: &str,
) -> Option<String> {
    let mut path = base.to_path_buf();
    for part in module_parts {
        if !part.is_empty() {
            path.push(part);
        }
    }
    let py = path.with_extension("py");
    let init = path.join("__init__.py");
    for candidate in [py, init] {
        if let Some(rel) = clean_rel(&candidate) {
            if paths.contains(&rel) && rel != self_path {
                return Some(rel);
            }
        }
    }
    None
}

pub(crate) fn expand_python_targets(raw: &str) -> Vec<(usize, String, Vec<String>)> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("from ") {
        let mut parts = rest.splitn(2, " import ");
        let module = parts.next().unwrap_or("").trim();
        let imported_part = parts.next().unwrap_or("").trim();
        let dots = module.chars().take_while(|c| *c == '.').count();
        let mod_name = module.trim_start_matches('.');
        let names: Vec<String> = imported_part
            .trim_start_matches('(')
            .trim_end_matches(')')
            .split(',')
            .filter_map(|item| {
                let n = item.split_whitespace().next().unwrap_or("").trim();
                if n.is_empty() || n == "*" {
                    None
                } else {
                    Some(n.to_owned())
                }
            })
            .collect();
        return vec![(dots, mod_name.to_owned(), names)];
    }
    if let Some(rest) = trimmed.strip_prefix("import ") {
        return rest
            .split(',')
            .filter_map(|item| {
                let name = item.split_whitespace().next().unwrap_or("").trim();
                if name.is_empty() {
                    None
                } else {
                    Some((0, name.to_owned(), Vec::new()))
                }
            })
            .collect();
    }
    Vec::new()
}

pub(crate) fn resolve_python_target(
    file: &FileReport,
    dots: usize,
    module: &str,
    imported_names: &[String],
    paths: &BTreeSet<String>,
    py: &PythonMetadata,
) -> ResolvedTarget {
    let parent = Path::new(&file.path).parent().unwrap_or(Path::new(""));
    let parts: Vec<&str> = module.split('.').filter(|s| !s.is_empty()).collect();

    if dots > 0 {
        let mut base = parent.to_path_buf();
        for _ in 1..dots {
            if !base.pop() {
                return ResolvedTarget {
                    classification: ImportClassification::Unresolved,
                    target: None,
                    candidates: Vec::new(),
                    reason: "Relative Python import escapes repository root".into(),
                    confidence: "high",
                };
            }
        }
        for name in imported_names {
            let mut sub_parts = parts.clone();
            sub_parts.push(name.as_str());
            if let Some(hit) = try_python_module_at_base(&base, &sub_parts, paths, &file.path) {
                return ResolvedTarget {
                    classification: ImportClassification::ResolvedInternal,
                    target: Some(hit),
                    candidates: Vec::new(),
                    reason: "Resolved relative Python submodule import".into(),
                    confidence: "high",
                };
            }
        }
        if let Some(hit) = try_python_module_at_base(&base, &parts, paths, &file.path) {
            return ResolvedTarget {
                classification: ImportClassification::ResolvedInternal,
                target: Some(hit),
                candidates: Vec::new(),
                reason: "Resolved relative Python import".into(),
                confidence: "high",
            };
        }
        return ResolvedTarget {
            classification: ImportClassification::Unresolved,
            target: None,
            candidates: Vec::new(),
            reason: format!(
                "Missing relative Python module `{}`",
                ".".repeat(dots) + module
            ),
            confidence: "high",
        };
    }

    if parts.is_empty() {
        return ResolvedTarget {
            classification: ImportClassification::Unresolved,
            target: None,
            candidates: Vec::new(),
            reason: "Empty Python import target".into(),
            confidence: "low",
        };
    }

    // 1. Check local source roots first (handles local package shadowing of stdlib/external).
    let mut local_hits = Vec::new();
    for root in &py.source_roots {
        if let Some(hit) = try_python_module_at_base(root, &parts, paths, &file.path) {
            if !local_hits.contains(&hit) {
                local_hits.push(hit);
            }
        }
    }
    if local_hits.len() == 1 {
        return ResolvedTarget {
            classification: ImportClassification::ResolvedInternal,
            target: Some(local_hits.remove(0)),
            candidates: Vec::new(),
            reason: "Resolved local Python module".into(),
            confidence: "high",
        };
    }
    if local_hits.len() > 1 {
        return ResolvedTarget {
            classification: ImportClassification::Ambiguous,
            target: None,
            candidates: local_hits,
            reason: format!("Multiple local Python modules match `{module}`"),
            confidence: "low",
        };
    }

    // 2. Check Python standard library.
    let top = parts[0];
    if PYTHON_STDLIB.contains(&top) {
        return ResolvedTarget {
            classification: ImportClassification::StandardLibrary,
            target: Some(top.to_owned()),
            candidates: Vec::new(),
            reason: format!("Python standard library `{top}`"),
            confidence: "high",
        };
    }

    // 3. Check declared external packages in pyproject.toml / requirements*.txt.
    if py.declared_packages.contains(&normalize_python_pkg(top)) {
        return ResolvedTarget {
            classification: ImportClassification::DeclaredExternal,
            target: Some(top.to_owned()),
            candidates: Vec::new(),
            reason: format!("Declared Python dependency `{top}`"),
            confidence: "high",
        };
    }

    ResolvedTarget {
        classification: ImportClassification::Unresolved,
        target: None,
        candidates: Vec::new(),
        reason: format!("Undeclared package or unresolved Python module `{module}`"),
        confidence: "medium",
    }
}
