mod calls;
mod recover;

use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecifierKind {
    Import,
    Dynamic,
    Require,
    Glob,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedSpecifier {
    pub specifier: String,
    pub kind: SpecifierKind,
}

#[derive(Default, Debug)]
pub struct ParsedModule {
    pub specifiers: Vec<ParsedSpecifier>,
    pub incomplete: Vec<String>,
    /// A load no specifier names: use the whole package fingerprint.
    pub unnamed: bool,
    /// The parser gave it up, so what it names is a guess.
    pub broken: bool,
    /// An `import()` of more than a text, but it begins with one. Vite can make a
    /// list of files of it.
    pub begun: bool,
}

fn position(source: &str, at: usize) -> String {
    // es-module-lexer can advance over an expected `from` beyond EOF.
    let before = &source[..at.min(source.len())];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap().encode_utf16().count() + 1;
    let column = column + at.saturating_sub(source.len());
    format!("{line}:{column}")
}

/// Parse just a specifier to get cooked literals and template segments
/// without keeping an AST in the graph. Recovery uses this for static imports too.
fn literal(argument: &str, ty: SourceType, mut kind: SpecifierKind) -> Option<ParsedSpecifier> {
    let arena = Allocator::default();
    let expr = Parser::new(&arena, argument, ty).parse_expression().ok()?;
    let specifier = match expr {
        Expression::StringLiteral(s) => s.value.display().to_string(),
        Expression::TemplateLiteral(t) => {
            if !t.expressions.is_empty() {
                kind = SpecifierKind::Glob;
            }
            t.quasis
                .iter()
                .map(|q| q.value.cooked.and_then(|s| s.as_str()))
                .collect::<Option<Vec<_>>>()?
                .join("*")
        }
        _ => return None,
    };
    Some(ParsedSpecifier { specifier, kind })
}

/// Parse a JS/TS module. `name` is its worktree-relative path for diagnostics.
pub fn parse_module(source: &str, name: &str) -> ParsedModule {
    let mut result = esm(source, name);
    calls::scan(source, name, &mut result);
    result
}

fn esm(source: &str, name: &str) -> ParsedModule {
    let ty = SourceType::from_path(name).unwrap_or_else(|_| SourceType::mjs());
    let arena = Allocator::default();
    let parsed = Parser::new(&arena, source, ty).parse();
    if parsed.diagnostics.errors().next().is_some() {
        return ParsedModule {
            broken: true,
            ..recover::parse(source, name, ty)
        };
    }
    let mut result = ParsedModule::default();
    let mut imports = Vec::new();
    // Only *declaration* typeOnly excludes a record. In particular neither
    // `import { type as Value }` nor `import { type T }` is `import type`.
    for stmt in &parsed.program.body {
        let (start, literal) = match stmt {
            Statement::ImportDeclaration(d) if d.import_kind.is_value() => {
                (d.span.start, &d.source)
            }
            Statement::ExportFromDeclaration(d) if d.export_kind.is_value() => {
                (d.span.start, &d.source)
            }
            Statement::ExportAllDeclaration(d) if d.export_kind.is_value() => {
                (d.span.start, &d.source)
            }
            _ => continue,
        };
        imports.push((
            start,
            ParsedSpecifier {
                specifier: literal.value.display().to_string(),
                kind: SpecifierKind::Import,
            },
        ));
    }
    for call in &parsed.module_record.dynamic_imports {
        let start = call.span.start;
        let argument = call.module_request.source_text(source);
        if let Some(spec) = literal(argument, ty, SpecifierKind::Dynamic) {
            imports.push((start, spec));
        } else {
            let first = argument.trim_start_matches(['(', ' ', '\n', '\r', '\t']);
            result.begun |= first.starts_with(['"', '\'', '`', '/']);
            result.computed("import", source, name, start as usize);
        }
    }
    imports.sort_unstable_by_key(|(start, _)| *start);
    result
        .specifiers
        .extend(imports.into_iter().map(|(_, s)| s));
    result
}

impl ParsedModule {
    fn require(&mut self, specifier: String) {
        self.specifiers.push(ParsedSpecifier {
            specifier,
            kind: SpecifierKind::Require,
        });
    }
    fn computed(&mut self, kind: &str, source: &str, name: &str, at: usize) {
        self.unnamed = true;
        let pos = position(source, at);
        self.incomplete.push(format!(
            "{kind}() with a computed specifier at {name}:{pos}"
        ));
    }
}
