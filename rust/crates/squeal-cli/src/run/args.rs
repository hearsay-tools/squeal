use super::*;
use squeal_ci::git_names::{git, git_bytes};

const USAGE: &str = "usage: squeal run --all|--fast [--force] [--wait [<ms>]]\n       squeal run --slow [--wait <ms>]";
const GROUP_USAGE: &str = "\n       squeal run <group> --base <ref> [--wait [<ms>]] [--json]\n       squeal run <group> [<path>...] [--wait [<ms>]]";

pub(super) fn usage(io: &mut Io<'_>, problem: &str, group: bool) -> u8 {
    let _ = writeln!(
        io.stderr,
        "squeal run: {problem}\n{USAGE}{}",
        if group { GROUP_USAGE } else { "" }
    );
    2
}
#[derive(PartialEq, Eq)]
pub(super) enum Mode {
    All,
    Fast,
    Slow,
    Group,
}
pub(super) struct Args {
    pub mode: Mode,
    pub force: bool,
    pub wait: Option<Duration>,
    pub json: bool,
    pub name: String,
    pub paths: Vec<String>,
    pub base: Option<String>,
    pub merge: String,
}
impl Args {
    pub fn parse(args: &[String]) -> Result<Self, (String, bool)> {
        let has = |s: &str| args.iter().any(|a| a == s);
        let mut rest = args.to_owned();
        let slow = has("--slow") && !has("--fast");
        let mut wait = None;
        if let Some(i) = rest
            .iter()
            .position(|a| a == "--wait" || a.starts_with("--wait="))
        {
            let flag = rest.remove(i);
            let inline = flag.strip_prefix("--wait=");
            let ms = inline.or_else(|| rest.get(i).map(String::as_str));
            let duration = if let Some(value) =
                ms.filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            {
                let n = value.parse().unwrap_or(u64::MAX);
                if inline.is_none() {
                    rest.remove(i);
                }
                Duration::from_millis(n)
            } else if slow || inline.is_some() {
                return Err(("--wait takes a whole number of milliseconds".into(), false));
            } else {
                Duration::MAX
            };
            wait = Some(duration);
        }
        let mode = if slow {
            Mode::Slow
        } else if has("--fast") && !has("--slow") {
            Mode::Fast
        } else if has("--all") || has("--fast") {
            Mode::All
        } else if rest.iter().any(|a| !a.starts_with('-')) {
            Mode::Group
        } else if let Some(arg) = rest.iter().find(|a| *a != "--force") {
            return Err((format!("unknown argument \"{arg}\""), false));
        } else {
            return Err(("--all, --fast or --slow is required".into(), false));
        };
        let mut out = Self {
            mode,
            force: has("--force"),
            wait,
            json: false,
            name: String::new(),
            paths: vec![],
            base: None,
            merge: String::new(),
        };
        if out.mode == Mode::Group {
            out.group(rest).map_err(|why| (why, true))?;
        } else if let Some(bad) = rest.iter().find(|s| {
            !matches!(s.as_str(), "--all" | "--slow" | "--fast") && (slow || *s != "--force")
        }) {
            return Err((
                format!(
                    "unknown argument \"{bad}\"{}",
                    if slow { " with --slow" } else { "" }
                ),
                false,
            ));
        }
        Ok(out)
    }
    fn group(&mut self, rest: Vec<String>) -> Result<(), String> {
        let mut args = rest.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => self.json = true,
                "--base" => {
                    let base = args
                        .next()
                        .filter(|s| !s.starts_with('-'))
                        .ok_or("--base needs a ref")?;
                    if self.base.replace(base).is_some() {
                        return Err("--base is given twice".into());
                    }
                }
                _ if arg.starts_with('-') => {
                    return Err(format!("unknown argument \"{arg}\" with a group"));
                }
                _ if self.name.is_empty() => self.name = arg,
                _ => self.paths.push(arg),
            }
        }
        if let Some(base) = &self.base
            && !self.paths.is_empty()
        {
            return Err(format!(
                "--base takes no paths: squeal run {} --base {base}",
                self.name
            ));
        }
        if self.json && self.base.is_none() {
            return Err("--json needs --base <ref>".into());
        }
        Ok(())
    }
    pub fn resolve(&mut self, root: &Path, cwd: &Path) -> Result<(), String> {
        if let Some(base) = &self.base {
            let (merge, paths) = changes(root, base).map_err(|e| format!("--base {base}: {e}"))?;
            self.merge = merge;
            self.paths = paths;
        } else {
            for path in &mut self.paths {
                let rel = crate::code::relative(root, cwd, path);
                if rel == ".." || rel.starts_with("../") || rel.is_empty() {
                    return Err(format!(
                        "\"{path}\" is not inside the worktree {}",
                        root.display()
                    ));
                }
                *path = rel;
            }
        }
        Ok(())
    }
}
fn changes(root: &Path, base: &str) -> Result<(String, Vec<String>), String> {
    if base.is_empty() {
        return Err("\"\" is not a ref".into());
    }
    let commit = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .map_err(|_| format!("\"{base}\" names no commit"))?;
    let merge = git(root, &["merge-base", &commit, "HEAD"])
        .map_err(|_| format!("\"{base}\" and HEAD have no common commit"))?;
    let mut paths = Vec::new();
    for bytes in [
        git_bytes(
            root,
            &[
                "diff",
                "--name-only",
                "--no-renames",
                "--ignore-submodules=all",
                "-z",
                &merge,
            ],
        )?,
        git_bytes(root, &["ls-files", "--others", "--exclude-standard", "-z"])?,
    ] {
        paths.extend(
            bytes
                .split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned()),
        );
    }
    paths.sort_by(|a, b| squeal_keys::js::compare_utf16(a, b));
    paths.dedup();
    Ok((merge, paths))
}
