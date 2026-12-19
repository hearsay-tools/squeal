use std::path::{Path, PathBuf};
pub const USAGE: &str = "squeal code --base <ref> [<path>...] [--test <file>...] [--group <name>...] [--parts <dir|file>...] [--timeout <seconds>] [--exceptions <file>] [--narrow] [--rerun-stored-failures] [--json]";
#[derive(Default)]
pub struct Args {
    pub base: String,
    pub paths: Vec<String>,
    pub tests: Vec<String>,
    pub groups: Vec<String>,
    pub parts: Vec<PathBuf>,
    pub exceptions: Option<String>,
    pub seconds: i64,
    pub json: bool,
    pub narrow: bool,
    pub rerun: bool,
}
impl Args {
    pub fn parse(words: &[String], cwd: &Path) -> Result<Self, String> {
        let mut a = Self {
            seconds: 600,
            ..Default::default()
        };
        let mut it = words.iter().peekable();
        while let Some(w) = it.next() {
            let (flag, inline) = w
                .split_once('=')
                .map_or((w.as_str(), None), |(f, v)| (f, Some(v.to_owned())));
            let take = || it.next_if(|s| !s.starts_with("--")).cloned();
            match flag {
                "--told" | "--changed" => {
                    return Err(format!(
                        "--base does not combine with {flag}: each chooses the functions another way"
                    ));
                }
                "--base" | "--exceptions" | "--timeout" => {
                    let v = inline.or_else(take).unwrap_or_default();
                    match flag {
                        "--base" if v.is_empty() => return Err("--base names no ref".into()),
                        "--base" if !a.base.is_empty() => {
                            return Err("--base is given twice".into());
                        }
                        "--base" => a.base = v,
                        "--exceptions" if v.is_empty() => {
                            return Err("--exceptions names no file".into());
                        }
                        "--exceptions" if a.exceptions.is_some() => {
                            return Err("--exceptions is given twice".into());
                        }
                        "--exceptions" => a.exceptions = Some(v),
                        _ => {
                            a.seconds = v
                                .parse()
                                .ok()
                                .filter(|n: &i64| *n > 0 && n.to_string() == v)
                                .ok_or("--timeout takes whole seconds above 0")?
                        }
                    }
                }
                "--group" | "--test" | "--parts" => {
                    let values =
                        inline.map_or_else(|| std::iter::from_fn(take).collect(), |s| vec![s]);
                    if values.is_empty() || values.iter().any(String::is_empty) {
                        return Err(format!(
                            "{flag} names no {}",
                            match flag {
                                "--group" => "check group",
                                "--test" => "file",
                                _ => "directory",
                            }
                        ));
                    }
                    match flag {
                        "--group" => a.groups.extend(values),
                        "--test" => a.tests.extend(values),
                        _ => a.parts.extend(values.iter().map(|s| cwd.join(s))),
                    }
                }
                _ if w == "--json" => a.json = true,
                _ if w == "--narrow" => a.narrow = true,
                _ if w == "--rerun-stored-failures" => a.rerun = true,
                _ if w.starts_with("--") => return Err(format!("unknown option \"{w}\"")),
                _ => a.paths.push(w.clone()),
            }
        }
        Ok(a)
    }
    pub fn locate(&mut self, root: &Path, cwd: &Path) -> Result<(), String> {
        for p in self.paths.iter_mut().chain(&mut self.tests) {
            let rel = crate::code::relative(root, cwd, p);
            if rel == ".." || rel.starts_with("../") {
                return Err(format!(
                    "\"{p}\" is outside the worktree {}",
                    root.display()
                ));
            }
            *p = rel;
        }
        Ok(())
    }
    pub fn includes(&self, path: &str) -> bool {
        self.paths.is_empty() || self.paths.iter().any(|p| Path::new(path).starts_with(p))
    }
}
