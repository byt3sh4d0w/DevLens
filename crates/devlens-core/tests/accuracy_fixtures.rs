use devlens_core::{analyze, Edge, ImportClassification};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

fn create_fixture_workspace() -> tempfile::TempDir {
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
            .prefix("devlens-fixture-")
            .tempdir_in(&base)
        {
            Ok(dir) => return dir,
            Err(err) => last_err = Some(err),
        }
    }
    panic!("Cannot create writable fixture workspace: {last_err:?}");
}

fn write_file(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(p, content).unwrap();
}

fn edge_metrics(actual: &[Edge], expected: &[(&str, &str)]) -> (usize, usize, usize, f64, f64) {
    let actual_set: BTreeSet<(String, String)> = actual
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let expected_set: BTreeSet<(String, String)> = expected
        .iter()
        .map(|(f, t)| ((*f).to_owned(), (*t).to_owned()))
        .collect();
    let tp = actual_set.intersection(&expected_set).count();
    let fp = actual_set.difference(&expected_set).count();
    let fn_ = expected_set.difference(&actual_set).count();
    let precision = if tp + fp == 0 {
        1.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_ == 0 {
        1.0
    } else {
        tp as f64 / (tp + fn_) as f64
    };
    (tp, fp, fn_, precision, recall)
}

#[test]
fn rust_controlled_fixture_precision_and_recall() {
    let ws = create_fixture_workspace();
    let root = ws.path();

    write_file(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/app\", \"crates/core\", \"crates/dup1\", \"crates/dup2\"]\nresolver = \"2\"\n",
    );
    write_file(
        root,
        "crates/core/Cargo.toml",
        "[package]\nname = \"my-core\"\nversion = \"0.1.0\"\n",
    );
    write_file(
        root,
        "crates/core/src/lib.rs",
        "pub mod util;\npub mod nested;\n",
    );
    write_file(root, "crates/core/src/util.rs", "pub fn id() {}\n");
    write_file(
        root,
        "crates/core/src/nested/mod.rs",
        "pub mod deep;\nuse super::util::id;\n",
    );
    write_file(
        root,
        "crates/core/src/nested/deep.rs",
        "use super::super::util::id as core_id;\n",
    );

    write_file(
        root,
        "crates/dup1/Cargo.toml",
        "[package]\nname = \"shared_dup\"\nversion = \"0.1.0\"\n",
    );
    write_file(root, "crates/dup1/src/lib.rs", "pub fn one() {}\n");
    write_file(
        root,
        "crates/dup2/Cargo.toml",
        "[package]\nname = \"shared_dup\"\nversion = \"0.1.0\"\n",
    );
    write_file(root, "crates/dup2/src/lib.rs", "pub fn two() {}\n");

    write_file(
        root,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nmy_core = { package = \"my-core\", path = \"../core\" }\nserde = \"1\"\n",
    );
    write_file(
        root,
        "crates/app/src/main.rs",
        r#"
mod util;
#[path = "custom_alt.rs"]
mod alt;
mod inline_mod { pub fn x() {} }
use std::collections::{BTreeMap, HashSet};
use core::fmt::Debug;
use serde::Serialize;
use my_core::{util::id, nested::deep};
use crate::util::helper;
use shared_dup::one;
use undeclared_crate::missing;
#[cfg(unix)]
use unix_only_crate::something;
"#,
    );
    write_file(root, "crates/app/src/util.rs", "pub fn helper() {}\n");
    write_file(root, "crates/app/src/custom_alt.rs", "pub fn alt_fn() {}\n");

    let report = analyze(root).unwrap();
    let expected = [
        ("crates/core/src/lib.rs", "crates/core/src/util.rs"),
        ("crates/core/src/lib.rs", "crates/core/src/nested/mod.rs"),
        (
            "crates/core/src/nested/mod.rs",
            "crates/core/src/nested/deep.rs",
        ),
        ("crates/core/src/nested/mod.rs", "crates/core/src/util.rs"),
        ("crates/core/src/nested/deep.rs", "crates/core/src/util.rs"),
        ("crates/app/src/main.rs", "crates/app/src/util.rs"),
        ("crates/app/src/main.rs", "crates/app/src/custom_alt.rs"),
        ("crates/app/src/main.rs", "crates/core/src/util.rs"),
        ("crates/app/src/main.rs", "crates/core/src/nested/deep.rs"),
    ];

    let (tp, fp, fn_, precision, recall) = edge_metrics(&report.edges, &expected);
    println!(
        "[Rust Fixture] TP={tp} FP={fp} FN={fn_} Precision={precision:.3} Recall={recall:.3} Summary={:?}",
        report.import_summary
    );
    assert_eq!(fp, 0, "Unexpected false edges: {:?}", report.edges);
    assert_eq!(fn_, 0, "Missing expected edges: {:?}", report.edges);
    assert!(report.import_summary.standard_library >= 3);
    assert_eq!(report.import_summary.declared_external, 1);
    assert_eq!(report.import_summary.ambiguous, 1);
    assert_eq!(report.import_summary.unresolved, 2);
}

#[test]
fn js_ts_controlled_fixture_precision_and_recall() {
    let ws = create_fixture_workspace();
    let root = ws.path();

    write_file(
        root,
        "package.json",
        r#"{"name":"web","dependencies":{"react":"^18.0.0","@acme/ui":"^1.0.0"}}"#,
    );
    write_file(
        root,
        "tsconfig.json",
        r#"{
  // JSONC comment
  "compilerOptions": {
    "baseUrl": ".",
    "paths": {
      "@/*": ["src/*"]
    },
  }
}"#,
    );
    write_file(
        root,
        "src/index.ts",
        r#"
import React from 'react';
import { Button } from '@acme/ui/button';
import type { User } from '@/types';
import { helper } from './utils';
import './styles.css';
import data from './data.json';
import { missing } from './does_not_exist';
const lazy = import('./lazy');
const dyn = import(someVar);
export const palette = ['#39cda3', '#a78bfa'];
export { helper } from './utils';
"#,
    );
    write_file(root, "src/types.ts", "export type User = { id: string };\n");
    write_file(root, "src/utils/index.ts", "export const helper = 1;\n");
    write_file(root, "src/lazy.ts", "export const x = 2;\n");

    let report = analyze(root).unwrap();
    let expected = [
        ("src/index.ts", "src/types.ts"),
        ("src/index.ts", "src/utils/index.ts"),
        ("src/index.ts", "src/lazy.ts"),
    ];
    let (tp, fp, fn_, precision, recall) = edge_metrics(&report.edges, &expected);
    println!(
        "[JS/TS Fixture] TP={tp} FP={fp} FN={fn_} Precision={precision:.3} Recall={recall:.3} Summary={:?}",
        report.import_summary
    );
    assert_eq!(fp, 0);
    assert_eq!(fn_, 0);
    assert_eq!(report.import_summary.declared_external, 2);
    assert_eq!(report.import_summary.non_code_asset, 2);
    assert_eq!(report.import_summary.dynamic_or_unsupported, 1);
    assert_eq!(report.import_summary.unresolved, 1);
}

#[test]
fn python_controlled_fixture_precision_and_recall() {
    let ws = create_fixture_workspace();
    let root = ws.path();

    write_file(
        root,
        "pyproject.toml",
        "[project]\nname = \"pyapp\"\ndependencies = [\"requests>=2.31\", \"scikit-learn\"]\n",
    );
    write_file(root, "requirements.txt", "pydantic==2.0\n");
    write_file(root, "src/mypkg/__init__.py", "from .core import run\n");
    write_file(
        root,
        "src/mypkg/core.py",
        r#"
import os, json as js
import requests
import pydantic
from mypkg.sub import helper
from .sub.helper import help_fn
from ..mypkg import utils
import missing_pkg
"#,
    );
    write_file(root, "src/mypkg/utils.py", "VAL = 1\n");
    write_file(root, "src/mypkg/sub/__init__.py", "");
    write_file(
        root,
        "src/mypkg/sub/helper.py",
        "from ..utils import VAL\ndef help_fn(): return VAL\n",
    );

    let report = analyze(root).unwrap();
    let expected = [
        ("src/mypkg/__init__.py", "src/mypkg/core.py"),
        ("src/mypkg/core.py", "src/mypkg/sub/__init__.py"),
        ("src/mypkg/core.py", "src/mypkg/sub/helper.py"),
        ("src/mypkg/core.py", "src/mypkg/utils.py"),
        ("src/mypkg/sub/helper.py", "src/mypkg/utils.py"),
    ];
    let (tp, fp, fn_, precision, recall) = edge_metrics(&report.edges, &expected);
    println!(
        "[Python Fixture] TP={tp} FP={fp} FN={fn_} Precision={precision:.3} Recall={recall:.3} Summary={:?}",
        report.import_summary
    );
    assert_eq!(fp, 0);
    assert_eq!(fn_, 0);
    assert_eq!(report.import_summary.standard_library, 2);
    assert_eq!(report.import_summary.declared_external, 2);
    assert_eq!(report.import_summary.unresolved, 1);
}

#[test]
fn security_context_and_redaction_fixture() {
    let ws = create_fixture_workspace();
    let root = ws.path();

    write_file(
        root,
        "src/app.py",
        r#"
# password = "comment_secret_123456"
api_key = "real_secret_value_987654321"
def evaluate(x):
    return x + 1
def execute(cmd):
    return cmd
def danger(u):
    return eval(u)
"#,
    );
    write_file(
        root,
        "tests/test_auth.py",
        "password = 'test_fixture_secret_12345'\n",
    );
    write_file(
        root,
        "examples/demo.py",
        "token = 'example_token_value_12345'\n",
    );

    let report = analyze(root).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains("real_secret_value_987654321"));
    assert!(!serialized.contains("test_fixture_secret_12345"));

    let exec_findings: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule == "dynamic-execution")
        .collect();
    assert_eq!(
        exec_findings.len(),
        1,
        "Only actual eval(u) call should match, not evaluate/execute"
    );
    assert_eq!(exec_findings[0].context, "executable_code");
    assert_eq!(exec_findings[0].confidence, "high");

    let app_secret = report
        .findings
        .iter()
        .find(|f| f.path == "src/app.py" && f.rule == "possible-hardcoded-secret" && f.line == 3)
        .unwrap();
    assert_eq!(app_secret.context, "executable_code");
    assert_eq!(app_secret.confidence, "high");

    let comment_secret = report
        .findings
        .iter()
        .find(|f| f.path == "src/app.py" && f.rule == "possible-hardcoded-secret" && f.line == 2)
        .unwrap();
    assert_eq!(comment_secret.context, "comment");
    assert_eq!(comment_secret.confidence, "low");

    let test_secret = report
        .findings
        .iter()
        .find(|f| f.path == "tests/test_auth.py")
        .unwrap();
    assert_eq!(test_secret.context, "test_fixture");
    assert_eq!(test_secret.confidence, "low");
}

#[test]
fn self_analysis_benchmark_on_devlens() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let started = Instant::now();
    let report = analyze(&repo_root).unwrap();
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[Self-Analysis DevLens] elapsed={elapsed_ms:.1}ms files={} edges={} unresolved={} external_or_builtin={} non_file={} summary={:?}",
        report.files.len(),
        report.edges.len(),
        report.unresolved_imports,
        report.external_or_builtin_imports,
        report.non_file_imports,
        report.import_summary
    );
    assert_eq!(
        report.import_summary.unresolved,
        0,
        "Unexpected unresolved imports: {:?}",
        report
            .import_evidence
            .iter()
            .filter(|e| e.classification == ImportClassification::Unresolved)
            .collect::<Vec<_>>()
    );
    assert!(report.import_summary.unique_edges >= 13);
}
