//! Import classification orchestrator producing ImportSummary, ImportEvidence, and unique graph Edges.
use crate::{
    metadata::RepoMetadata,
    model::{Edge, FileReport, ImportAstKind, ImportClassification, ImportEvidence, ImportSummary},
    resolve_js::resolve_js_import,
    resolve_python::{expand_python_targets, resolve_python_target},
    resolve_rust::{expand_use_tree, resolve_rust_mod, resolve_rust_use_segments, ResolvedTarget},
};
use std::collections::BTreeSet;

const MAX_EVIDENCE_ENTRIES: usize = 10_000;

fn sanitize_expression(raw: &str) -> String {
    let single_line: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    single_line.chars().take(240).collect()
}

fn record_target(
    file: &FileReport,
    line: usize,
    raw_expression: &str,
    resolved: ResolvedTarget,
    summary: &mut ImportSummary,
    evidence: &mut Vec<ImportEvidence>,
    edges: &mut BTreeSet<Edge>,
) {
    summary.expanded_targets += 1;
    match resolved.classification {
        ImportClassification::ResolvedInternal => {
            summary.resolved_internal += 1;
            if let Some(ref target) = resolved.target {
                edges.insert(Edge {
                    from: file.path.clone(),
                    to: target.clone(),
                });
            }
        }
        ImportClassification::ResolvedWorkspace => {
            summary.resolved_workspace += 1;
            if let Some(ref target) = resolved.target {
                edges.insert(Edge {
                    from: file.path.clone(),
                    to: target.clone(),
                });
            }
        }
        ImportClassification::DeclaredExternal => summary.declared_external += 1,
        ImportClassification::StandardLibrary => summary.standard_library += 1,
        ImportClassification::NonCodeAsset => summary.non_code_asset += 1,
        ImportClassification::DynamicOrUnsupported => summary.dynamic_or_unsupported += 1,
        ImportClassification::Ambiguous => summary.ambiguous += 1,
        ImportClassification::Unresolved => summary.unresolved += 1,
    }

    if evidence.len() < MAX_EVIDENCE_ENTRIES {
        evidence.push(ImportEvidence {
            source_file: file.path.clone(),
            line,
            raw_expression: sanitize_expression(raw_expression),
            language: file.language.clone(),
            classification: resolved.classification,
            resolved_target: resolved.target,
            candidate_targets: resolved.candidates,
            reason: resolved.reason,
            confidence: resolved.confidence.to_owned(),
        });
    }
}

pub(crate) fn classify_all_imports(
    files: &[FileReport],
    paths: &BTreeSet<String>,
    metadata: &RepoMetadata,
) -> (BTreeSet<Edge>, ImportSummary, Vec<ImportEvidence>) {
    let mut edges = BTreeSet::new();
    let mut summary = ImportSummary::default();
    let mut evidence = Vec::new();

    for file in files {
        for imp in &file.extracted_imports {
            summary.total_statements += 1;
            match &imp.kind {
                ImportAstKind::RustMod {
                    name,
                    path_attr,
                    is_inline,
                    cfg_gated,
                } => {
                    let res = resolve_rust_mod(
                        file,
                        name,
                        path_attr.as_deref(),
                        *is_inline,
                        *cfg_gated,
                        paths,
                    );
                    record_target(
                        file,
                        imp.line,
                        &imp.raw,
                        res,
                        &mut summary,
                        &mut evidence,
                        &mut edges,
                    );
                }
                ImportAstKind::RustUse {
                    cfg_gated,
                    in_inline_mod,
                } => {
                    let expanded = expand_use_tree(&imp.raw);
                    if expanded.is_empty() {
                        record_target(
                            file,
                            imp.line,
                            &imp.raw,
                            ResolvedTarget {
                                classification: ImportClassification::Unresolved,
                                target: None,
                                candidates: Vec::new(),
                                reason: "Could not parse Rust use statement".into(),
                                confidence: "low",
                            },
                            &mut summary,
                            &mut evidence,
                            &mut edges,
                        );
                    } else {
                        for segments in expanded {
                            let res = resolve_rust_use_segments(
                                file,
                                &segments,
                                *cfg_gated,
                                *in_inline_mod,
                                paths,
                                &metadata.cargo,
                            );
                            record_target(
                                file,
                                imp.line,
                                &imp.raw,
                                res,
                                &mut summary,
                                &mut evidence,
                                &mut edges,
                            );
                        }
                    }
                }
                ImportAstKind::JsImport { source, type_only }
                | ImportAstKind::JsReexport { source, type_only } => {
                    let mut res = resolve_js_import(file, source, false, paths, &metadata.js);
                    if *type_only {
                        res.reason = format!("{} (type-only)", res.reason);
                    }
                    record_target(
                        file,
                        imp.line,
                        &imp.raw,
                        res,
                        &mut summary,
                        &mut evidence,
                        &mut edges,
                    );
                }
                ImportAstKind::JsRequire { source } => {
                    let res = resolve_js_import(file, source, false, paths, &metadata.js);
                    record_target(
                        file,
                        imp.line,
                        &imp.raw,
                        res,
                        &mut summary,
                        &mut evidence,
                        &mut edges,
                    );
                }
                ImportAstKind::JsDynamicImport { static_source } => {
                    let res = match static_source {
                        Some(src) => resolve_js_import(file, src, true, paths, &metadata.js),
                        None => resolve_js_import(file, "", true, paths, &metadata.js),
                    };
                    record_target(
                        file,
                        imp.line,
                        &imp.raw,
                        res,
                        &mut summary,
                        &mut evidence,
                        &mut edges,
                    );
                }
                ImportAstKind::PythonImport | ImportAstKind::PythonImportFrom => {
                    let targets = expand_python_targets(&imp.raw);
                    if targets.is_empty() {
                        record_target(
                            file,
                            imp.line,
                            &imp.raw,
                            ResolvedTarget {
                                classification: ImportClassification::Unresolved,
                                target: None,
                                candidates: Vec::new(),
                                reason: "Could not parse Python import statement".into(),
                                confidence: "low",
                            },
                            &mut summary,
                            &mut evidence,
                            &mut edges,
                        );
                    } else {
                        for (dots, module, imported_names) in targets {
                            let res = resolve_python_target(
                                file,
                                dots,
                                &module,
                                &imported_names,
                                paths,
                                &metadata.python,
                            );
                            record_target(
                                file,
                                imp.line,
                                &imp.raw,
                                res,
                                &mut summary,
                                &mut evidence,
                                &mut edges,
                            );
                        }
                    }
                }
            }
        }
    }

    summary.unique_edges = edges.len();
    (edges, summary, evidence)
}
