//! Tree-sitter AST traversal for symbol, branch, and import extraction.
use crate::model::{ExtractedImport, FileReport, ImportAstKind, Symbol};
use tree_sitter::Node;

const MAX_AST_DEPTH: usize = 512;

fn unquote_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('`') && trimmed.ends_with('`')))
    {
        Some(trimmed[1..trimmed.len() - 1].to_owned())
    } else {
        None
    }
}

fn has_preceding_cfg_attr(node: Node<'_>, src: &[u8]) -> bool {
    let mut prev = node.prev_named_sibling();
    while let Some(sib) = prev {
        if sib.kind() != "attribute_item" {
            break;
        }
        if let Ok(txt) = sib.utf8_text(src) {
            if txt.contains("cfg(") {
                return true;
            }
        }
        prev = sib.prev_named_sibling();
    }
    false
}

fn preceding_path_attr(node: Node<'_>, src: &[u8]) -> Option<String> {
    let mut prev = node.prev_named_sibling();
    while let Some(sib) = prev {
        if sib.kind() != "attribute_item" {
            break;
        }
        if let Ok(txt) = sib.utf8_text(src) {
            let t = txt.trim();
            if let Some(inner) = t.strip_prefix("#[").and_then(|s| s.strip_suffix(']')) {
                if let Some(rhs) = inner.trim().strip_prefix("path") {
                    if let Some(val) = rhs.trim().strip_prefix('=') {
                        if let Some(unquoted) = unquote_string(val) {
                            return Some(unquoted);
                        }
                    }
                }
            }
        }
        prev = sib.prev_named_sibling();
    }
    None
}

fn extract_call_import(node: Node<'_>, src: &[u8]) -> Option<ExtractedImport> {
    let func = node.child_by_field_name("function")?;
    let func_text = func.utf8_text(src).ok()?.trim();
    let args = node.child_by_field_name("arguments")?;
    let mut cursor = args.walk();
    let first_arg = args.named_children(&mut cursor).next();
    let raw = node.utf8_text(src).ok()?.chars().take(4096).collect();
    let line = node.start_position().row + 1;

    if func_text == "require" {
        if let Some(arg) = first_arg {
            if arg.kind() == "string" {
                if let Ok(txt) = arg.utf8_text(src) {
                    if let Some(source) = unquote_string(txt) {
                        return Some(ExtractedImport {
                            line,
                            raw,
                            kind: ImportAstKind::JsRequire { source },
                        });
                    }
                }
            } else {
                return Some(ExtractedImport {
                    line,
                    raw,
                    kind: ImportAstKind::JsDynamicImport {
                        static_source: None,
                    },
                });
            }
        }
    } else if func.kind() == "import" {
        let static_source = first_arg.and_then(|arg| {
            if arg.kind() == "string" {
                arg.utf8_text(src).ok().and_then(unquote_string)
            } else {
                None
            }
        });
        return Some(ExtractedImport {
            line,
            raw,
            kind: ImportAstKind::JsDynamicImport { static_source },
        });
    }
    None
}

/// Walk named AST nodes with a depth limit; collect symbols, branch counts, and structured imports.
pub(crate) fn inspect_node(
    node: Node<'_>,
    src: &[u8],
    language: &str,
    report: &mut FileReport,
    depth: usize,
) {
    inspect_node_inner(node, src, language, report, depth, false);
}

fn inspect_node_inner(
    node: Node<'_>,
    src: &[u8],
    language: &str,
    report: &mut FileReport,
    depth: usize,
    in_inline_mod: bool,
) {
    if depth > MAX_AST_DEPTH {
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

    let line = node.start_position().row + 1;
    match (language, kind) {
        ("Rust", "use_declaration") => {
            if let Ok(text) = node.utf8_text(src) {
                let raw: String = text.chars().take(4096).collect();
                let cfg_gated = has_preceding_cfg_attr(node, src);
                report.imports.push(raw.clone());
                report.extracted_imports.push(ExtractedImport {
                    line,
                    raw,
                    kind: ImportAstKind::RustUse {
                        cfg_gated,
                        in_inline_mod,
                    },
                });
            }
        }
        ("Rust", "mod_item") => {
            if let Ok(text) = node.utf8_text(src) {
                let name = node
                    .child_by_field_name("name")
                    .and_then(|n| n.utf8_text(src).ok())
                    .unwrap_or("")
                    .to_owned();
                let is_inline = node.child_by_field_name("body").is_some();
                let path_attr = preceding_path_attr(node, src);
                let cfg_gated = has_preceding_cfg_attr(node, src);
                let raw: String = text.chars().take(4096).collect();
                report.imports.push(raw.clone());
                report.extracted_imports.push(ExtractedImport {
                    line,
                    raw,
                    kind: ImportAstKind::RustMod {
                        name,
                        path_attr,
                        is_inline,
                        cfg_gated,
                    },
                });
            }
        }
        ("JavaScript" | "TypeScript", "import_statement") => {
            if let Ok(text) = node.utf8_text(src) {
                let raw: String = text.chars().take(4096).collect();
                let type_only = raw.trim_start().starts_with("import type ");
                if let Some(source_node) = node.child_by_field_name("source") {
                    if let Ok(src_txt) = source_node.utf8_text(src) {
                        if let Some(source) = unquote_string(src_txt) {
                            report.imports.push(raw.clone());
                            report.extracted_imports.push(ExtractedImport {
                                line,
                                raw,
                                kind: ImportAstKind::JsImport { source, type_only },
                            });
                        }
                    }
                }
            }
        }
        ("JavaScript" | "TypeScript", "export_statement") => {
            // Only collect export statements that actually re-export from another module.
            if let Some(source_node) = node.child_by_field_name("source") {
                if let (Ok(text), Ok(src_txt)) = (node.utf8_text(src), source_node.utf8_text(src)) {
                    if let Some(source) = unquote_string(src_txt) {
                        let raw: String = text.chars().take(4096).collect();
                        let type_only = raw.trim_start().starts_with("export type ");
                        report.imports.push(raw.clone());
                        report.extracted_imports.push(ExtractedImport {
                            line,
                            raw,
                            kind: ImportAstKind::JsReexport { source, type_only },
                        });
                    }
                }
            }
        }
        ("JavaScript" | "TypeScript", "call_expression") => {
            if let Some(extracted) = extract_call_import(node, src) {
                report.imports.push(extracted.raw.clone());
                report.extracted_imports.push(extracted);
            }
        }
        ("Python", "import_statement") => {
            if let Ok(text) = node.utf8_text(src) {
                let raw: String = text.chars().take(4096).collect();
                report.imports.push(raw.clone());
                report.extracted_imports.push(ExtractedImport {
                    line,
                    raw,
                    kind: ImportAstKind::PythonImport,
                });
            }
        }
        ("Python", "import_from_statement") => {
            if let Ok(text) = node.utf8_text(src) {
                let raw: String = text.chars().take(4096).collect();
                report.imports.push(raw.clone());
                report.extracted_imports.push(ExtractedImport {
                    line,
                    raw,
                    kind: ImportAstKind::PythonImportFrom,
                });
            }
        }
        _ => {}
    }

    let child_in_inline_mod = in_inline_mod
        || (language == "Rust" && kind == "mod_item" && node.child_by_field_name("body").is_some());
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        inspect_node_inner(child, src, language, report, depth + 1, child_in_inline_mod);
    }
}
