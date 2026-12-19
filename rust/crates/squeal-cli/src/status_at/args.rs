use super::*;

pub(super) const TIMEOUT: &str = "--at takes no --timeout; --run waits up to --wait <ms> (100000 by default) and its runs go on in the daemons after it";
#[derive(Default)]
pub(super) struct Args {
    pub given: String,
    pub paths: Vec<String>,
    pub run: bool,
    pub all: bool,
    pub json: bool,
    pub full: bool,
    // None is a bare --wait. Without either daemon flag the call is read-only.
    pub wait: Option<u64>,
    pub active: bool,
}
impl Args {
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let mut a = Self::default();
        let mut rest = words.to_vec();
        if rest
            .iter()
            .any(|s| s == "--timeout" || s.starts_with("--timeout="))
        {
            return Err(TIMEOUT.into());
        }
        let wait = |s: &String| s == "--wait" || s.starts_with("--wait=");
        if let Some(i) = rest.iter().position(wait) {
            a.active = true;
            let flag = rest.remove(i);
            if rest.iter().any(wait) {
                return Err("--wait is given twice".into());
            }
            let inline = flag.strip_prefix("--wait=");
            if let Some(ms) = inline
                .or_else(|| rest.get(i).map(String::as_str))
                .filter(|ms| !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit()))
            {
                a.wait = Some(ms.parse().unwrap_or(i64::MAX as u64));
                if inline.is_none() {
                    rest.remove(i);
                }
            } else if inline.is_some() {
                return Err("--wait takes a whole number of milliseconds".into());
            }
        } else {
            a.wait = Some(100_000)
        }
        let mut commit = None;
        let mut iter = rest.into_iter();
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--run" => {
                    a.run = true;
                    a.active = true
                }
                "--all-missing" => a.all = true,
                "--full" => a.full = true,
                "--json" => a.json = true,
                _ if arg == "--at" || arg.starts_with("--at=") => {
                    let name = arg
                        .strip_prefix("--at=")
                        .map(str::to_owned)
                        .or_else(|| iter.next().filter(|s| !s.starts_with("--")))
                        .ok_or("--at needs a commit")?;
                    if commit.replace(name).is_some() {
                        return Err("--at is given twice".into());
                    }
                }
                _ if arg.starts_with("--") => {
                    return Err(format!("unknown option \"{arg}\" with --at"));
                }
                _ => a.paths.push(arg),
            }
        }
        a.given = commit
            .filter(|s| !s.is_empty())
            .ok_or("--at needs a commit")?;
        if a.all && !a.run {
            return Err("--all-missing needs --run".into());
        }
        Ok(a)
    }
    pub fn wide(&self) -> String {
        format!("squeal status --at {}", quote(&self.given))
    }
    pub fn suffix(&self) -> String {
        self.paths
            .iter()
            .map(|p| format!(" {}", quote(p)))
            .collect()
    }
    pub fn command(&self) -> String {
        format!("{}{}", self.wide(), self.suffix())
    }
}
impl Call {
    pub fn locate(args: Args, io: &Io<'_>, owner: bool) -> Result<Self, String> {
        let cwd = &io.cwd;
        let missing = || format!("{} is not in a git worktree", cwd.display());
        let root = layout::find_worktree_root(cwd).ok_or_else(missing)?;
        let common = layout::resolve_common_dir(&root)
            .ok()
            .flatten()
            .ok_or_else(missing)?;
        let resolve = |rev: &str| {
            git(
                &root,
                &[
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    &format!("{rev}^{{commit}}"),
                ],
            )
        };
        let commit =
            resolve(&args.given).map_err(|_| format!("\"{}\" names no commit here", args.given))?;
        // The detached owner already has an admitted commit, even if HEAD moved.
        if !owner
            && resolve("HEAD").as_ref() == Ok(&commit)
            && git(
                &root,
                &[
                    "status",
                    "--porcelain=v1",
                    "-z",
                    "--untracked-files=normal",
                    "--ignore-submodules=none",
                ],
            )
            .is_ok_and(|s| s.is_empty())
        {
            let what = format!(
                "{} is HEAD, your working tree's commit, and the tree is clean",
                args.given
            );
            if resolve(&format!("{commit}~1")).is_err() {
                return Err(format!(
                    "{what}; HEAD has no parent, so there is nothing to compare"
                ));
            }
            let run = if args.run { " --run" } else { "" };
            return Err(format!(
                "{what}: compare with its parent, `squeal status --at HEAD~1{}{run}`",
                args.suffix()
            ));
        }
        let mut paths = Vec::new();
        for p in &args.paths {
            let abs = layout::normalize(&cwd.join(p));
            paths.push(
                abs.strip_prefix(&root)
                    .map_err(|_| format!("{p} lies outside {}", root.display()))?
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        let own = layout::worktree_id_for(&root).map_err(|e| e.to_string())?;
        let store = layout::StorePaths::of(&common).store;
        let time = git(&root, &["show", "-s", "--format=%ct", &commit])?
            .parse::<f64>()
            .map_err(|e| e.to_string())?
            * 1000.;
        let blobs = squeal_ci::endpoints::committed_inputs(&root, &commit)?;
        let mut changed = names(
            &root,
            &[
                "diff",
                "--name-only",
                "--no-renames",
                "-z",
                &commit,
                "HEAD",
                "--",
            ],
        )?;
        if args.active {
            changed.extend(crate::code_gate::changes(&root, "HEAD")?);
            changed = sorted_unique(changed);
        }
        Ok(Self {
            args,
            root,
            common,
            commit,
            paths,
            own,
            store,
            time,
            blobs,
            changed,
            start: io.origin,
        })
    }
}
