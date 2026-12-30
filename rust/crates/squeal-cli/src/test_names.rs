//! 032-1184, like `retry-unlisted.ts`: a name is evidence a user asked for a
//! test, never evidence the runner listed it. Only consult after an inventory miss.
use regex::Regex;
use squeal_json::Value;
use squeal_policy::{InputMatcher, status::vitest_detected};
use std::{
    cell::OnceCell,
    path::{Path, PathBuf},
    sync::LazyLock,
};

struct Project {
    cwd: PathBuf,
    include: InputMatcher,
    exclude: InputMatcher,
}

impl Project {
    fn includes(&self, path: &str, check_exclude: bool) -> bool {
        let Ok(rel) = Path::new(path).strip_prefix(&self.cwd) else {
            return false;
        };
        let rel = rel.to_string_lossy();
        self.include.matches(&rel) && !(check_exclude && self.exclude.matches(&rel))
    }
}

pub(crate) struct TestNames<'a> {
    root: &'a Path,
    projects: Vec<Project>,
    vitest_exclude: InputMatcher,
    vitest: OnceCell<bool>,
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn matcher(globs: &Value) -> InputMatcher {
    InputMatcher::new(list(globs).iter().filter_map(Value::as_js_str))
        .expect("settled project globs")
}

impl<'a> TestNames<'a> {
    pub fn new(root: &'a Path, policy: &Value) -> Self {
        // Jest left out as in stable (011-452). A configured Jest project
        // still prevents assuming Vitest runs by default.
        let projects = list(&policy["nodeTest"])
            .iter()
            .chain(list(&policy["pytest"]))
            .map(|p| Project {
                cwd: squeal_store::layout::normalize(Path::new(p["cwd"].as_str().unwrap_or(""))),
                include: matcher(&p["include"]),
                exclude: matcher(&p["exclude"]),
            })
            .collect::<Vec<_>>();
        let vitest = if projects.is_empty() && list(&policy["jest"]).is_empty() {
            OnceCell::from(true)
        } else {
            OnceCell::new()
        };
        Self {
            root,
            projects,
            vitest_exclude: matcher(&policy["vitest"]["exclude"]),
            vitest,
        }
    }

    fn vitest(&self) -> bool {
        *self.vitest.get_or_init(|| vitest_detected(self.root))
    }

    /// Includes count even if an exclusion keeps the named file out.
    pub fn test(&self, path: &str) -> bool {
        // Vitest's default **/*.{test,spec}.?(c|m)[jt]s?(x).
        static VITEST: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\.(?:test|spec)\.[cm]?[jt]sx?$").unwrap());
        self.projects.iter().any(|p| p.includes(path, false))
            || (VITEST.is_match(path) || self.vitest_exclude.matches(path)) && self.vitest()
    }

    /// Exclusions cannot wait for discovery. Only Vitest knows its config's include.
    pub fn may_list(&self, path: &str) -> bool {
        self.projects.iter().any(|p| p.includes(path, true))
            || !self.vitest_exclude.matches(path) && self.vitest()
    }
}
