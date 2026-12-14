//! An incomplete statement can make Oxc abandon the entire program. Like
//! parse.ts, distinguish lexical errors from grammar errors and run the
//! independent CommonJS scan even when no ESM records can be trusted.
mod lex;

use super::{ParsedModule, SourceType, SpecifierKind, literal, position, scan_calls};
use lex::Token;

pub(super) fn parse(source: &str, name: &str, ty: SourceType) -> ParsedModule {
    let (tokens, error) = lex::scan(source);
    let records = match error {
        Some(at) => Err(at),
        None => imports(&tokens, source, name, ty),
    };
    let mut result = records.unwrap_or_else(|at| {
        let pos = position(source, at);
        ParsedModule {
            unnamed: true,
            incomplete: vec![format!(
                "{name} does not parse as a module: Parse error {name}:{pos}"
            )],
            ..Default::default()
        }
    });
    scan_calls(
        source,
        name,
        &mut result,
        tokens.iter().map(|t| (t.start, t.end())),
    );
    result
}

fn imports(
    tokens: &[Token],
    source: &str,
    name: &str,
    ty: SourceType,
) -> Result<ParsedModule, usize> {
    let mut result = ParsedModule::default();
    let text = |i| tokens.get(i).map_or("", |t: &Token| t.text);
    for (i, token) in tokens.iter().enumerate() {
        if !matches!(token.text, "import" | "export") || (i > 0 && text(i - 1) == ".") {
            continue;
        }
        if token.text == "import" && text(i + 1) == "(" {
            let end = tokens[i + 1].close.ok_or(0usize)?;
            // Mirror the lexer's probablyTypeOnly heuristic. Promise methods
            // are runtime accesses, unlike `import("pkg").Type`.
            if (i > 0 && text(i - 1) == "typeof")
                || (i >= 3 && text(i - 3) == "type" && text(i - 1) == "=")
                || (text(end + 1) == "." && !matches!(text(end + 2), "then" | "catch" | "finally"))
            {
                continue;
            }
            let arg = &tokens[i + 2];
            let last = arg.close.unwrap_or(i + 2);
            let single =
                arg.text.starts_with(['\'', '"', '`']) && matches!(text(last + 1), ")" | ",");
            if single
                && let Some(s) = literal(
                    &source[arg.start..tokens[last].end()],
                    ty,
                    SpecifierKind::Dynamic,
                )
            {
                result.specifiers.push(s);
            } else {
                result.computed("import", source, name, token.start);
            }
        } else if token.depth == 0
            && text(i + 1) != "."
            && let Some(request) = declaration(tokens, i, source)?
            && let Some(spec) = literal(request, ty, SpecifierKind::Import)
        {
            result.specifiers.push(spec);
        }
    }
    // Unfinished grouping outside a declaration is reported at 1:1.
    if tokens
        .iter()
        .any(|t| matches!(t.text, "(" | "[" | "{") && t.close.is_none())
    {
        return Err(0);
    }
    Ok(result)
}

/// Follow the declaration's binding list, not arbitrary strings later in
/// the statement. Only a declaration-level `type` drops the record.
fn declaration<'a>(
    tokens: &[Token<'a>],
    start: usize,
    source: &str,
) -> Result<Option<&'a str>, usize> {
    let eof = source.len();
    let text = |i| tokens.get(i).map_or("", |t: &Token<'a>| t.text);
    let import = text(start) == "import";
    let mut i = start + 1;
    if import && text(i).starts_with(['\'', '"']) {
        return Ok(Some(text(i)));
    }
    let type_only = text(i) == "type" && !matches!(text(i + 1), "from" | ",");
    i += usize::from(type_only);
    let named = text(i) == "{";
    if import && !matches!(text(i), "{" | "*") {
        if tokens[start].end() == eof {
            return Ok(None);
        }
        i += 1;
        if text(i) == "," {
            i += 1;
        }
    }
    match text(i) {
        "{" => i = tokens[i].close.ok_or(eof)? + 1,
        "*" => i += if text(i + 1) == "as" { 3 } else { 1 },
        _ if !import => return Ok(None),
        _ => {}
    }
    if text(i) != "from" {
        if !import || text(i) == "=" {
            return Ok(None);
        }
        // The named-list lexer steps over the expected `from` even at EOF.
        if named && i == tokens.len() {
            return Err(eof + "from".len());
        }
        return Err(tokens.get(i).map_or(eof, |t| t.start));
    }
    i += 1;
    // The default/namespace scan stops on the last character while looking
    // for the opening quote. Named lists stop one past it.
    if import && !named && i == tokens.len() {
        return Err(source.char_indices().next_back().map_or(0, |(at, _)| at));
    }
    if !text(i).starts_with(['\'', '"']) {
        return Err(tokens.get(i).map_or(eof, |t| t.start));
    }
    Ok((!type_only).then_some(text(i)))
}
