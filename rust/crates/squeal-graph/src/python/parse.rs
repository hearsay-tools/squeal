//! Syntactic imports only. Neither modules nor import hooks are executed.
use squeal_keys::js::is_js_whitespace;
use tree_sitter::{Node, Parser};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ImportKind {
    Import,
    From,
    Dynamic,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PythonImport {
    pub kind: ImportKind,
    pub module: String,
    pub level: usize,
    pub names: Vec<String>,
    pub line: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedPython {
    pub imports: Vec<PythonImport>,
    pub computed: Vec<usize>,
    pub pytest_plugins: Vec<String>,
    pub pytest_plugins_computed: Option<usize>,
    pub error_line: Option<usize>,
}

pub fn parse_python(source: &str) -> ParsedPython {
    parse(&mut parser(), source)
}

pub(super) fn parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .expect("pinned Python grammar must match tree-sitter");
    parser
}

pub(super) fn parse(parser: &mut Parser, source: &str) -> ParsedPython {
    let mut out = ParsedPython::default();
    let Some(tree) = parser.parse(source, None) else {
        out.error_line = Some(1);
        return out;
    };
    let root = tree.root_node();
    if root.has_error() {
        out.error_line = Some(first_error(root));
    }
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let line = node.start_position().row + 1;
        let mut cursor = node.walk();
        match node.kind() {
            "import_statement" => {
                for name in node.named_children(&mut cursor).filter_map(unaliased) {
                    if name.kind() == "dotted_name" {
                        out.imports.push(simple(
                            ImportKind::Import,
                            source[name.byte_range()].into(),
                            line,
                        ));
                    }
                }
                continue;
            }
            "import_from_statement" | "future_import_statement" => {
                out.imports.push(from_import(node, source, line));
                continue;
            }
            "call" => {
                if let Some(first) = dynamic_argument(node, source) {
                    match literal(first, source) {
                        Some(name) => out.imports.push(simple(ImportKind::Dynamic, name, line)),
                        None => out.computed.push(line),
                    }
                }
            }
            _ => {}
        }
        let skipped = type_checking_body(node, source);
        let start = stack.len();
        stack.extend(
            node.named_children(&mut cursor)
                .filter(|child| Some(*child) != skipped),
        );
        stack[start..].reverse();
    }
    plugins(root, source, &mut out);
    out
}

fn simple(kind: ImportKind, module: String, line: usize) -> PythonImport {
    PythonImport {
        kind,
        module,
        level: 0,
        names: Vec::new(),
        line,
    }
}

fn unaliased(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "aliased_import" {
        node.child_by_field_name("name")
    } else {
        Some(node)
    }
}

fn from_import(node: Node<'_>, source: &str, line: usize) -> PythonImport {
    let mut level = 0;
    let mut module = String::new();
    if node.kind() == "future_import_statement" {
        module = "__future__".into();
    } else if let Some(target) = node.child_by_field_name("module_name") {
        if target.kind() == "relative_import" {
            for part in target.named_children(&mut target.walk()) {
                let text = &source[part.byte_range()];
                match part.kind() {
                    "import_prefix" => level = text.matches('.').count(),
                    "dotted_name" => module = text.into(),
                    _ => {}
                }
            }
        } else {
            module = source[target.byte_range()].into();
        }
    }
    module.retain(|c| !is_js_whitespace(c));
    let names = node
        .children_by_field_name("name", &mut node.walk())
        .filter_map(unaliased)
        .map(|n| source[n.byte_range()].to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    PythonImport {
        kind: ImportKind::From,
        module,
        level,
        names,
        line,
    }
}

fn dynamic_argument<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    let mut f = node.child_by_field_name("function")?;
    if f.kind() == "attribute" {
        f = f.child_by_field_name("attribute")?;
    }
    match &source[f.byte_range()] {
        "import_module" | "__import__" => node.child_by_field_name("arguments")?.named_child(0),
        _ => None,
    }
}

fn dotted(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_'))
}

fn literal(node: Node<'_>, source: &str) -> Option<String> {
    let mut text = String::new();
    let mut append = |s: Node<'_>| {
        if s.kind() != "string" {
            return None;
        }
        for child in s.named_children(&mut s.walk()) {
            match child.kind() {
                "string_start" | "string_end" => {}
                "string_content" => text.push_str(&source[child.byte_range()]),
                _ => return None,
            }
        }
        Some(())
    };
    if node.kind() == "concatenated_string" {
        for part in node.named_children(&mut node.walk()) {
            append(part)?;
        }
    } else {
        append(node)?;
    }
    dotted(&text).then_some(text)
}

fn type_checking_body<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    if !matches!(node.kind(), "if_statement" | "elif_clause") {
        return None;
    }
    let test = node.child_by_field_name("condition")?;
    let name = source[test.byte_range()].replace(is_js_whitespace, "");
    if name == "TYPE_CHECKING" || name.strip_suffix(".TYPE_CHECKING").is_some_and(dotted) {
        return node.child_by_field_name("consequence");
    }
    None
}

fn plugins(root: Node<'_>, source: &str, out: &mut ParsedPython) {
    for stmt in root.named_children(&mut root.walk()) {
        if stmt.kind() != "expression_statement" {
            continue;
        }
        let Some(assign) = stmt.named_child(0).filter(|n| n.kind() == "assignment") else {
            continue;
        };
        if !assign
            .child_by_field_name("left")
            .is_some_and(|n| &source[n.byte_range()] == "pytest_plugins")
        {
            continue;
        }
        let values = assign
            .child_by_field_name("right")
            .and_then(|rhs| match rhs.kind() {
                "tuple" | "list" => rhs
                    .named_children(&mut rhs.walk())
                    .map(|n| literal(n, source))
                    .collect(),
                _ => Some(vec![literal(rhs, source)?]),
            });
        if let Some(names) = values {
            out.pytest_plugins = names;
            out.pytest_plugins_computed = None;
        } else {
            out.pytest_plugins_computed = Some(assign.start_position().row + 1);
        }
    }
}

fn first_error(mut node: Node<'_>) -> usize {
    while !node.is_error() && !node.is_missing() {
        let Some(child) = node
            .children(&mut node.walk())
            .find(|c| c.has_error() || c.is_missing())
        else {
            break;
        };
        node = child;
    }
    node.start_position().row + 1
}
