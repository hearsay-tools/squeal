//! D36. Convert only the two supported extglobs. An unrecognised dialect is
//! *not* an empty matcher: it cannot vouch for a project's test universe.
use super::{format::trim_dir, items, text};
use squeal_json::{JsString, Value};
use squeal_policy::InputMatcher;

pub(crate) struct Patterns<'a> {
    cwd: &'a str,
    include: Vec<Glob>,
    exclude: Vec<Glob>,
}
impl<'a> Patterns<'a> {
    pub fn new(patterns: &'a Value) -> Option<Self> {
        if patterns["unsupported"].as_bool() == Some(true) {
            return None;
        }
        let dot = patterns["dot"].as_bool().unwrap_or(true);
        let compile = |list: &Value| {
            items(list)
                .iter()
                .map(|g| Glob::new(g.as_str()?, dot))
                .collect::<Option<Vec<_>>>()
        };
        patterns["include"].as_array()?;
        Some(Self {
            cwd: trim_dir(text(&patterns["cwd"])),
            include: compile(&patterns["include"])?,
            exclude: compile(&patterns["exclude"])?,
        })
    }
    pub fn matches(&self, path: &str) -> bool {
        let path = if self.cwd.is_empty() {
            path
        } else if let Some(p) = path
            .strip_prefix(self.cwd)
            .and_then(|p| p.strip_prefix('/'))
        {
            p
        } else {
            return false;
        };
        !path.is_empty()
            && self.include.iter().any(|g| g.matches(path))
            && !self.exclude.iter().any(|g| g.matches(path))
    }
}

pub(super) enum Glob {
    All(InputMatcher),
    NoDots(Vec<Vec<Segment>>),
}
pub(super) enum Segment {
    StarStar,
    Name(bool, InputMatcher),
}
fn exact(glob: &str) -> Option<InputMatcher> {
    if glob.starts_with('!') {
        return None;
    }
    InputMatcher::new([&JsString::from(glob)]).ok()
}
impl Glob {
    pub fn new(glob: &str, dot: bool) -> Option<Self> {
        let converted = convert(glob)?;
        if dot {
            return Some(Self::All(exact(&converted)?));
        }
        let stripped = converted.strip_prefix("./").unwrap_or(&converted);
        let mut alternatives = Vec::new();
        for expanded in expand(stripped)? {
            let mut segments = Vec::new();
            for s in expanded.split('/') {
                segments.push(if s == "**" {
                    Segment::StarStar
                } else {
                    Segment::Name(s.starts_with('.'), exact(s)?)
                });
            }
            alternatives.push(segments);
        }
        Some(Self::NoDots(alternatives))
    }
    pub fn matches(&self, path: &str) -> bool {
        match self {
            Glob::All(m) => m.matches(path),
            Glob::NoDots(alts) => alts.iter().any(|segments| matches_segments(segments, path)),
        }
    }
}

// Track every reachable path position. **/ consumes zero or more non-dot
// segments, whereas a trailing ** must consume at least one.
fn matches_segments(pattern: &[Segment], path: &str) -> bool {
    let parts = path.split('/').collect::<Vec<_>>();
    let mut at = vec![false; parts.len() + 1];
    at[0] = true;
    for (i, s) in pattern.iter().enumerate() {
        match s {
            Segment::StarStar => {
                let mut can_consume = false;
                for j in 0..parts.len() {
                    can_consume = (can_consume || at[j])
                        && !parts[j].starts_with('.')
                        && !parts[j].is_empty();
                    if i + 1 == pattern.len() {
                        at[j] = false;
                    } else {
                        at[j + 1] |= can_consume;
                    }
                }
                if i + 1 == pattern.len() {
                    return can_consume;
                }
            }
            Segment::Name(dot, m) => {
                for j in (0..parts.len()).rev() {
                    at[j + 1] =
                        at[j] && (*dot || !parts[j].starts_with('.')) && m.matches(parts[j]);
                }
                at[0] = false;
            }
        }
    }
    at[parts.len()]
}

fn rooted(s: &str) -> bool {
    s.starts_with('/')
        || (s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic())
}
fn convert(glob: &str) -> Option<String> {
    if glob.is_empty()
        || glob.starts_with('!')
        || glob.contains('\\')
        || glob.contains("[:")
        || glob.split('/').any(|p| p == "..")
        || glob.split(['{', ',', '(', '|', '!']).any(rooted)
    {
        return None;
    }
    let mut commas = Vec::new();
    let mut groups = Vec::new();
    let mut chars = glob.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '{' => commas.push(false),
            ',' => {
                if let Some(top) = commas.last_mut() {
                    *top = true;
                }
            }
            '}' if commas.pop() == Some(false) => return None,
            '.' if !commas.is_empty() && chars.peek() == Some(&'.') => return None,
            '[' if chars.peek() == Some(&'^') => {
                chars.next();
                out.push_str("[!");
                continue;
            }
            '?' | '@' if chars.peek() == Some(&'(') => {
                chars.next();
                groups.push(commas.len());
                out.push('{');
                if c == '?' {
                    out.push(',');
                }
                continue;
            }
            ')' => {
                groups.pop()?;
                out.push('}');
                continue;
            }
            '|' if groups.last() == Some(&commas.len()) => {
                out.push(',');
                continue;
            }
            '(' | '|' => return None,
            _ => (),
        }
        if groups.len() + commas.len() > 128 {
            return None;
        }
        out.push(c);
    }
    (groups.is_empty() && commas.is_empty()).then_some(out)
}

// Expand innermost brace groups first, with D36's bound per glob.
fn expand(glob: &str) -> Option<Vec<String>> {
    let mut pending = vec![glob.to_owned()];
    let mut expanded = Vec::new();
    while let Some(g) = pending.pop() {
        let Some(open) = g.rfind('{') else {
            expanded.push(g);
            continue;
        };
        let (body, tail) = g[open + 1..].split_once('}')?;
        for choice in body.split(',') {
            if pending.len() + expanded.len() >= 1024 {
                return None;
            }
            pending.push(format!("{}{choice}{tail}", &g[..open]));
        }
    }
    Some(expanded)
}
