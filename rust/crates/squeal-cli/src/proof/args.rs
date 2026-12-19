use crate::code::relative;
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub(super) struct Args {
    pub files: Vec<String>,
    pub base: String,
    pub case: Option<String>,
    pub json: bool,
    pub timeout: i64,
    pub repeat: i64,
    pub env: Vec<(String, Option<String>)>,
    pub without: Vec<String>,
    pub keep: Vec<String>,
    pub with: Vec<String>,
    pub source: Vec<String>,
    pub red_errors: Vec<String>,
}
impl Args {
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let mut a = Self {
            timeout: 600,
            repeat: 1,
            ..Default::default()
        };
        let mut it = words.iter();
        let mut single = HashMap::new();
        while let Some(w) = it.next() {
            if w == "--json" {
                a.json = true;
                continue;
            }
            if !w.starts_with("--") {
                a.files.push(w.clone());
                continue;
            }
            let (flag, inline) = w
                .split_once('=')
                .map_or((w.as_str(), None), |(f, v)| (f, Some(v)));
            let dest = match flag {
                "--with" => Some(&mut a.with),
                "--source" => Some(&mut a.source),
                "--red-error" => Some(&mut a.red_errors),
                "--without" => Some(&mut a.without),
                "--home-keep" => Some(&mut a.keep),
                "--base" | "--case" | "--timeout" | "--repeat" | "--env" => None,
                _ => return Err(format!("unknown option \"{w}\"")),
            };
            let value = inline
                .or_else(|| {
                    it.next()
                        .map(String::as_str)
                        .filter(|v| !v.starts_with("--"))
                })
                .ok_or_else(|| format!("{flag} needs a value"))?;
            if let Some(list) = dest {
                list.push(value.into())
            } else if flag == "--env" {
                let Some((name, v)) = value.split_once('=').filter(|(k, _)| {
                    !k.is_empty()
                        && k.bytes().enumerate().all(|(i, b)| {
                            b == b'_' || b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit()
                        })
                }) else {
                    return Err(format!(
                        "--env takes NAME=value, or NAME= to unset it; not \"{value}\""
                    ));
                };
                if a.env.iter().any(|(n, _)| n == name) {
                    return Err(format!("--env {name} is given twice"));
                }
                a.env.push((name.into(), (!v.is_empty()).then(|| v.into())));
            } else if single.insert(flag, value).is_some() {
                return Err(format!("{flag} is given twice"));
            }
        }
        a.base = single
            .remove("--base")
            .filter(|s| !s.is_empty())
            .ok_or("--base needs a commit")?
            .into();
        if a.files.is_empty() {
            return Err("name at least one test file".into());
        }
        a.case = single.remove("--case").map(String::from);
        match a.case.as_deref() {
            Some("dependency") if !a.conditioned() => {
                return Err(
                    "--case dependency needs a condition: --env NAME=[value] or --without <path>"
                        .into(),
                );
            }
            None | Some("source" | "test" | "dependency") => (),
            _ => return Err("--case takes source, dependency or test".into()),
        }
        let whole = |s: &str| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n > 0 && n.to_string() == s)
        };
        if let Some(s) = single.remove("--timeout") {
            a.timeout = whole(s).ok_or("--timeout takes whole seconds above 0")?
        }
        if let Some(s) = single.remove("--repeat") {
            a.repeat = whole(s)
                .filter(|n| *n <= 100)
                .ok_or("--repeat takes a whole number from 1 to 100")?
        }
        if a.red_errors.iter().any(String::is_empty) {
            return Err("--red-error needs a text".into());
        }
        Ok(a)
    }
    pub fn conditioned(&self) -> bool {
        !self.env.is_empty() || !self.without.is_empty()
    }
    pub fn locate(&mut self, root: &Path, cwd: &Path) -> Result<(), String> {
        let placed = |names: &[String]| -> Result<Vec<String>, String> {
            let mut out = vec![];
            for name in names {
                let p = relative(root, cwd, name);
                if outside(&p) || p.is_empty() {
                    return Err(format!("{name} lies outside {}", root.display()));
                }
                if !out.contains(&p) {
                    out.push(p)
                }
            }
            Ok(out)
        };
        self.files = placed(&self.files)?;
        self.with = placed(&self.with)?;
        self.source = placed(&self.source)?;
        self.with.retain(|p| !self.files.contains(p));
        self.source.retain(|p| !self.files.contains(p));
        if let Some(p) = self.with.iter().find(|p| self.source.contains(p)) {
            return Err(format!(
                "{p} is given with --with and --source: it is test code or product code, not both"
            ));
        }
        Ok(())
    }
    pub fn test_side(&self, path: &str) -> bool {
        if self.source.iter().any(|s| s == path) {
            return false;
        }
        if self.files.iter().chain(&self.with).any(|s| s == path) {
            return true;
        }
        let mut parts = path.rsplit('/');
        let name = parts.next().unwrap();
        parts.any(|dir| {
            matches!(
                dir,
                "test"
                    | "tests"
                    | "__tests__"
                    | "spec"
                    | "specs"
                    | "__mocks__"
                    | "fixtures"
                    | "__fixtures__"
                    | "__snapshots__"
                    | "testdata"
            )
        }) || name.contains(".test.")
            || name.contains(".spec.")
            || name.contains("_test.")
            || name.starts_with("test_") && name.ends_with(".py")
    }
}
pub fn outside(p: &str) -> bool {
    p == ".." || p.starts_with("../") || p.starts_with('/')
}
