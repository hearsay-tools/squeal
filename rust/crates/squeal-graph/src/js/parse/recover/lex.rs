//! Code boundaries for recovery, following code-ranges.ts. Keep strings as
//! opaque tokens and pair groups so a binding list or template can be skipped
//! without hiding calls nested inside it. All offsets are UTF-8 boundaries.

pub(super) struct Token<'a> {
    pub text: &'a str,
    pub start: usize,
    pub depth: usize,
    pub close: Option<usize>,
}

impl Token<'_> {
    pub fn end(&self) -> usize {
        self.start + self.text.len()
    }
}

pub(super) fn scan(source: &str) -> (Vec<Token<'_>>, Option<usize>) {
    let mut tokens: Vec<Token> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut error = None;
    let mut at = 0;
    while at < source.len() {
        let tail = &source[at..];
        let c = tail.chars().next().unwrap();
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        if tail.starts_with("//") || (at == 0 && tail.starts_with("#!")) {
            at += tail.find('\n').unwrap_or(tail.len());
            continue;
        }
        if let Some(comment) = tail.strip_prefix("/*") {
            at += comment.find("*/").map_or(tail.len(), |i| i + 4);
            continue;
        }
        let start = at;
        let mut depth = stack.len();
        let template = stack
            .last()
            .copied()
            .filter(|&i| tokens[i].text.starts_with('`'));
        match c {
            '`' | '}' if c == '`' || template.is_some() => {
                let (size, substitution) = template_text(tail).unwrap_or_else(|| {
                    error.get_or_insert(source.len());
                    (tail.len(), false)
                });
                at += size;
                if c == '`' && substitution {
                    stack.push(tokens.len());
                } else if c == '}' && !substitution {
                    let open = stack.pop().unwrap();
                    tokens[open].close = Some(tokens.len());
                }
            }
            '(' | '[' | '{' => {
                stack.push(tokens.len());
                at += 1;
            }
            ')' | ']' | '}' => {
                if let Some(open) = stack.pop() {
                    tokens[open].close = Some(tokens.len());
                    depth -= 1;
                } else {
                    error.get_or_insert(at);
                }
                at += 1;
            }
            '\'' | '"' | '/' if c != '/' || before_regex(tokens.last()) => {
                let (size, closed) = quoted(tail, c);
                at += size;
                if !closed {
                    error.get_or_insert(at);
                }
            }
            _ if word(c) => at += tail.find(|c| !word(c)).unwrap_or(tail.len()),
            _ => at += c.len_utf8(),
        }
        tokens.push(Token {
            text: &source[start..at],
            start,
            depth,
            close: None,
        });
    }
    if stack.iter().any(|&i| tokens[i].text.starts_with('`')) {
        error.get_or_insert(0);
    }
    (tokens, error)
}

fn word(c: char) -> bool {
    super::super::word(c) || c == '$'
}

fn before_regex(previous: Option<&Token>) -> bool {
    previous.is_none_or(|t| {
        "(,=:[!&|?{};+-*%<>~^".contains(t.text)
            || matches!(
                t.text,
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
    })
}

fn quoted(tail: &str, quote: char) -> (usize, bool) {
    let mut chars = tail.char_indices().skip(1);
    let mut class = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\n' => return (i, false),
            '[' | ']' if quote == '/' => class = c == '[',
            _ if c == quote && !class => return (i + 1, true),
            _ => {}
        }
    }
    (tail.len(), false)
}

fn template_text(tail: &str) -> Option<(usize, bool)> {
    let mut chars = tail.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '`' => return Some((i + 1, false)),
            '$' if tail[i + 1..].starts_with('{') => return Some((i + 2, true)),
            _ => {}
        }
    }
    None
}
