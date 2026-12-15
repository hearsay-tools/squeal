//! TSX 0.23.2 gaps. Scan a one-byte-per-code-unit ASCII projection, but parse the
//! original units with only accepted spans replaced. No UTF-8 byte indexes leak in.
use squeal_keys::js::is_js_whitespace;
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

type Span = Range<usize>;
fn tree(parser: &mut Parser, input: &[u16]) -> Tree {
    parser
        .parse_utf16_le(input, None)
        .expect("loaded grammar without cancellation")
}

pub(super) fn parse(source: &[u16], python: bool) -> Tree {
    let mut parser = Parser::new();
    let grammar = if python {
        tree_sitter_python::LANGUAGE
    } else {
        tree_sitter_typescript::LANGUAGE_TSX
    };
    parser
        .set_language(&grammar.into())
        .expect("pinned tree-sitter grammar");
    if python {
        return tree(&mut parser, source);
    }
    let mut input: Vec<_> = source
        .iter()
        .map(|&u| if u == 0 { u16::from(b' ') } else { u })
        .collect();
    let mut current = tree(&mut parser, &input);
    // Non-ASCII units never participate in a literal or ASCII character class.
    let mut ascii: Vec<u8> = input
        .iter()
        .map(|&u| u8::try_from(u).unwrap_or(255))
        .collect();
    if current.root_node().has_error() {
        let spans = escapes(&ascii);
        rewrite(
            &mut parser,
            &mut current,
            &mut input,
            &mut ascii,
            spans,
            tagged,
        );
    }
    loop {
        let spans = imports(&ascii, current.root_node());
        if spans.is_empty() {
            break;
        }
        for span in spans {
            input[span.clone()].fill(u16::from(b'_'));
            ascii[span].fill(b'_');
        }
        current = tree(&mut parser, &input);
    }
    while current.root_node().has_error() {
        let spans = words(&ascii, &input, current.root_node());
        if !rewrite(
            &mut parser,
            &mut current,
            &mut input,
            &mut ascii,
            spans,
            |root, r| spans_node(root, "identifier", r.clone()) && !misread(root, r),
        ) {
            break;
        }
    }
    current
}

/// Trial all candidates together, then reparse if only some survived.
fn rewrite(
    parser: &mut Parser,
    current: &mut Tree,
    input: &mut [u16],
    ascii: &mut [u8],
    spans: Vec<Span>,
    keep: impl Fn(Node, Span) -> bool,
) -> bool {
    if spans.is_empty() {
        return false;
    }
    let mut trial = input.to_vec();
    for r in &spans {
        trial[r.clone()].fill(u16::from(b'_'));
    }
    let parsed = tree(parser, &trial);
    let mut all = true;
    let mut any = false;
    for r in spans {
        if keep(parsed.root_node(), r.clone()) {
            any = true;
            input[r.clone()].fill(u16::from(b'_'));
            ascii[r].fill(b'_');
        } else {
            all = false;
        }
    }
    if any {
        *current = if all { parsed } else { tree(parser, input) };
    }
    any
}
fn spans_node(root: Node, kind: &str, r: Span) -> bool {
    root.descendant_for_byte_range(r.start * 2, r.end * 2)
        .is_some_and(|n| {
            n.kind() == kind && n.start_byte() == r.start * 2 && n.end_byte() == r.end * 2
        })
}
fn tagged(root: Node, r: Span) -> bool {
    let start = r.start - 1;
    if !spans_node(root, "escape_sequence", start..r.end) {
        return false;
    }
    let Some(template) = root
        .descendant_for_byte_range(start * 2, r.end * 2)
        .and_then(|n| n.parent())
    else {
        return false;
    };
    template.kind() == "template_string"
        && template.parent().is_some_and(|n| {
            n.kind() == "call_expression" && n.child_by_field_name("arguments") == Some(template)
        })
}
fn escapes(s: &[u8]) -> Vec<Span> {
    let mut at = 0;
    let mut result = Vec::new();
    while at + 1 < s.len() {
        if s[at] != b'\\' {
            at += 1;
            continue;
        }
        let rest = &s[at + 2..];
        let digits = |b: &[u8]| b.iter().take_while(|c| c.is_ascii_hexdigit()).count();
        let invalid = match s[at + 1] {
            b'x' => digits(rest) < 2,
            b'u' if rest.first() == Some(&b'{') => {
                let n = digits(&rest[1..]);
                n == 0 || rest.get(n + 1) != Some(&b'}')
            }
            b'u' => digits(rest) < 4,
            _ => false,
        };
        if invalid {
            result.push(at + 1..at + 2);
        }
        at += 2;
    }
    result
}
fn imports(s: &[u8], root: Node) -> Vec<Span> {
    let spaces = |mut i: usize| {
        while matches!(s.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        i
    };
    let mut at = 0;
    let mut result = Vec::new();
    while at + 6 <= s.len() {
        let start = at;
        at += 1;
        if !s[start..].starts_with(b"import") {
            continue;
        }
        let open = spaces(start + 6);
        if s.get(open) != Some(&b'(') {
            continue;
        }
        let from = spaces(open + 1);
        let Some(&quote @ (b'\'' | b'"')) = s.get(from) else {
            continue;
        };
        let mut i = from + 1;
        while i < s.len() && s[i] != quote && !matches!(s[i], b'\n' | b'\\' | b'$' | b'`') {
            i += 1;
        }
        if s.get(i) != Some(&quote) {
            continue;
        }
        let end = spaces(i + 1);
        if s.get(end) != Some(&b')') {
            continue;
        }
        at = end + 1;
        if spans_node(root, "import", start..start + 6) && spans_node(root, "string", from..i + 1) {
            result.push(start..at);
        }
    }
    result
}
fn misread(root: Node, r: Span) -> bool {
    let mut node = root.descendant_for_byte_range(r.start * 2, r.end * 2);
    while let Some(n) = node {
        if n.is_error() || n.kind() == "type_arguments" && n.has_error() {
            return true;
        }
        node = n.parent();
    }
    false
}
fn words(s: &[u8], input: &[u16], root: Node) -> Vec<Span> {
    const WORDS: [&[u8]; 7] = [
        b"unique",
        b"keyof",
        b"infer",
        b"abstract",
        b"never",
        b"unknown",
        b"readonly",
    ];
    let mut result = Vec::new();
    for (i, &c) in s.iter().enumerate() {
        if c != b'<' {
            continue;
        }
        let mut start = i + 1;
        while matches!(s.get(start), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            start += 1;
        }
        let Some(word) = WORDS.iter().find(|word| s[start..].starts_with(word)) else {
            continue;
        };
        let end = start + word.len();
        if s.get(end)
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$'))
        {
            continue;
        }
        let mut next = end;
        while next < s.len() && char::from_u32(input[next].into()).is_some_and(is_js_whitespace) {
            next += 1;
        }
        if misread(root, start..end)
            || spans_node(root, "identifier", start..end) && misread(root, next..next + 1)
        {
            result.push(start..end);
        }
    }
    result
}
