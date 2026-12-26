//! Which folders an `inputs` list has to look into for files that git does not list (032-717).
//! Git names an ignored folder, not what is in it. A glob reaches it only by what comes before
//! its first `**`: `dist/**` names `dist`, and `**/*.json` names no folder.

use squeal_json::JsString;

use crate::glob::{Node, compile_input_glob};
use crate::glob_match::{Automaton, SLASH, build, build_near};

const PACKAGES: &str = "node_modules";

#[derive(Debug, Clone)]
struct Glob {
    negated: bool,
    /// The glob has the name itself. A `*` never goes into an install.
    packages: bool,
    /// It takes all that is below a folder.
    whole: bool,
    near: Automaton,
    all: Automaton,
}

#[derive(Debug, Clone)]
pub struct InputReach(Vec<Glob>);

impl InputReach {
    pub fn new<'a>(globs: impl IntoIterator<Item = &'a JsString>) -> Result<Self, JsString> {
        let glob = |glob: &'a JsString| {
            let (negated, nodes) = compile_input_glob(glob)?;
            Ok(Glob {
                negated,
                packages: glob.to_string_lossy().contains(PACKAGES),
                whole: matches!(nodes.last(), Some(Node::Rest)),
                near: build_near(&nodes),
                all: build(&nodes),
            })
        };
        globs
            .into_iter()
            .map(glob)
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Whether a glob names this ignored file, or a folder on its way.
    pub fn names(&self, path: &str) -> bool {
        self.any(path, |glob, file, below| {
            glob.near.matches(file) || glob.near.alive(below)
        })
    }

    /// Whether a file somewhere below this folder can match.
    pub fn opens(&self, dir: &str) -> bool {
        let last = self.0.iter().rposition(|glob| !glob.negated);
        let below = units(&format!("{dir}/x"));
        let closed = |glob: &Glob| glob.whole && glob.all.matches(&below);
        !self.0[last.map_or(0, |i| i + 1)..].iter().any(closed)
            && self.any(dir, |glob, _, below| glob.all.alive(below))
    }

    /// Whether this file is an input: the last glob that matches decides.
    pub fn takes(&self, file: &str) -> bool {
        let file = units(file);
        let last = self.0.iter().rfind(|glob| glob.all.matches(&file));
        last.is_some_and(|glob| !glob.negated)
    }

    fn any(&self, path: &str, reaches: impl Fn(&Glob, &[u16], &[u16]) -> bool) -> bool {
        let packages = path.split('/').any(|name| name == PACKAGES);
        let mut below = units(path);
        below.push(SLASH);
        let globs = self
            .0
            .iter()
            .filter(|g| !g.negated && (g.packages || !packages));
        globs
            .into_iter()
            .any(|g| reaches(g, &below[..below.len() - 1], &below))
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach(globs: &[&str]) -> InputReach {
        let globs: Vec<JsString> = globs.iter().map(|&g| JsString::from(g)).collect();
        InputReach::new(&globs).unwrap()
    }

    #[test]
    fn a_glob_names_a_folder_before_its_first_double_star() {
        for (glob, path, want) in [
            ("dist/**", "dist", true),
            ("./dist/**/*.js", "dist", true),
            ("packages/*/dist/**", "packages/a/dist", true),
            ("packages/*/dist/**", "packages", true),
            ("{dist,out/x}/**", "out/x", true),
            ("local/a.txt", "local", true),
            ("local/a.txt", "local/a.txt", true),
            ("conf/*.local.json", "conf/a.local.json", true),
            ("conf/*.local.json", "conf/a.json", false),
            ("dist/**", "dis", false),
            ("dist/**", "distant", false),
            ("dist/**", "dist/cache", false),
            ("**/*.json", "a.json", false),
            ("**/dist/**", "dist", false),
            ("**", "dist", false),
            ("!dist/**", "dist", false),
            ("*/dist/**", "a", true),
            ("*/dist/**", "node_modules", false),
            ("node_modules/a/**", "node_modules", true),
        ] {
            assert_eq!(reach(&[glob]).names(path), want, "{glob} {path}");
        }
    }

    #[test]
    fn the_last_glob_that_matches_takes_a_file_or_not() {
        let globs = reach(&["dist/**", "!**/*.map", "dist/keep.map"]);
        for (file, want) in [
            ("dist/a/b.js", true),
            ("dist/a.map", false),
            ("dist/keep.map", true),
            ("src/a.js", false),
        ] {
            assert_eq!(globs.takes(file), want, "{file}");
        }
    }

    #[test]
    fn it_opens_no_folder_where_nothing_can_match() {
        for (globs, dir, want) in [
            (&["dist/**"][..], "dist/a/b", true),
            (&["dist/**"], "dist/node_modules", false),
            (&["*/dist/**"], "a", true),
            (&["*/dist/**"], "a/src", false),
            (&["dist/*.js"], "dist", true),
            (&["dist/*.js"], "dist/a", false),
            (&["dist/**", "!dist/cache/**"], "dist/cache", false),
            (&["dist/**", "!dist/cache/**"], "dist/cache/a", false),
            (&["dist/**", "!dist/cache/**"], "dist", true),
            (&["dist/**", "!dist/**/*.map"], "dist/cache", true),
            (
                &["dist/**", "!dist/cache/**", "dist/cache/a"],
                "dist/cache",
                true,
            ),
        ] {
            assert_eq!(reach(globs).opens(dir), want, "{globs:?} {dir}");
        }
    }
}
