//! The TS build of es-module-lexer consumes type and ambient declarations as
//! opaque statements. In particular their closing brace is not an object
//! literal and their member types cannot contribute dynamic imports.
use super::{
    lex::{comment, quoted, template_text, word},
    slash::space,
};

pub(super) fn trivia(source: &str, mut at: usize) -> usize {
    loop {
        let tail = source[at..].trim_start_matches(space);
        at = source.len() - tail.len();
        let Some(size) = comment(tail) else {
            return at;
        };
        at += size;
    }
}

// Consume a string or balanced group. A template substitution returns to
// template text on its matching `}`. Keep the stack off the call stack.
fn balanced(source: &str, mut at: usize) -> Result<usize, usize> {
    let mut stack = Vec::new();
    while at < source.len() {
        let tail = &source[at..];
        let c = tail.chars().next().unwrap();
        if let Some(size) = comment(tail) {
            at += size;
            continue;
        }
        if c == '`' || c == '}' && stack.last() == Some(&'`') {
            let (size, substitution) = template_text(tail).map_err(|offset| at + offset)?;
            if c == '}' {
                stack.pop();
            }
            if substitution {
                stack.push('`');
            }
            at += size;
        } else if matches!(c, '\'' | '"') {
            at += quoted(tail, c).map_err(|offset| at + offset)?;
        } else {
            match c {
                '(' => stack.push(')'),
                '[' => stack.push(']'),
                '{' => stack.push('}'),
                '<' if stack.is_empty() || stack.last() == Some(&'>') => stack.push('>'),
                '>' if source[..at].ends_with('=') => {}
                _ if stack.last() == Some(&c) => {
                    stack.pop();
                }
                _ => {}
            }
            at += c.len_utf8();
        }
        if stack.is_empty() {
            break;
        }
    }
    Ok(at)
}

pub(super) fn declaration(
    source: &str,
    start: usize,
    end: usize,
    exported: bool,
) -> Result<Option<usize>, usize> {
    let mut at = trivia(source, end);
    if !exported && source[end..at].contains(['\n', '\r'])
        || !source[at..].starts_with(|c| word(c) && !c.is_ascii_digit())
    {
        return Ok(None);
    }
    let name = at;
    at += source[at..].find(|c| !word(c)).unwrap_or(source.len() - at);
    let identifier = &source[name..at];
    at = trivia(source, at);
    match &source[start..end] {
        "declare" => match identifier {
            // Leave type and interface to the ordinary opaque declaration scan.
            "class" | "abstract" | "namespace" | "enum" | "global" => (),
            "module" if source[at..].starts_with(['\'', '"']) => {
                at = trivia(source, balanced(source, at)?);
                if !source[at..].starts_with('{') {
                    return Ok(Some(at));
                }
            }
            "module" => (),
            "const"
                if source[at..]
                    .strip_prefix("enum")
                    .is_some_and(|s| s.starts_with(space) || s.starts_with('/')) => {}
            "let" | "var" | "const" | "function" => return erased_tail(source, at).map(Some),
            _ => return Ok(None),
        },
        "type" => {
            if source[at..].starts_with('<') {
                at = trivia(source, balanced(source, at)?);
            }
            if !source[at..].starts_with('=') {
                return Ok(None);
            }
            return erased_tail(source, at + 1).map(Some);
        }
        _ => {}
    }
    // Skip heritage including type arguments such as Base<{ x: T }>.
    while let Some(c) = source[at..].chars().next() {
        match c {
            '{' => return balanced(source, at).map(Some),
            ';' => break,
            '<' | '(' | '[' | '\'' | '"' | '`' => at = balanced(source, at)?,
            _ => at += c.len_utf8(),
        }
        at = trivia(source, at);
    }
    Ok(Some(at))
}

fn erased_tail(source: &str, mut at: usize) -> Result<usize, usize> {
    let mut pending = true;
    loop {
        let next = trivia(source, at);
        let tail = &source[next..];
        let Some(c) = tail.chars().next() else {
            return Ok(next);
        };
        if matches!(c, ';' | '}')
            || !pending
                && source[at..next].contains(['\r', '\n'])
                && !matches!(c, '|' | '&' | '?' | ':' | '.')
                && !tail.starts_with("=>")
                && !tail
                    .strip_prefix("extends")
                    .is_some_and(|s| !s.starts_with(word))
        {
            return Ok(next);
        }
        if matches!(c, '(' | '[' | '{' | '<' | '`' | '\'' | '"') {
            at = balanced(source, next)?;
            pending = false;
        } else if word(c) {
            at = next + tail.find(|c| !word(c)).unwrap_or(tail.len());
            pending = matches!(
                &source[next..at],
                "new"
                    | "keyof"
                    | "infer"
                    | "typeof"
                    | "unique"
                    | "import"
                    | "readonly"
                    | "abstract"
            );
        } else {
            at = next + c.len_utf8();
            pending = true;
        }
    }
}
