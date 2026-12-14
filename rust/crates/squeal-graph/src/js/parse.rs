use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::{Parser, config::TokensParserConfig};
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
}

fn position(source: &str, at: usize) -> String {
    let before = &source[..at];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap().encode_utf16().count() + 1;
    format!("{line}:{column}")
}

/// The module record includes import expressions at arbitrary nesting depths,
/// but not TS import types. Reparse just the argument to get cooked literals
/// and template segments without keeping an AST in the graph.
fn dynamic(argument: &str, ty: SourceType) -> Option<ParsedSpecifier> {
    let arena = Allocator::default();
    let expr = Parser::new(&arena, argument, ty).parse_expression().ok()?;
    let mut kind = SpecifierKind::Dynamic;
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
    let arena = Allocator::default();
    let ty = SourceType::from_path(name).unwrap_or_else(|_| SourceType::mjs());
    let parsed = Parser::new(&arena, source, ty)
        .with_config(TokensParserConfig)
        .parse();
    let mut result = ParsedModule::default();
    if let Some(error) = parsed.diagnostics.errors().next() {
        let at = error.labels.first().map_or(0, |l| l.offset() as usize);
        let pos = position(source, at);
        result.incomplete.push(format!(
            "{name} does not parse as a module: Parse error {name}:{pos}"
        ));
        result.unnamed = true;
    }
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
        if let Some(spec) = dynamic(call.module_request.source_text(source), ty) {
            imports.push((start, spec));
        } else {
            result.computed("import", source, name, start as usize);
        }
    }
    imports.sort_unstable_by_key(|(start, _)| *start);
    result
        .specifiers
        .extend(imports.into_iter().map(|(_, s)| s));
    // The literal scan intentionally over-approximates, even in comments.
    // For uncertainty only consider actual code. Oxc token boundaries skip
    // strings, comments, regexes and template text but include ${expressions}.
    for (at, _) in source.match_indices("require") {
        if !preceding(source, at).is_some_and(word)
            && let Some(s) = literal_call(&source[at + 7..])
        {
            result.require(s.into());
        }
    }
    let mut builtins = Vec::new();
    for token in &parsed.tokens {
        let start = token.start() as usize;
        let rest = source[token.end() as usize..].trim_start();
        match token.span().source_text(source) {
            "require" if !matches!(preceding(source, start), Some('.' | '$')) => {
                if rest.starts_with('(') && literal_call(rest).is_none() {
                    result.computed("require", source, name, start);
                } else if let Some(call) = member(rest, "resolve")
                    && !literal_call(call)
                        .is_some_and(|s| s.starts_with("./") || s.starts_with("../"))
                {
                    result.unnamed = true;
                }
            }
            "getBuiltinModule" if rest.starts_with('(') => match literal_call(rest) {
                Some(s) => builtins.push(format!("node:{}", s.strip_prefix("node:").unwrap_or(s))),
                None => result.unnamed = true,
            },
            "createRequire" => result.unnamed = true,
            "import"
                if member(rest, "meta")
                    .and_then(|s| member(s, "resolve"))
                    .is_some() =>
            {
                result.unnamed = true
            }
            _ => {}
        }
    }
    for builtin in builtins {
        result.require(builtin);
    }
    result
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn preceding(s: &str, at: usize) -> Option<char> {
    s[..at].chars().next_back()
}

fn member<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    let tail = rest.strip_prefix('.')?.trim_start().strip_prefix(name)?;
    (!tail.starts_with(word)).then_some(tail.trim_start())
}

// Like parse.ts, one nonempty single/double quoted argument, no escapes
// interpreted, comments or trailing comma.
fn literal_call(tail: &str) -> Option<&str> {
    let call = tail.trim_start().strip_prefix('(')?.trim_start();
    let quote = call.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let arg = &call[1..];
    let (value, end) = arg.split_at(arg.find(['\'', '"', '\n'])?);
    (!value.is_empty() && end.starts_with(quote) && end[1..].trim_start().starts_with(')'))
        .then_some(value)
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
