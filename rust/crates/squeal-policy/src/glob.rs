//! Whether a glob compiles, and the problem when it does not (`globToRegExp` and
//! `compileInputGlob` in `src/core/keys/glob.ts`, `compiles` in `policy-node-test.ts`,
//! `compilesInputGlobs` in `policy.ts`).
//!
//! The policy keeps the glob text; only the verdict is needed. The compiler is ported to its
//! regular-expression source, because `new RegExp(source, "s")` can still throw: in a
//! character class a range whose ends are out of order (`[z-a]`, or `[!-+]`, which becomes
//! `[^/-+]`). Without the `u` flag a class compares UTF-16 code units, so the source is built
//! from code units, and the error quotes it.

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

fn compile_input_glob(glob: &JsString) -> Result<(), JsString> {
    let units: Vec<u16> = glob.units().collect();
    if units.first() != Some(&BANG) {
        return glob_to_regexp(glob);
    }
    if units.len() == 1 {
        return Err(js!("squeal: negated input glob names no path: ", glob));
    }
    glob_to_regexp(&JsString::from_utf16(units[1..].to_vec()))
}

/// `globToRegExp(glob)`: `Ok` when it compiles, else the error's message.
fn glob_to_regexp(glob: &JsString) -> Result<(), JsString> {
    let units: Vec<u16> = glob.units().collect();
    if units.first() == Some(&BANG) {
        return Err(js!("squeal: negated input glob is not supported: ", glob));
    }
    if units.first() == Some(&SLASH) {
        return Err(js!("squeal: input glob must be relative: ", glob));
    }
    let source = units.strip_prefix(&[b'.' as u16, SLASH]).unwrap_or(&units);
    let mut classes = Vec::new();
    let compiled = compile(source, glob, &mut classes)?;
    if classes.iter().all(|class| in_order(class)) {
        return Ok(());
    }
    let mut pattern = JsString::from("^");
    pattern.push_js(&JsString::from_utf16(compiled));
    Err(js!(
        "Invalid regular expression: /",
        pattern,
        "$/s: Range out of order in character class"
    ))
}

/// `compile`: the source for `glob`, each character class's body pushed to `classes`.
fn compile(
    glob: &[u16],
    original: &JsString,
    classes: &mut Vec<Vec<u16>>,
) -> Result<Vec<u16>, JsString> {
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < glob.len() {
        let c = glob[i];
        if c == STAR {
            if glob.get(i + 1) == Some(&STAR) {
                let at_start = i == 0 || glob[i - 1] == SLASH;
                let at_end = i + 2 == glob.len() || glob[i + 2] == SLASH;
                if at_start && at_end {
                    out.extend(
                        if i + 2 == glob.len() {
                            ".+"
                        } else {
                            "(?:.+/)?"
                        }
                        .encode_utf16(),
                    );
                    i += 3;
                    continue;
                }
            }
            out.extend("[^/]*".encode_utf16());
            i += if glob.get(i + 1) == Some(&STAR) { 2 } else { 1 };
        } else if c == b'?' as u16 {
            out.extend("[^/]".encode_utf16());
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
            out.push(OPEN);
            out.extend(&class);
            out.push(CLOSE);
            classes.push(class);
            i = end + 1;
        } else if c == BRACE {
            let end = matching_brace(glob, i, original)?;
            out.extend("(?:".encode_utf16());
            for (n, alternative) in split_top_level(&glob[i + 1..end]).into_iter().enumerate() {
                if n > 0 {
                    out.push(b'|' as u16);
                }
                out.extend(compile(alternative, original, classes)?);
            }
            out.push(b')' as u16);
            i = end + 1;
        } else {
            if ".+^$()|\\{}]".encode_utf16().any(|special| special == c) {
                out.push(BACKSLASH);
            }
            out.push(c);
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

/// Whether irregexp, without the `u` flag, accepts a class with this body (between `[` and
/// `]`): every range's ends in code-unit order. The body's only escapes are `\\` and `\]`.
fn in_order(body: &[u16]) -> bool {
    let mut atoms = body.strip_prefix(&[b'^' as u16]).unwrap_or(body);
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
    while let Some(from) = next(&mut atoms) {
        if atoms.first() == Some(&(b'-' as u16)) && atoms.len() > 1 {
            atoms = &atoms[1..];
            let to = next(&mut atoms).unwrap_or(from);
            if from > to {
                return false;
            }
        }
    }
    true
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
