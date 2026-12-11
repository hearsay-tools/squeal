//! Glob compiling as `src/core/keys/glob.ts` does it: whether a glob compiles, and the problem
//! when it does not (`globToRegExp` and `compileInputGlob`, `compiles` in `policy-node-test.ts`,
//! `compilesInputGlobs` in `policy.ts`), and the compiled form [`crate::glob_match`] matches.
//!
//! The compiler is ported to its regular-expression source, as [`Node`]s, because
//! `new RegExp(source, "s")` can still throw: in a character class a range whose ends are out of
//! order (`[z-a]`, or `[!-+]`, which becomes `[^/-+]`). Without the `u` flag a class compares
//! UTF-16 code units, so the source is built from code units, and the error quotes it.

use squeal_json::JsString;

use crate::text::js;

/// `compiles(globs)`: `None` when every glob compiles, else the problem with the first.
pub(crate) fn compiles<'a>(globs: impl IntoIterator<Item = &'a JsString>) -> Option<JsString> {
    globs
        .into_iter()
        .find_map(|glob| glob_to_regexp(glob).err())
        .map(cannot_use)
}

/// `compilesInputGlobs(globs)`: as [`compiles`], a leading `!` allowed (spec 018 D35).
pub(crate) fn compiles_input<'a>(
    globs: impl IntoIterator<Item = &'a JsString>,
) -> Option<JsString> {
    globs
        .into_iter()
        .find_map(|glob| compile_input_glob(glob).err())
        .map(cannot_use)
}

fn cannot_use(message: JsString) -> JsString {
    js!("has a glob Squeal cannot use: ", message)
}

const BANG: u16 = b'!' as u16;
const SLASH: u16 = b'/' as u16;
const STAR: u16 = b'*' as u16;
const OPEN: u16 = b'[' as u16;
const CLOSE: u16 = b']' as u16;
const BRACE: u16 = b'{' as u16;
const UNBRACE: u16 = b'}' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const DASH: u16 = b'-' as u16;
const CARET: u16 = b'^' as u16;

/// One piece of a compiled glob's source, between `^` and `$`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    /// One code unit, `\`-escaped in the source when the regular expression would read it.
    Unit(u16),
    /// `[^/]*`: `*`, or `**` that is not a whole segment.
    Segment,
    /// `[^/]`: `?`.
    SegmentUnit,
    /// `.+`: a trailing whole-segment `**`.
    Rest,
    /// `(?:.+/)?`: a whole-segment `**/`.
    Dirs,
    /// `[...]`: the class's source between the brackets.
    Class(Vec<u16>),
    /// `(?:a|b)`: `{a,b}`.
    Either(Vec<Vec<Node>>),
}

/// `compileInputGlob(glob)`: whether a leading `!` negates it, and its compiled pattern.
pub(crate) fn compile_input_glob(glob: &JsString) -> Result<(bool, Vec<Node>), JsString> {
    let units: Vec<u16> = glob.units().collect();
    if units.first() != Some(&BANG) {
        return glob_to_regexp(glob).map(|nodes| (false, nodes));
    }
    if units.len() == 1 {
        return Err(js!("squeal: negated input glob names no path: ", glob));
    }
    glob_to_regexp(&JsString::from_utf16(units[1..].to_vec())).map(|nodes| (true, nodes))
}

/// `globToRegExp(glob)`: the pattern when it compiles, else the error's message.
pub(crate) fn glob_to_regexp(glob: &JsString) -> Result<Vec<Node>, JsString> {
    let units: Vec<u16> = glob.units().collect();
    if units.first() == Some(&BANG) {
        return Err(js!("squeal: negated input glob is not supported: ", glob));
    }
    if units.first() == Some(&SLASH) {
        return Err(js!("squeal: input glob must be relative: ", glob));
    }
    let source = units.strip_prefix(&[b'.' as u16, SLASH]).unwrap_or(&units);
    let nodes = compile(source, glob)?;
    if all_classes(&nodes, &|body| class_ranges(body).is_some()) {
        return Ok(nodes);
    }
    let mut pattern = vec![CARET];
    write_source(&nodes, &mut pattern);
    Err(js!(
        "Invalid regular expression: /",
        JsString::from_utf16(pattern),
        "$/s: Range out of order in character class"
    ))
}

