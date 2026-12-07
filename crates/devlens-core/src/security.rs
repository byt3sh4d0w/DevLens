//! Context-aware security pattern detection using Tree-sitter AST structure.
use crate::model::Finding;
use regex::Regex;
use std::collections::BTreeSet;
use tree_sitter::Node;

const MAX_FINDINGS: usize = 2000;

fn path_category(path: &str) -> Option<(&'static str, &'static str)> {
    let lower = path.to_ascii_lowercase();
    if lower.contains("/tests/")
        || lower.starts_with("tests/")
        || lower.contains("/__tests__/")
        || lower.ends_with(".test.ts")
        || lower.ends_with(".test.tsx")
        || lower.ends_with(".test.js")
        || lower.ends_with(".test.mjs")
        || lower.ends_with(".spec.ts")
        || lower.ends_with(".spec.js")
        || lower.ends_with("_test.rs")
        || lower.ends_with("_test.py")
    {
        return Some(("test_fixture", "low"));
    }
    if lower.contains("/examples/") || lower.starts_with("examples/") {
        return Some(("example_file", "low"));
    }
    if lower.contains("/generated/")
        || lower.starts_with("generated/")
        || lower.contains(".generated.")
    {
        return Some(("generated_file", "low"));
    }
    None
}

#[derive(Default)]
struct AstSecurityContext {
    comment_lines: BTreeSet<usize>,
    docstring_lines: BTreeSet<usize>,
    string_lines: BTreeSet<usize>,
    dynamic_exec_call_lines: BTreeSet<usize>,
    has_test_attr_lines: BTreeSet<usize>,
}

fn mark_span(set: &mut BTreeSet<usize>, node: Node<'_>) {
    let start = node.start_position().row + 1;
    let end = node.end_position().row + 1;
    for line in start..=end {
        set.insert(line);
    }
}

fn collect_ast_context(
    node: Node<'_>,
    src: &[u8],
    language: &str,
    ctx: &mut AstSecurityContext,
    depth: usize,
) {
    if depth > 512 {
        return;
    }
    let kind = node.kind();
    if kind.contains("comment") {
        mark_span(&mut ctx.comment_lines, node);
    } else if matches!(
        kind,
        "string" | "string_literal" | "raw_string_literal" | "template_string"
    ) {
        if language == "Python"
            && node
                .parent()
                .is_some_and(|p| p.kind() == "expression_statement")
        {
            mark_span(&mut ctx.docstring_lines, node);
        } else {
            mark_span(&mut ctx.string_lines, node);
        }
    }

    if language == "Rust" && kind == "attribute_item" {
        if let Ok(txt) = node.utf8_text(src) {
            if txt.contains("test") {
                if let Some(next) = node.next_named_sibling() {
                    mark_span(&mut ctx.has_test_attr_lines, next);
                }
            }
        }
    }

    if matches!(kind, "call_expression" | "call") {
        if let Some(func) = node.child_by_field_name("function") {
            if let Ok(callee) = func.utf8_text(src) {
                let leaf = callee.trim().rsplit(['.', ':']).next().unwrap_or("").trim();
                if matches!(leaf, "eval" | "exec") {
                    ctx.dynamic_exec_call_lines
                        .insert(node.start_position().row + 1);
                }
            }
        }
    }

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_ast_context(child, src, language, ctx, depth + 1);
    }
}

pub(crate) fn scan_security_findings(
    path: &str,
    language: &str,
    src: &str,
    root_node: Node<'_>,
    secret_re: &Regex,
    findings: &mut Vec<Finding>,
) {
    let mut ctx = AstSecurityContext::default();
    collect_ast_context(root_node, src.as_bytes(), language, &mut ctx, 0);
    let file_ctx = path_category(path);

    for (idx, line) in src.lines().enumerate() {
        if findings.len() >= MAX_FINDINGS {
            break;
        }
        let line_no = idx + 1;
        let is_test_fn = ctx.has_test_attr_lines.contains(&line_no);

        if secret_re.is_match(line) {
            let (context, confidence) = if let Some((f_ctx, f_conf)) = file_ctx {
                (f_ctx, f_conf)
            } else if is_test_fn {
                ("test_fixture", "low")
            } else if ctx.comment_lines.contains(&line_no) {
                ("comment", "low")
            } else if ctx.docstring_lines.contains(&line_no) {
                ("docstring", "low")
            } else if ctx.string_lines.contains(&line_no) {
                // Note: secret regex matches `key = "literal"`, so the RHS literal is on this line;
                // treat as executable_code unless the whole line is inside a comment/docstring/test.
                ("executable_code", "high")
            } else {
                ("executable_code", "high")
            };

            findings.push(Finding {
                path: path.to_owned(),
                line: line_no,
                rule: "possible-hardcoded-secret".into(),
                severity: "review".into(),
                message: format!(
                    "Possible hardcoded credential ({context}); value redacted. Verify manually."
                ),
                context: context.to_owned(),
                confidence: confidence.to_owned(),
            });
        }

        if ctx.dynamic_exec_call_lines.contains(&line_no) && findings.len() < MAX_FINDINGS {
            let (context, confidence) = if let Some((f_ctx, _)) = file_ctx {
                (f_ctx, "medium")
            } else if is_test_fn {
                ("test_fixture", "medium")
            } else {
                ("executable_code", "high")
            };
            findings.push(Finding {
                path: path.to_owned(),
                line: line_no,
                rule: "dynamic-execution".into(),
                severity: "review".into(),
                message: format!(
                    "Dynamic execution call ({context}); review input trust and context."
                ),
                context: context.to_owned(),
                confidence: confidence.to_owned(),
            });
        }
    }
}
