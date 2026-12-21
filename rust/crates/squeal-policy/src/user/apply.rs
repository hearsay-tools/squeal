//! `merge` of `config-file.ts` for the user config's shape, over valid text instead of a parsed
//! tree ([`Cursor`]). The same [`SHAPE`], leaves, problem texts and key order as
//! [`crate::merge`]; only the walk differs, so a large or deeply nested file is read in linear
//! time with no recursion beyond the shape's two levels.
//!
//! A leaf sees a scalar as its [`Value`]. Every leaf of this shape refuses an array or object
//! (`capacity.projects` refuses an array), so a container is given to its leaf as an empty one of
//! its kind for the expected text, and the problem quotes the real value ([`stringify`]). An
//! object for `capacity.projects` is read entry by entry ([`super::projects`]).

use squeal_json::{JsString, Value};

use super::SHAPE;
use super::cursor::{Cursor, Kind};
use super::projects::{Projects, projects};
use super::stringify::stringify;
use crate::merge::{Rule, Shape, Verdict, unknown_key};
use crate::text::js;

/// What the file sets, after the shape's rules.
#[derive(Default)]
pub(super) struct Applied {
    pub problems: Vec<JsString>,
    /// The values each leaf kept, by path: `capacity.hostSlots`, `capacity.backgroundShare`,
    /// `capacity.groupSlotScope`, `runner.hostIdleMinutes`.
    pub kept: Vec<(JsString, Value)>,
    pub projects: Projects,
}

impl Applied {
    /// The value kept at `path`, the last one set.
    pub(super) fn kept(&self, path: &str) -> Option<&Value> {
        self.kept
            .iter()
            .rev()
            .find(|(at, _)| *at == path)
            .map(|(_, value)| value)
    }
}

/// The object at `at` of valid `source` over the shape.
pub(super) fn apply(source: &str, at: usize) -> Applied {
    let cursor = Cursor::new(source);
    let mut out = Applied::default();
    walk(&cursor, at, SHAPE, &JsString::new(), &mut out);
    out
}

fn walk(cursor: &Cursor<'_>, at: usize, shape: Shape, prefix: &JsString, out: &mut Applied) {
    for (key, value) in cursor.members(at) {
        let path = js!(prefix, key);
        let kind = cursor.kind(value);
        match shape.iter().find(|(name, _)| key == *name) {
            None => out.problems.push(unknown_key(&path)),
            Some((_, Rule::Shape(nested))) if kind == Kind::Object => {
                walk(cursor, value, nested, &js!(path, "."), out);
            }
            Some((_, Rule::Shape(_))) => out.problems.push(js!(
                "\"",
                path,
                "\" must be an object, got ",
                stringify(cursor.source(), value)
            )),
            Some((_, Rule::Leaf(_))) if kind == Kind::Object && path == "capacity.projects" => {
                out.projects = projects(cursor, value, &mut out.problems);
            }
            Some((_, Rule::Leaf(leaf))) => {
                let seen = match kind {
                    Kind::Scalar => cursor.scalar(value),
                    Kind::Array => Value::Array(Vec::new()),
                    Kind::Object => Value::Object(squeal_json::Object::new()),
                };
                match leaf(&seen) {
                    Verdict::Fits => out.kept.push((path, seen)),
                    Verdict::Problem(problem) => out.problems.push(js!("\"", path, "\" ", problem)),
                    Verdict::Expected(expected) => out.problems.push(js!(
                        "\"",
                        path,
                        "\" must be ",
                        expected,
                        ", got ",
                        stringify(cursor.source(), value)
                    )),
                    // Only `capacity.projects` keeps a part, and it is read above.
                    Verdict::Kept(_, problems) => out.problems.extend(problems),
                }
            }
        }
    }
}
