use super::{git, scripts};
use crate::provider::MachineResult;
use squeal_worktree::WorktreeEnv;
use std::{path::Path, sync::atomic::AtomicBool};
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitState {
    pub head: String,
    pub key: String,
    pub refs: String,
}
pub fn git_state_of(text: &str) -> Option<GitState> {
    let mut lines = text.lines().map(str::trim);
    let branch = lines
        .by_ref()
        .take_while(|s| *s != ".")
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let mut head = None;
    let mut tags = Vec::new();
    loop {
        let line = lines.next()?;
        if line == "." {
            break;
        }
        let Some((id, name)) = line.split_once(' ') else {
            continue;
        };
        if name == "HEAD" {
            head = Some(id);
        } else if name.starts_with("refs/tags/") {
            tags.push(format!("tag {id} {name}"));
        }
    }
    let head = head.filter(|s| {
        (40..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })?;
    tags.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut refs = format!("head {head}");
    if let Some(name) = branch.first() {
        refs.push_str(&format!("\nref {name}"));
    }
    for tag in tags {
        refs.push('\n');
        refs.push_str(&tag);
    }
    let index = lines.find(|s| !s.is_empty()).unwrap_or_default();
    Some(GitState {
        head: head.into(),
        key: format!("{refs}\nindex {index}"),
        refs,
    })
}
pub fn local_git_state(
    env: &WorktreeEnv,
    cancel: Option<&AtomicBool>,
) -> MachineResult<Option<GitState>> {
    let mut cmd = env.command(Path::new("/bin/sh"))?;
    git::clean(&mut cmd);
    cmd.env("SQUEAL_BOOTSTRAP_GIT", env.git())
        .arg("-c")
        .arg(format!(
            "git() {{ \"$SQUEAL_BOOTSTRAP_GIT\" \"$@\"; }}\n{}",
            scripts::STATE
        ));
    Ok(git_state_of(&git::run(&mut cmd, &[], 30_000, cancel)?))
}