fn all_classes(nodes: &[Node], ok: &dyn Fn(&[u16]) -> bool) -> bool {
    nodes.iter().all(|node| match node {
        Node::Class(body) => ok(body),
        Node::Either(alternatives) => alternatives.iter().all(|alt| all_classes(alt, ok)),
        _ => true,
    })
}

/// The regular expression's source of `nodes`, as `compile` writes it.
fn write_source(nodes: &[Node], out: &mut Vec<u16>) {
    for node in nodes {
        match node {
            Node::Unit(u) => {
                if ".+^$()|\\{}]".encode_utf16().any(|special| special == *u) {
                    out.push(BACKSLASH);
                }
                out.push(*u);
            }
            Node::Segment => out.extend("[^/]*".encode_utf16()),
            Node::SegmentUnit => out.extend("[^/]".encode_utf16()),
            Node::Rest => out.extend(".+".encode_utf16()),
            Node::Dirs => out.extend("(?:.+/)?".encode_utf16()),
            Node::Class(body) => {
                out.push(OPEN);
                out.extend(body);
                out.push(CLOSE);
            }
            Node::Either(alternatives) => {
                out.extend("(?:".encode_utf16());
                for (n, alternative) in alternatives.iter().enumerate() {
                    if n > 0 {
                        out.push(b'|' as u16);
                    }
                    write_source(alternative, out);
                }
                out.push(b')' as u16);
            }
        }
    }
}

/// `compile`: the pattern of `glob`.
fn compile(glob: &[u16], original: &JsString) -> Result<Vec<Node>, JsString> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < glob.len() {
        let c = glob[i];
        if c == STAR {
            if glob.get(i + 1) == Some(&STAR) {
                let at_start = i == 0 || glob[i - 1] == SLASH;
                let at_end = i + 2 == glob.len() || glob[i + 2] == SLASH;
                if at_start && at_end {
                    // "**/" matches zero or more whole segments; a trailing "**" one or more.
                    out.push(if i + 2 == glob.len() {
                        Node::Rest
                    } else {
                        Node::Dirs
                    });
                    i += 3;
                    continue;
                }
            }
            out.push(Node::Segment);
            i += if glob.get(i + 1) == Some(&STAR) { 2 } else { 1 };
        } else if c == b'?' as u16 {
            out.push(Node::SegmentUnit);
            i += 1;
        } else if c == OPEN {
            let end = glob
                .get(i + 2..)
                .and_then(|rest| rest.iter().position(|&u| u == CLOSE))
                .map(|at| at + i + 2)
                .ok_or_else(|| js!("squeal: unclosed [ in input glob: ", original))?;
            let mut body = &glob[i + 1..end];
            let negated = body.first() == Some(&BANG);
            if negated {
                body = &body[1..];
            }
            let mut class: Vec<u16> = Vec::new();
            if negated {
                class.extend("^/".encode_utf16());
            }
            for &u in body {
                if u == BACKSLASH || u == CLOSE {
                    class.push(BACKSLASH);
                }
                class.push(u);
            }
            out.push(Node::Class(class));
            i = end + 1;
        } else if c == BRACE {
            let end = matching_brace(glob, i, original)?;
            let alternatives = split_top_level(&glob[i + 1..end])
                .into_iter()
                .map(|alternative| compile(alternative, original))
                .collect::<Result<_, _>>()?;
            out.push(Node::Either(alternatives));
            i = end + 1;
        } else {
            out.push(Node::Unit(c));
            i += 1;
        }
    }
    Ok(out)
}

fn matching_brace(glob: &[u16], open: usize, original: &JsString) -> Result<usize, JsString> {
    let mut depth = 0;
    for (i, &u) in glob.iter().enumerate().skip(open) {
        if u == BRACE {
            depth += 1;
        } else if u == UNBRACE {
            depth -= 1;
            if depth == 0 {
                return Ok(i);
            }
        }
    }
    Err(js!("squeal: unclosed { in input glob: ", original))
}

