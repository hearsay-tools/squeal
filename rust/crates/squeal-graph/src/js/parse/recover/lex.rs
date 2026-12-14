//! Code boundaries for recovery, following code-ranges.ts. Keep strings as
//! opaque tokens and pair groups so a binding list or template can be skipped
//! without hiding calls nested inside it. All offsets are UTF-8 boundaries.

pub(super) struct Token<'a> {
    pub text: &'a str,
    pub start: usize,
    pub depth: usize,
    pub close: Option<usize>,
    // Index of the opening delimiter on a closing token, otherwise this token.
    group_start: usize,
    block_end: bool,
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
        let mut group_start = tokens.len();
        let mut block_end = false;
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
                    group_start = open;
                    block_end = c == '}' && statement_body(&tokens[..open], source);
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
            group_start,
            block_end,
        });
    }
    if stack.iter().any(|&i| tokens[i].text.starts_with('`')) {
        error.get_or_insert(0);
    }
    (tokens, error)
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$')
}

// A slash can start a statement after a block, but divides after an
// expression. Inspect the header *before* the matching `{`, never words
// inside an object literal or a JSX prop. Comments are already skipped.
fn statement_body(prefix: &[Token], source: &str) -> bool {
    let Some(last) = prefix.last() else {
        return true;
    };
    match last.text {
        ";" | "{" | "do" | "else" | "try" | "catch" | "finally" => return true,
        "}" => return last.block_end,
        ")" => match &prefix[..last.group_start] {
            [.., t] if matches!(t.text, "if" | "while" | "for" | "switch" | "catch" | "with") => {
                return true;
            }
            [.., a, b] if a.text == "for" && b.text == "await" => return true,
            _ => {}
        },
        _ => {}
    }
    declaration_body(prefix, source)
}

// Jump over parameter lists (including defaults) and class heritage calls.
// Declaration and expression bodies have the same shape; the introducer's
// own position decides which it is, including after an inserted semicolon.
fn declaration_body(mut prefix: &[Token], source: &str) -> bool {
    while let Some(t) = prefix.last() {
        prefix = &prefix[..t.group_start];
        match t.text {
            "function" | "class" => {
                let mut start = t.start;
                if t.text == "function"
                    && let [rest @ .., modifier] = prefix
                    && modifier.text == "async"
                {
                    start = modifier.start;
                    prefix = rest;
                }
                return prefix.last().is_none_or(|prev| {
                    matches!(prev.text, ";" | "{" | "}" | "export" | "default")
                        || (!before_regex(Some(prev))
                            && source[prev.end()..start].contains(['\n', '\r']))
                });
            }
            "*" | "." | ")" | "]" => {}
            text if text.starts_with(word) => {}
            _ => break,
        }
    }
    false
}

fn before_regex(previous: Option<&Token>) -> bool {
    previous.is_none_or(|t| {
        t.block_end
            || "(,=:[!&|?{;+-*%<>~^".contains(t.text)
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
