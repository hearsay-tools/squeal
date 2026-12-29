use super::*;
use crate::{primitives::lower_oid, stop_facts::tree};
use std::ffi::OsStr;
const LIMIT: usize = 128 * 1024 * 1024;
impl Work<'_> {
    pub(super) fn git(&self, args: &[&str], seconds: u64) -> Option<Vec<u8>> {
        let env = &self.input.env;
        let mut command = tree::git_command(&self.ctx.scratch, env)?;
        command.args(args).env("GIT_TERMINAL_PROMPT", "0");
        if matches!(args[0], "ls-remote" | "fetch") {
            let var = |name: &str| env.vars().get(OsStr::new(name)).filter(|v| !v.is_empty());
            let mut ssh = var("GIT_SSH_COMMAND").cloned();
            if ssh.is_none() && var("GIT_SSH").is_none() {
                ssh = Some(
                    self.text(&["config", "--get", "core.sshCommand"], 5)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "ssh".into())
                        .into(),
                );
            }
            if let Some(mut ssh) = ssh {
                ssh.push(" -o BatchMode=yes -o ConnectTimeout=3");
                command.env("GIT_SSH_COMMAND", ssh);
            }
        }
        let (status, out) = tree::output(
            command,
            Instant::now() + Duration::from_secs(seconds),
            LIMIT,
            || self.input.stopped(),
        )?;
        (status == 0).then_some(out)
    }
    pub(super) fn text(&self, args: &[&str], seconds: u64) -> Option<String> {
        let bytes = self.git(args, seconds)?;
        Some(String::from_utf8(bytes).ok()?.trim_end().to_owned())
    }
    pub(super) fn upstream(
        &self,
        last: &mut Option<(String, Option<(String, String)>)>,
    ) -> Option<(String, String)> {
        let remotes = self.text(&["remote"], 30)?;
        let mut names: Vec<_> = remotes
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('-'))
            .collect();
        names.sort_by_key(|&s| s != "origin");
        for name in &names {
            let head = format!("refs/remotes/{name}/HEAD");
            if let Some(branch) = self.text(
                &["rev-parse", "--verify", "-q", "--symbolic-full-name", &head],
                30,
            ) && branch != head
                && !branch.is_empty()
            {
                return Some((name.to_string(), branch));
            }
        }
        if let Some((head, branch)) = last
            && head == &self.input.head
        {
            return branch.clone();
        }
        let found = names.first().and_then(|remote| {
            let out = self.text(&["ls-remote", "--symref", remote, "HEAD"], 5)?;
            let name = out
                .lines()
                .find_map(|s| s.strip_prefix("ref: refs/heads/")?.strip_suffix("\tHEAD"))?;
            let branch = format!("refs/remotes/{remote}/{name}");
            self.text(
                &[
                    "rev-parse",
                    "--verify",
                    "-q",
                    &format!("{branch}^{{commit}}"),
                ],
                30,
            )?;
            Some((remote.to_string(), branch))
        });
        if found.is_none() {
            self.note("shared.ref is set, but no remote names its default branch; run `git remote set-head origin --auto`");
        }
        *last = Some((self.input.head.clone(), found.clone()));
        found
    }
    pub(super) fn list(&self, remote: &str) -> Option<HashMap<String, String>> {
        let prefix = format!("{}/", self.input.prefix);
        let out = self.text(&["ls-remote", "--refs", remote, &format!("{prefix}*")], 5)?;
        Some(
            out.lines()
                .filter_map(|line| {
                    let (oid, name) = line.split_once('\t')?;
                    let commit = name.strip_prefix(&prefix)?;
                    (lower_oid(commit) && lower_oid(oid))
                        .then(|| (commit.to_owned(), oid.to_owned()))
                })
                .collect(),
        )
    }
    pub(super) fn fetch(&self, remote: &str, reference: &str, oid: &str) -> Option<Vec<u8>> {
        self.git(
            &[
                "fetch",
                "--quiet",
                "--no-write-fetch-head",
                "--no-auto-maintenance",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-prune",
                "--refmap=",
                remote,
                reference,
            ],
            10,
        )?;
        self.git(
            &["cat-file", "blob", &format!("{oid}:squeal-results.json.gz")],
            10,
        )
    }
}