fn split_top_level(body: &[u16]) -> Vec<&[u16]> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0i32, 0);
    for (i, &u) in body.iter().enumerate() {
        if u == BRACE {
            depth += 1;
        } else if u == UNBRACE {
            depth -= 1;
        } else if u == b',' as u16 && depth == 0 {
            parts.push(&body[start..i]);
            start = i + 1;
        }
    }
    parts.push(&body[start..]);
    parts
}

/// A character class as irregexp reads it without the `u` flag: a leading `^` negates it, and
/// it holds the code units of its ranges (a single atom is a range of one).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Class {
    pub(crate) negated: bool,
    pub(crate) ranges: Vec<(u16, u16)>,
}

/// The class whose source between `[` and `]` is `body`; `None` when irregexp refuses it, a
/// range's ends out of code-unit order. The body's only escapes are `\\` and `\]`, each the
/// unit it escapes; `-` between two atoms makes a range, and is itself an atom first or last.
pub(crate) fn class_ranges(body: &[u16]) -> Option<Class> {
    let negated = body.first() == Some(&CARET);
    let mut atoms = if negated { &body[1..] } else { body };
    let next = |atoms: &mut &[u16]| -> Option<u16> {
        let (&first, rest) = atoms.split_first()?;
        if first == BACKSLASH {
            let (&escaped, rest) = rest.split_first()?;
            *atoms = rest;
            return Some(escaped);
        }
        *atoms = rest;
        Some(first)
    };
    let mut ranges = Vec::new();
    while let Some(from) = next(&mut atoms) {
        if atoms.first() == Some(&DASH) && atoms.len() > 1 {
            atoms = &atoms[1..];
            let to = next(&mut atoms).unwrap_or(from);
            if from > to {
                return None;
            }
            ranges.push((from, to));
        } else {
            ranges.push((from, from));
        }
    }
    Some(Class { negated, ranges })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(glob: &str) -> Option<String> {
        compiles([&JsString::from(glob)]).map(|p| p.to_string())
    }

    #[test]
    fn words_problems_as_typescript() {
        // `compiles([glob])` on Node 26.13.0 (2026-12-11).
        let p = "has a glob Squeal cannot use: ";
        let cases = [
            ("src/**/*.test.ts", None),
            ("[a-]", None),
            ("[^-!]", None),
            ("[\\-a]", None),
            (
                "[b-a]",
                Some(
                    "Invalid regular expression: /^[b-a]$/s: Range out of order in character class",
                ),
            ),
            (
                "[!-+]",
                Some(
                    "Invalid regular expression: /^[^/-+]$/s: Range out of order in character class",
                ),
            ),
            (
                "x/[a-\\]",
                Some(
                    "Invalid regular expression: /^x/[a-\\\\]$/s: Range out of order in character class",
                ),
            ),
            (
                "{a,[z-a]}",
                Some(
                    "Invalid regular expression: /^(?:a|[z-a])$/s: Range out of order in character class",
                ),
            ),
            (
                "😀[😀-a]",
                Some(
                    "Invalid regular expression: /^😀[😀-a]$/s: Range out of order in character class",
                ),
            ),
            ("{a", Some("squeal: unclosed { in input glob: {a")),
            ("[a", Some("squeal: unclosed [ in input glob: [a")),
            (
                "!x",
                Some("squeal: negated input glob is not supported: !x"),
            ),
            ("/x", Some("squeal: input glob must be relative: /x")),
        ];
        for (glob, message) in cases {
            assert_eq!(problem(glob), message.map(|m| format!("{p}{m}")), "{glob}");
        }
        assert_eq!(compiles_input([&JsString::from("!x")]), None);
        assert_eq!(
            compiles_input([&JsString::from("!")]).map(|p| p.to_string()),
            Some(format!("{p}squeal: negated input glob names no path: !"))
        );
    }
}
