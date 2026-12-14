//! ESM recovery only. Record the slash context when opening a group, before
//! lexing its contents. Keep byte ranges for specifier extraction and convert
//! positions to UTF-16 only for diagnostics.
use super::{
    erased,
    slash::{self, Open},
};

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

pub(super) fn scan(source: &str) -> Result<Vec<Token<'_>>, usize> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut next_class = false;
    let mut after_close = false;
    let mut at = 0;
    while at < source.len() {
        let tail = &source[at..];
        let c = tail.chars().next().unwrap();
        if matches!(c, '\t'..='\r' | ' ') {
            at += 1;
            continue;
        }
        if let Some(size) = comment(tail) {
            at += size;
            continue;
        }
        let start = at;
        let mut depth = stack.len();
        let mut closed = false;
        let template = stack
            .last()
            .is_some_and(|open| tokens[open.index].text.starts_with('`'));
        match c {
            '`' | '}' if c == '`' || template => {
                let (size, substitution) = template_text(tail).map_err(|offset| start + offset)?;
                at += size;
                if c == '`' && substitution {
                    stack.push(Open::new(source, &tokens, c, false));
                } else if c == '}' && !substitution {
                    let open = stack.pop().unwrap();
                    tokens[open.index].close = Some(tokens.len());
                }
            }
            '(' | '[' | '{' => {
                stack.push(Open::new(source, &tokens, c, next_class));
                if c == '{' {
                    next_class = false;
                }
                at += 1;
            }
            ')' | ']' | '}' => {
                let open = stack.pop().ok_or(at)?;
                tokens[open.index].close = Some(tokens.len());
                depth -= 1;
                closed = open.regex_after_close;
                at += 1;
            }
            '\'' | '"' | '/' if c != '/' || slash::regex(source, &tokens, &stack, after_close) => {
                at += quoted(tail, c).map_err(|offset| start + offset)?;
            }
            '\\' if tail.starts_with("\\u{") => {
                at += tail.find('}').ok_or(source.len())? + 1;
            }
            _ if word(c) => {
                at += tail.find(|c| !word(c)).unwrap_or(tail.len());
                if slash::keyword_start(&source[..start]) {
                    match &source[start..at] {
                        "class" => next_class |= slash::class_keyword(&tokens, &source[at..]),
                        "interface" | "type" | "declare" => {
                            let exported = tokens.last().is_some_and(|t| t.text == "export");
                            if let Some(end) = erased::declaration(source, start, at, exported)? {
                                // Opaque TS declarations leave STATEMENT_END as the last token.
                                tokens.push(Token {
                                    text: ";",
                                    start,
                                    depth,
                                    close: None,
                                });
                                after_close = false;
                                at = end;
                                continue;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => at += c.len_utf8(),
        }
        after_close = closed;
        tokens.push(Token {
            text: &source[start..at],
            start,
            depth,
            close: None,
        });
    }
    if stack
        .iter()
        .any(|open| tokens[open.index].text.starts_with('`'))
    {
        return Err(0);
    }
    Ok(tokens)
}

pub(super) fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '\\') || !c.is_ascii() && c != '\u{a0}'
}

pub(super) fn comment(tail: &str) -> Option<usize> {
    if tail.starts_with("//") {
        Some(tail.find(['\n', '\r']).unwrap_or(tail.len()))
    } else {
        tail.strip_prefix("/*")
            .map(|body| body.find("*/").map_or(tail.len(), |i| i + 4))
    }
}

pub(super) fn quoted(tail: &str, quote: char) -> Result<usize, usize> {
    let mut chars = tail.char_indices().skip(1).peekable();
    let mut class = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                if let (_, '\r') = chars.next().ok_or(tail.len() + 1)?
                    && quote != '/'
                {
                    chars.next_if(|&(_, c)| c == '\n');
                }
            }
            '\n' | '\r' if !class => return Err(i),
            '\n' | '\r' => return Err(tail.len() + 1),
            '[' | ']' if quote == '/' => class = c == '[',
            _ if c == quote && !class => return Ok(i + 1),
            _ => {}
        }
    }
    Err(tail.len() + usize::from(class))
}

pub(super) fn template_text(tail: &str) -> Result<(usize, bool), usize> {
    let mut chars = tail.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next().ok_or(tail.len() + 1)?;
            }
            '`' => return Ok((i + 1, false)),
            '$' if tail[i + 1..].starts_with('{') => return Ok((i + 2, true)),
            _ => {}
        }
    }
    Err(tail.len())
}
