//! parse.ts checks literal require calls everywhere. All other matches use
//! code-ranges.ts, independently of both Oxc and es-module-lexer recovery.
use super::ParsedModule;
use std::ops::Range;

pub(super) fn scan(source: &str, name: &str, result: &mut ParsedModule) {
    let mut ranges = None;
    let mut code = |at| {
        let ranges = ranges.get_or_insert_with(|| non_code(source));
        let i = ranges.partition_point(|r| r.end <= at);
        ranges.get(i).is_none_or(|r| at < r.start)
    };
    let matches = |needle: &'static str| {
        source.match_indices(needle).filter_map(move |(at, _)| {
            let before = source[..at].chars().next_back();
            let rest = &source[at + needle.len()..];
            (!before.is_some_and(word) && !rest.starts_with(word)).then_some((
                at,
                before,
                trim(rest),
            ))
        })
    };
    for (at, before, rest) in matches("require") {
        let bare = !matches!(before, Some('.' | '$'));
        if let Some(value) = literal_call(rest) {
            result.require(value.into());
        } else if bare && rest.starts_with('(') && code(at) {
            result.computed("require", source, name, at);
        } else if bare
            && !result.unnamed
            && let Some(call) = member(rest, "resolve")
            && !literal_call(call).is_some_and(|s| s.starts_with("./") || s.starts_with("../"))
            && code(at)
        {
            result.unnamed = true;
        }
    }
    for (at, _, rest) in matches("getBuiltinModule") {
        if rest.starts_with('(') && code(at) {
            match literal_call(rest) {
                Some(s) => result.require(format!("node:{}", s.strip_prefix("node:").unwrap_or(s))),
                None => result.unnamed = true,
            }
        }
    }
    if !result.unnamed {
        result.unnamed = matches("createRequire").any(|(at, _, _)| code(at))
            || matches("import").any(|(at, _, rest)| {
                member(rest, "meta")
                    .and_then(|s| member(s, "resolve"))
                    .is_some()
                    && code(at)
            });
    }
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn space(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}

fn trim(s: &str) -> &str {
    s.trim_start_matches(space)
}

fn member<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    let tail = trim(rest.strip_prefix('.')?).strip_prefix(name)?;
    (!tail.starts_with(word)).then_some(trim(tail))
}

// One nonempty quoted argument, no escapes interpreted, comments or trailing comma.
fn literal_call(tail: &str) -> Option<&str> {
    let call = trim(tail.strip_prefix('(')?);
    let quote = call.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let arg = &call[1..];
    let (value, end) = arg.split_at(arg.find(['\'', '"', '\n'])?);
    (!value.is_empty() && end.starts_with(quote) && trim(&end[1..]).starts_with(')'))
        .then_some(value)
}

fn before_regex(previous: Option<char>, keyword: &str) -> bool {
    previous.is_none_or(|c| "(,=:[!&|?{};+-*%<>~^".contains(c))
        || matches!(
            keyword,
            "return"
                | "typeof"
                | "instanceof"
                | "in"
                | "of"
                | "new"
                | "delete"
                | "void"
                | "throw"
                | "case"
                | "do"
                | "else"
                | "yield"
                | "await"
        )
}

fn word_char(c: char) -> bool {
    word(c) || c == '$'
}

fn non_code(source: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut templates = Vec::<usize>::new();
    let mut previous = None;
    let mut keyword = "";
    let mut at = 0;
    while at < source.len() {
        let tail = &source[at..];
        let c = tail.chars().next().unwrap();
        let size = match c {
            '/' if tail.starts_with("//") => tail.find('\n').unwrap_or(tail.len()),
            '/' if tail.starts_with("/*") => tail[2..].find("*/").map_or(tail.len(), |i| i + 4),
            '\'' | '"' => close(tail, c),
            '/' if before_regex(previous, keyword) => close(tail, '/'),
            '`' => template(tail, &mut templates),
            '}' if templates.last() == Some(&0) => {
                templates.pop();
                template(tail, &mut templates)
            }
            _ => {
                if let Some(depth) = templates.last_mut() {
                    match c {
                        '{' => *depth += 1,
                        '}' => *depth -= 1,
                        _ => {}
                    }
                }
                if word_char(c) {
                    keyword = &tail[..tail.find(|c| !word_char(c)).unwrap_or(tail.len())];
                    previous = keyword.chars().next_back();
                    at += keyword.len();
                } else {
                    if !space(c) {
                        previous = Some(c);
                        keyword = "";
                    }
                    at += c.len_utf8();
                }
                continue;
            }
        };
        ranges.push(at..at + size);
        at += size;
        if !tail.starts_with("//") && !tail.starts_with("/*") {
            previous = Some('a');
        }
        keyword = "";
    }
    ranges
}

// Unlike ESM, a bad slash guess hides at most one line, not all imports.
fn close(tail: &str, quote: char) -> usize {
    let mut chars = tail.char_indices().skip(1);
    let mut class = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\n' => return i,
            '[' | ']' if quote == '/' => class = c == '[',
            _ if c == quote && !class => {
                let flags = if quote == '/' {
                    tail[i + 1..].chars().take_while(|&c| word_char(c)).count()
                } else {
                    0
                };
                return i + 1 + flags;
            }
            _ => {}
        }
    }
    tail.len()
}

fn template(tail: &str, templates: &mut Vec<usize>) -> usize {
    let mut chars = tail.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '`' => return i + 1,
            '$' if tail[i + 1..].starts_with('{') => {
                templates.push(0);
                return i + 2;
            }
            _ => {}
        }
    }
    tail.len()
}
