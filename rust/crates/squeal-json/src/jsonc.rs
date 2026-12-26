use crate::{Value, parse};

/// JSON as TypeScript reads its configuration: comments and trailing commas
/// outside strings are ignored.
pub fn parse_jsonc(text: &str) -> Option<Value> {
    if let Ok(value) = parse(text) {
        return Some(value);
    }
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(ch) = chars.next() {
                    out.push(ch);
                    if ch == '\\' {
                        out.push(chars.next()?);
                    } else if ch == '"' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                chars.find(|c| *c == '\n');
                out.push('\n');
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                loop {
                    if chars.next()? == '*' && chars.next_if_eq(&'/').is_some() {
                        break;
                    }
                }
            }
            '}' | ']' => {
                if let Some(prefix) = out.trim_end().strip_suffix(',') {
                    out.truncate(prefix.len());
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    parse(&out).ok()
}
