//! `createInputMatcher` (`src/core/keys/glob.ts`): a predicate over one ordered glob list.
//!
//! TypeScript tests a path with `new RegExp("^" + source + "$", "s")`, no `u` flag: every atom,
//! `.` and each class, reads one UTF-16 code unit, and `.` reads any, a newline too. The pattern
//! here is the same source ([`crate::glob::Node`]) run as an automaton over the path's code
//! units, so an astral character is two units (`?` does not match it, `??` does) and a lone
//! surrogate is one. The source has no back-reference or look-around, so whether it matches
//! does not depend on the order a backtracking engine tries it in: the automaton answers what
//! irregexp answers. Each class is read as irregexp reads it ([`crate::glob::class_ranges`]):
//! `[^...]` from a glob's `[^...]` negates as `[!...]` does, `[^]` matches any unit.

use squeal_json::JsString;

use crate::glob::{Class, Node, class_ranges, compile_input_glob};

pub(crate) const SLASH: u16 = b'/' as u16;

/// One glob list compiled: the last glob that matches a path decides (spec 018 D35).
#[derive(Debug, Clone)]
pub struct InputMatcher {
    globs: Vec<(bool, Automaton)>,
}

impl InputMatcher {
    /// `createInputMatcher(globs)`; the error is the first glob's that does not compile, as the
    /// TypeScript throws it. The loader has left out every glob that does not compile.
    pub fn new<'a>(globs: impl IntoIterator<Item = &'a JsString>) -> Result<Self, JsString> {
        let globs = globs
            .into_iter()
            .map(|glob| compile_input_glob(glob).map(|(negated, nodes)| (negated, build(&nodes))))
            .collect::<Result<_, _>>()?;
        Ok(Self { globs })
    }

    /// Whether the worktree-relative `path` matches.
    pub fn matches(&self, path: &str) -> bool {
        let units: Vec<u16> = path.encode_utf16().collect();
        self.matches_units(&units)
    }

    /// Same decision as `matches_units`, also naming the globs that selected
    /// this path or removed it from the selection so far (018 D35).
    pub fn trace(&self, path: &[u16], mut hit: impl FnMut(usize)) -> bool {
        let mut selected = false;
        for (index, (negative, glob)) in self.globs.iter().enumerate() {
            if (!negative || selected) && glob.matches(path) {
                hit(index);
                selected = !negative;
            }
        }
        selected
    }

    /// [`Self::matches`] over a path's UTF-16 code units, a lone surrogate among them.
    pub fn matches_units(&self, path: &[u16]) -> bool {
        // A list without `!` matches a path any glob matches; with one, the last match decides.
        self.globs
            .iter()
            .rev()
            .find(|(_, automaton)| automaton.matches(path))
            .is_some_and(|(negated, _)| !negated)
    }
}

#[derive(Debug, Clone)]
enum Step {
    Unit(u16),
    Class(Class),
    /// `.` with the `s` flag.
    Any,
    Split(usize, usize),
    Jump(usize),
    Match,
}

#[derive(Debug, Clone)]
pub(crate) struct Automaton {
    steps: Vec<Step>,
}

fn not_slash() -> Step {
    Step::Class(Class {
        negated: true,
        ranges: vec![(SLASH, SLASH)],
    })
}

pub(crate) fn build(nodes: &[Node]) -> Automaton {
    automaton(nodes, false)
}

/// It ends at each whole-segment `**`: nothing goes past one.
pub(crate) fn build_near(nodes: &[Node]) -> Automaton {
    automaton(nodes, true)
}

fn automaton(nodes: &[Node], near: bool) -> Automaton {
    let mut steps = Vec::new();
    emit(nodes, &mut steps, near);
    steps.push(Step::Match);
    Automaton { steps }
}

fn emit(nodes: &[Node], steps: &mut Vec<Step>, near: bool) {
    for node in nodes {
        let at = steps.len();
        match node {
            Node::Unit(u) => steps.push(Step::Unit(*u)),
            Node::SegmentUnit => steps.push(not_slash()),
            Node::Segment => {
                steps.extend([Step::Split(at + 1, at + 3), not_slash(), Step::Jump(at)]);
            }
            Node::Rest | Node::Dirs if near => steps.push(Step::Class(Class {
                negated: false,
                ranges: vec![],
            })),
            Node::Rest => steps.extend([Step::Any, Step::Split(at, at + 2)]),
            Node::Dirs => steps.extend([
                Step::Split(at + 1, at + 4),
                Step::Any,
                Step::Split(at + 1, at + 3),
                Step::Unit(SLASH),
            ]),
            Node::Class(body) => {
                // `glob_to_regexp` refused every class irregexp refuses.
                let class = class_ranges(body).expect("a class the compiler accepted");
                steps.push(Step::Class(class));
            }
            Node::Either(alternatives) => {
                let mut jumps = Vec::new();
                for (n, alternative) in alternatives.iter().enumerate() {
                    let last = n + 1 == alternatives.len();
                    let split = steps.len();
                    if !last {
                        steps.push(Step::Split(split + 1, 0));
                    }
                    emit(alternative, steps, near);
                    if !last {
                        jumps.push(steps.len());
                        steps.push(Step::Jump(0));
                        let next = steps.len();
                        steps[split] = Step::Split(split + 1, next);
                    }
                }
                let end = steps.len();
                for jump in jumps {
                    steps[jump] = Step::Jump(end);
                }
            }
        }
    }
}

