//! Git stays out of keys. A remote needs at least the local major.minor (026 D10).
use crate::ssh::{local_probe, quoted_prefix};
use squeal_keys::js::js_trim;
use squeal_worktree::WorktreeEnv;
use std::sync::OnceLock;

pub type GitVersion = [u64; 3];

pub fn parse_git_version(mut text: &str) -> Option<GitVersion> {
    fn digits(text: &str) -> (&str, &str) {
        text.split_at(text.bytes().take_while(u8::is_ascii_digit).count())
    }
    while let Some(i) = text.find(|c: char| c.is_ascii_digit()) {
        let (major, rest) = digits(&text[i..]);
        text = rest;
        let Some(after_dot) = rest.strip_prefix('.') else {
            continue;
        };
        let (minor, rest) = digits(after_dot);
        if minor.is_empty() {
            continue;
        }
        let patch = rest
            .strip_prefix('.')
            .map(|s| digits(s).0)
            .filter(|s| !s.is_empty())
            .unwrap_or("0");
        return Some([
            major.parse().ok()?,
            minor.parse().ok()?,
            patch.parse().ok()?,
        ]);
    }
    None
}

/// Cache both presence and absence within a registration, never across worktrees.
pub struct LocalGit<'a> {
    env: &'a WorktreeEnv,
    version: OnceLock<Option<String>>,
}
impl<'a> LocalGit<'a> {
    pub fn new(env: &'a WorktreeEnv) -> Self {
        Self {
            env,
            version: OnceLock::new(),
        }
    }
    pub fn version(&self) -> Option<&str> {
        self.version
            .get_or_init(|| {
                let mut git = self.env.command(self.env.git()).ok()?;
                let result = local_probe(git.arg("--version"), true)?;
                (result.code == Some(0)).then(|| js_trim(&result.stdout).to_owned())
            })
            .as_deref()
    }
}

pub enum RemoteGit<'a> {
    Unreported,
    Missing,
    Reported(&'a str),
}

pub fn git_version_refusal(remote: RemoteGit<'_>, local: Option<&str>) -> Option<String> {
    let [a, b, c] = parse_git_version(local?)?;
    let here = format!("{a}.{b}.{c}");
    let text = match remote {
        RemoteGit::Unreported => return None,
        RemoteGit::Missing => {
            return Some(format!("git is not installed on the remote ({here} here)"));
        }
        RemoteGit::Reported(text) => text,
    };
    let Some([x, y, z]) = parse_git_version(text) else {
        return Some(format!(
            "git on the remote printed {} ({here} here)",
            quoted_prefix(text, 80)
        ));
    };
    ((x, y) < (a, b)).then(|| {
        format!(
            "git {x}.{y}.{z} on the remote is older than {here} here; \
             upgrade Git on the remote or disable the remote lane"
        )
    })
}
