//! Cursor walk with an explicit stack: deep expressions never recurse on the Rust stack.
use super::{CodeRange, FunctionCount, rules};
use squeal_keys::text_hash::line_hash;
use std::collections::HashMap;
use tree_sitter::Node;

fn range(n: Node) -> CodeRange {
    let a = n.start_position();
    let b = n.end_position();
    CodeRange {
        start_line: a.row as i64 + 1,
        start_column: (a.column / 2) as i64 + 1,
        end_line: b.row as i64 + 1,
        end_column: (b.column / 2) as i64 + 1,
    }
}
#[derive(Default, Copy, Clone)]
struct Frame {
    kind: &'static str,
    function: Option<usize>,
    depth: usize,
    in_error: bool,
}

pub(super) fn count(
    root: Node,
    source: &[u16],
    python: bool,
) -> (Vec<FunctionCount>, Vec<CodeRange>) {
    let mut functions: Vec<FunctionCount> = Vec::new();
    let mut errors = Vec::new();
    let mut names = Vec::new();
    let mut seen = HashMap::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut cursor = root.walk();
    loop {
        let n = cursor.node();
        let kind = n.kind();
        let parent = stack.last().copied().unwrap_or_default();
        names.truncate(parent.depth);
        let mut frame = Frame { kind, ..parent };
        if !parent.in_error
            && (n.is_missing() || n.is_error() && (python || !rules::export_gap(n, source)))
        {
            errors.push(range(n));
            frame.in_error = n.is_error();
        }
        let (function, class, own) = if python {
            (
                kind == "function_definition",
                kind == "class_definition",
                matches!(kind, "class_definition" | "decorator")
                    || parent.kind == "function_definition" && cursor.field_name() != Some("body"),
            )
        } else {
            (
                matches!(
                    kind,
                    "function_declaration"
                        | "generator_function_declaration"
                        | "function_expression"
                        | "generator_function"
                        | "arrow_function"
                        | "method_definition"
                ),
                matches!(
                    kind,
                    "class_declaration" | "abstract_class_declaration" | "class"
                ),
                kind == "class_static_block"
                    || parent.kind == "public_field_definition"
                        && cursor.field_name() == Some("value"),
            )
        };
        if own {
            frame.function = None;
        }
        if let Some(index) = frame.function
            && let Some(key) = if python {
                rules::python(n, parent.kind, source)
            } else {
                rules::javascript(n, parent.kind)
            }
        {
            let f = &mut functions[index];
            f.complexity += 1;
            let count = f
                .decisions
                .get(key)
                .and_then(|v| v.as_i64())
                .unwrap_or_default();
            f.decisions.insert(key, count + 1);
        }
        if n.is_named() && (function || class) {
            names.push(rules::name(n, source, python));
            frame.depth += 1;
            if function {
                let qualified_name = names.join(".");
                let occurrence = seen.entry(qualified_name.clone()).or_insert(0);
                let from = n
                    .child_by_field_name("parameters")
                    .or_else(|| n.child_by_field_name("parameter"))
                    .unwrap_or(n)
                    .start_byte()
                    / 2;
                frame.function = Some(functions.len());
                functions.push(FunctionCount {
                    qualified_name,
                    occurrence: *occurrence,
                    range: range(n),
                    body_hash: line_hash(&String::from_utf16_lossy(
                        &source[from..n.end_byte() / 2],
                    )),
                    complexity: 1,
                    decisions: Default::default(),
                });
                *occurrence += 1;
            }
        }
        if !(python && kind == "assert_statement") && cursor.goto_first_child() {
            stack.push(frame);
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return (functions, errors);
            }
            stack.pop();
        }
    }
}