impl Automaton {
    /// Whether the whole of `input` matches.
    pub(crate) fn matches(&self, input: &[u16]) -> bool {
        (self.read(input).iter()).any(|&pc| matches!(self.steps[pc], Step::Match))
    }

    /// Whether a longer input can match.
    pub(crate) fn alive(&self, input: &[u16]) -> bool {
        (self.read(input).iter()).any(|&pc| !matches!(self.steps[pc], Step::Match))
    }

    /// The steps reached after each unit, as a set.
    fn read(&self, input: &[u16]) -> Vec<usize> {
        let mut current = Vec::new();
        let mut seen = vec![usize::MAX; self.steps.len()];
        self.add(&mut current, &mut seen, 0, 0);
        for (at, &unit) in input.iter().enumerate() {
            let mut next = Vec::new();
            for &pc in &current {
                let reads = match &self.steps[pc] {
                    Step::Unit(u) => *u == unit,
                    Step::Class(class) => in_class(class, unit),
                    Step::Any => true,
                    _ => false,
                };
                if reads {
                    self.add(&mut next, &mut seen, pc + 1, at + 1);
                }
            }
            if next.is_empty() {
                return next;
            }
            current = next;
        }
        current
    }

    /// `pc` and every step it reaches without reading, once per position.
    fn add(&self, set: &mut Vec<usize>, seen: &mut [usize], pc: usize, position: usize) {
        if seen[pc] == position {
            return;
        }
        seen[pc] = position;
        match self.steps[pc] {
            Step::Split(a, b) => {
                self.add(set, seen, a, position);
                self.add(set, seen, b, position);
            }
            Step::Jump(to) => self.add(set, seen, to, position),
            _ => set.push(pc),
        }
    }
}

fn in_class(class: &Class, unit: u16) -> bool {
    let inside = class
        .ranges
        .iter()
        .any(|&(from, to)| from <= unit && unit <= to);
    inside != class.negated
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matcher(globs: &[&str]) -> InputMatcher {
        let globs: Vec<JsString> = globs.iter().map(|&g| JsString::from(g)).collect();
        InputMatcher::new(&globs).unwrap()
    }

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn matches_as_javascript_regexp() {
        // `createInputMatcher([glob])(path)` on Node 26.13.0 (2026-12-11).
        let cases: &[(&str, &str, bool)] = &[
            ("src/**/*.test.ts", "src/a.test.ts", true),
            ("src/**/*.test.ts", "src/x/y/a.test.ts", true),
            ("src/**/*.test.ts", "src/a/test.ts", false),
            ("src/**", "src", false),
            ("src/**", "src/a/b", true),
            ("**", "a\nb", true),
            ("a/**/b", "a/b", true),
            ("a**b", "a/b", false),
            ("a**b", "axxb", true),
            ("?", "😀", false),
            ("??", "😀", true),
            ("[!a]", "/", false),
            ("[!a]", "b", true),
            ("[^a]", "/", true),
            ("[^]", "/", true),
            ("[!-x]", "a", false),
            ("[!-x]", "~", true),
            ("[a-c]x", "bx", true),
            ("[a-]", "-", true),
            ("[]a]", "]", true),
            ("[\\]", "\\", true),
            ("{a,b{c,d}}.ts", "bd.ts", true),
            ("{a,}x", "x", true),
            ("./a.ts", "a.ts", true),
            ("a.ts", "aXts", false),
            ("(a)|b", "(a)|b", true),
            ("x$^+", "x$^+", true),
            ("[😀]", "😀", false),
            ("[a-😀]", "\u{e001}", false),
            ("[a-😀]", "b", true),
        ];
        for &(glob, path, want) in cases {
            assert_eq!(matcher(&[glob]).matches(path), want, "{glob} on {path:?}");
        }
    }

    #[test]
    fn a_class_reads_code_units() {
        // `[😀]` is the class of the two surrogates: each alone matches, the pair is two atoms.
        let m = matcher(&["[😀]"]);
        assert!(m.matches_units(&[0xd83d]) && m.matches_units(&[0xde00]));
        assert!(matcher(&["[a-😀]"]).matches_units(&[0xde00]));
        assert!(matcher(&["?"]).matches_units(&[0xd800]));
        assert!(matcher(&["*"]).matches_units(&units("a\u{0}b")));
    }

    #[test]
    fn the_last_matching_glob_decides() {
        let m = matcher(&["src/**", "!src/gen/**", "src/gen/keep.ts"]);
        assert!(m.matches("src/a.ts"));
        assert!(!m.matches("src/gen/b.ts"));
        assert!(m.matches("src/gen/keep.ts"));
        assert!(!matcher(&["!a"]).matches("a") && !matcher(&["!a"]).matches("b"));
        assert!(!matcher(&[]).matches(""));
    }

    #[test]
    fn a_glob_that_does_not_compile_is_the_error() {
        let bad = [JsString::from("a"), JsString::from("[z-a]")];
        assert_eq!(
            InputMatcher::new(&bad).unwrap_err().to_string(),
            "Invalid regular expression: /^[z-a]$/s: Range out of order in character class"
        );
    }
}
