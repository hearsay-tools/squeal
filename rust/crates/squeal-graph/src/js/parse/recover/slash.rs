//! Slash context from es-module-lexer 3.0.3 (src/lexer.c: consumeToken,
//! handleSlash). These are lexical decisions, not JS grammar: even a function
//! *expression* ends in a brace opened after `)` and permits a regex.
use super::{erased::trivia, lex::Token};

pub(super) fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}')
}

fn punctuator(c: char) -> bool {
    "!%&()*+,-./:;<=>?[]^{}|~".contains(c)
}

pub(super) fn keyword_start(before: &str) -> bool {
    before.ends_with("...")
        || before
            .chars()
            .next_back()
            .is_none_or(|c| space(c) || punctuator(c) && c != '.')
}

fn keyword<'a>(source: &str, token: &Token<'a>) -> &'a str {
    if keyword_start(&source[..token.start]) {
        token.text
    } else {
        ""
    }
}

pub(super) struct Open {
    pub index: usize,
    pub regex_after_close: bool,
    for_header: bool,
}

impl Open {
    pub fn new(source: &str, tokens: &[Token], ch: char, class: bool) -> Self {
        let last = tokens.last();
        let word = last.map_or("", |t| keyword(source, t));
        let regex_after_close = match ch {
            '(' => matches!(word, "while" | "for" | "if"),
            '{' => {
                class
                    || matches!(word, "catch" | "finally" | "else")
                    || last.is_none_or(|t| {
                        matches!(t.text, ";" | ")") || source[..t.end()].ends_with("=>")
                    })
            }
            _ => false,
        };
        Self {
            index: tokens.len(),
            regex_after_close,
            for_header: ch == '(' && word == "for",
        }
    }
}

// A class keyword consumed by the export parser never reaches consumeToken.
pub(super) fn class_keyword(tokens: &[Token], after: &str) -> bool {
    if !after.starts_with(space) {
        return false;
    }
    let export = |t: &Token| t.depth == 0 && t.text == "export";
    match tokens {
        [.., last] if export(last) => false,
        [.., prev, last] if export(prev) && last.text == "abstract" => false,
        [.., prev, last] if export(prev) && last.text == "default" => {
            // Anonymous defaults rewind to `default` and lex the entire class.
            after[trivia(after, 0)..].starts_with('{')
        }
        _ => true,
    }
}

fn expression_punctuator(prefix: &str) -> bool {
    match prefix.as_bytes().last() {
        Some(b'.') => !prefix[..prefix.len() - 1].ends_with(|c: char| c.is_ascii_digit()),
        Some(b'+') => !prefix.ends_with("++"),
        Some(b'-') => !prefix.ends_with("--"),
        _ => prefix.ends_with(|c| "!%&(*,:;<=>?[^{|~".contains(c)),
    }
}

fn for_of_binding(before: &str) -> bool {
    (before.ends_with(space) || before.ends_with([']', '}', ')']))
        && before
            .trim_end_matches(space)
            .ends_with(|c| matches!(c, ']' | '}' | ')') || !punctuator(c))
}

fn after_label(prefix: &str) -> bool {
    let Some((at, _)) = prefix.char_indices().next_back() else {
        return false;
    };
    let before = prefix[..at].trim_end_matches(|c| !space(c) && (!punctuator(c) || c == '.'));
    let horizontal = |c| space(c) && !matches!(c, '\n' | '\r');
    if !before.ends_with(horizontal) {
        return false;
    }
    let before = before.trim_end_matches(horizontal);
    ["break", "continue"]
        .iter()
        .any(|label| before.strip_suffix(label).is_some_and(keyword_start))
}

// handleSlash also accepts the span just recorded by the export parser.
// A default export records `default`, not a following local function name.
fn exported_name(tokens: &[Token]) -> bool {
    let Some((name, prefix)) = tokens.split_last() else {
        return false;
    };
    if name.depth != 0 || !name.text.starts_with(super::lex::word) {
        return false;
    }
    let export = |t: &Token| t.text == "export" && t.depth == 0;
    if name.text == "default" && prefix.last().is_some_and(export) {
        return true;
    }
    let prefix = match prefix {
        [.., function, star] if function.text == "function" && star.text == "*" => {
            &prefix[..prefix.len() - 1]
        }
        _ => prefix,
    };
    match prefix {
        [.., introducer, decl] if export(introducer) => matches!(
            decl.text,
            "class" | "function" | "const" | "let" | "var" | "namespace" | "enum"
        ),
        [.., introducer, modifier, decl] if export(introducer) => matches!(
            (modifier.text, decl.text),
            ("async", "function") | ("abstract", "class") | ("const", "enum")
        ),
        _ => false,
    }
}

pub(super) fn regex(source: &str, tokens: &[Token], stack: &[Open], after_close: bool) -> bool {
    let Some(last) = tokens.last() else {
        return true;
    };
    let prefix = &source[..last.end()];
    // Only division has a token consisting solely of `/`. A regex token
    // includes its closing slash but not the flags.
    if after_close || matches!(last.text, ";" | "/") || expression_punctuator(prefix) {
        return true;
    }
    let before = &source[..last.start];
    match keyword(source, last) {
        "of" if stack.last().is_some_and(|open| open.for_header) && for_of_binding(before) => true,
        "void" | "yield" | "delete" | "continue" | "instanceof" | "typeof" | "break" | "return"
        | "debugger" | "await" | "throw" => true,
        "else" | "case" | "in" | "do" | "new" if !before.ends_with('.') => true,
        _ => exported_name(tokens) || after_label(prefix),
    }
}
