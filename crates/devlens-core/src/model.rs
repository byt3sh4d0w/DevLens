//! Typed data structures for DevLens static analysis reports and import evidence.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub confidence: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ImportClassification {
    ResolvedInternal,
    ResolvedWorkspace,
    DeclaredExternal,
    StandardLibrary,
    NonCodeAsset,
    DynamicOrUnsupported,
    Ambiguous,
    Unresolved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportEvidence {
    pub source_file: String,
    pub line: usize,
    pub raw_expression: String,
    pub language: String,
    pub classification: ImportClassification,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_target: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidate_targets: Vec<String>,
    pub reason: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportSummary {
    pub total_statements: usize,
    pub expanded_targets: usize,
    pub resolved_internal: usize,
    pub resolved_workspace: usize,
    pub declared_external: usize,
    pub standard_library: usize,
    pub non_code_asset: usize,
    pub dynamic_or_unsupported: usize,
    pub ambiguous: usize,
    pub unresolved: usize,
    pub unique_edges: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportAstKind {
    RustUse {
        cfg_gated: bool,
        in_inline_mod: bool,
    },
    RustMod {
        name: String,
        path_attr: Option<String>,
        is_inline: bool,
        cfg_gated: bool,
    },
    JsImport {
        source: String,
        type_only: bool,
    },
    JsReexport {
        source: String,
        type_only: bool,
    },
    JsRequire {
        source: String,
    },
    JsDynamicImport {
        static_source: Option<String>,
    },
    PythonImport,
    PythonImportFrom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExtractedImport {
    pub line: usize,
    pub raw: String,
    pub kind: ImportAstKind,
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
    #[serde(skip)]
    pub(crate) extracted_imports: Vec<ExtractedImport>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnalysisTimings {
    pub manifest_ms: u64,
    pub ast_parse_ms: u64,
    pub security_ms: u64,
    pub import_resolve_ms: u64,
    pub graph_ms: u64,
    pub total_ms: u64,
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
    #[serde(default)]
    pub import_summary: ImportSummary,
    #[serde(default)]
    pub import_evidence: Vec<ImportEvidence>,
    #[serde(default)]
    pub timings: AnalysisTimings,
}
