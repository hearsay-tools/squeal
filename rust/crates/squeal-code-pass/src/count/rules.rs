//! ESLint classic complexity (TSX) and radon 6.0.1 (Python).
use tree_sitter::Node;

fn text(node: Node, source: &[u16]) -> String {
    let mut units = &source[node.start_byte() / 2..node.end_byte() / 2];
    if node.kind() == "string" {
        units = units
            .get(1..units.len().saturating_sub(1))
            .unwrap_or_default();
    }
    String::from_utf16_lossy(units)
}
pub(super) fn name(node: Node, source: &[u16], python: bool) -> String {
    if let Some(key) = node.child_by_field_name("name") {
        return text(key, source);
    }
    if !python && let Some(s) = anonymous(node, source) {
        return s;
    }
    "<anonymous>".into()
}
fn anonymous(node: Node, source: &[u16]) -> Option<String> {
    let mut p = node.parent()?;
    while matches!(
        p.kind(),
        "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
    ) {
        p = p.parent()?;
    }
    let field = match p.kind() {
        "arguments" => {
            let call = p.parent()?;
            let (field, prefix) = match call.kind() {
                "call_expression" => ("function", ""),
                "new_expression" => ("constructor", "new "),
                _ => return None,
            };
            let callee = call.child_by_field_name(field)?;
            let key = match callee.kind() {
                "identifier" => callee,
                "member_expression" => callee.child_by_field_name("property")?,
                _ => return None,
            };
            return Some(format!("<{prefix}{}>", text(key, source)));
        }
        "variable_declarator" | "public_field_definition" => "name",
        "pair" => "key",
        "assignment_expression" | "assignment_pattern" | "object_assignment_pattern" => "left",
        "required_parameter" | "optional_parameter" => "pattern",
        _ => return None,
    };
    let target = p.child_by_field_name(field)?;
    let key = match target.kind() {
        "object_pattern" | "array_pattern" | "subscript_expression" => return None,
        "member_expression" => target.child_by_field_name("property")?,
        _ => target,
    };
    Some(text(key, source))
}

pub(super) fn export_gap(n: Node, source: &[u16]) -> bool {
    n.parent().is_some_and(|p| p.kind() == "export_statement")
        && n.next_sibling()
            .is_some_and(|s| matches!(s.kind(), "*" | "namespace_export"))
        && text(n, source) == "type"
}

pub(super) fn javascript(n: Node, parent: &str) -> Option<&'static str> {
    Some(match (n.is_named(), n.kind()) {
        (true, "if_statement") => "if",
        (true, "for_statement" | "for_in_statement" | "while_statement" | "do_statement") => "loop",
        (true, "switch_case") => "case",
        (true, "catch_clause") => "catch",
        (true, "ternary_expression") => "ternary",
        (true, "optional_chain") => "optional-chain",
        (false, "?.") if parent != "optional_chain" => "optional-chain",
        (true, "assignment_pattern" | "object_assignment_pattern") => "default",
        (false, "=") if matches!(parent, "required_parameter" | "optional_parameter") => "default",
        (false, "&&" | "||" | "??") => "logical",
        (false, "&&=" | "||=" | "??=") => "logical-assignment",
        _ => return None,
    })
}
fn star(n: Node) -> bool {
    n.children(&mut n.walk()).any(|n| n.kind() == "*")
}
fn capture(n: Node, source: &[u16]) -> bool {
    let mut cursor = n.walk();
    let mut patterns = n
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "case_pattern");
    let Some(p) = patterns.next() else {
        return false;
    };
    patterns.next().is_none()
        && (text(p, source).trim() == "_"
            || p.named_child_count() == 1
                && p.named_child(0)
                    .is_some_and(|c| c.kind() == "dotted_name" && c.named_child_count() == 1))
}
fn first_capture(n: Node, source: &[u16]) -> bool {
    if !capture(n, source) {
        return false;
    }
    let mut prev = n.prev_named_sibling();
    while let Some(p) = prev {
        if p.kind() == "case_clause" && capture(p, source) {
            return false;
        }
        prev = p.prev_named_sibling();
    }
    true
}
pub(super) fn python(n: Node, parent: &str, source: &[u16]) -> Option<&'static str> {
    if !n.is_named() {
        return None;
    }
    Some(match n.kind() {
        "if_statement" | "elif_clause" => "if",
        "conditional_expression" => "ternary",
        "boolean_operator" => "logical",
        "for_statement" | "while_statement" => "loop",
        "for_in_clause" => "comprehension",
        "assert_statement" => "assert",
        "except_clause" if !star(n) => "catch",
        "else_clause" if matches!(parent, "for_statement" | "while_statement") => "else",
        "else_clause" if parent == "try_statement" => {
            let p = n.parent()?;
            if p.named_children(&mut p.walk())
                .any(|n| n.kind() == "except_clause" && star(n))
            {
                return None;
            }
            "else"
        }
        "if_clause" if parent != "case_clause" => "comprehension",
        "case_clause" if !first_capture(n, source) => "case",
        _ => return None,
    })
}
