//! Restore history, refs and stage entries, never remote working files (029 D2).
use super::{
    BootstrapDeadlines, check, create_git_bundle, first_copy, git, missing_tool, script_command,
    scripts, shared_full_bundle, staged_index,
};
use super::{GitState, git_state_of, local_git_state};
use crate::{
    provider::{MachineResult, SshTarget},
    providers::hook::process,
    ssh::{RunOptions, spawn_ssh, ssh_failure, ssh_run},
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
    sync::atomic::AtomicBool,
};

#[derive(Debug)]
pub enum GitTree {
    Present {
        commit: String,
        state: GitState,
    },
    Sent {
        commit: String,
        state: Option<GitState>,
    },
    None {
        why: String,
    },
}
impl GitTree {
    pub fn state(&self) -> Option<&GitState> {
        match self {
            Self::Present { state, .. } => Some(state),
            Self::Sent { state, .. } => state.as_ref(),
            Self::None { .. } => None,
        }
    }
}
pub fn remote_git_state(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    deadlines: BootstrapDeadlines,
    cancelled: Option<&AtomicBool>,
) -> MachineResult<Option<GitState>> {
    check(cancelled)?;
    let cmd = script_command(&format!("{}{}", scripts::LOOK, scripts::STATE), &[tree]);
    let looked = ssh_run(
        env,
        target,
        &cmd,
        RunOptions {
            deadline_ms: deadlines.ssh_ms,
            cancelled,
            let_in: None,
            input: &[],
        },
    );
    check(cancelled)?;
    if let Some(why) = missing_tool(target, &looked) {
        return Err(why.into());
    }
    if looked.code != Some(0) {
        return Err(ssh_failure(
            &format!("could not read {tree}/root/.git on {}", target.destination),
            &looked,
        )
        .into());
    }
    Ok(git_state_of(&looked.stdout))
}
#[derive(Clone, Copy)]
pub struct SendOptions<'a> {
    pub dir: &'a Path,
    pub deadlines: BootstrapDeadlines,
    pub cancelled: Option<&'a AtomicBool>,
}
#[derive(Debug)]
pub enum Sent {
    Missing,
    State(Option<GitState>),
}
struct Payload {
    script: &'static str,
    arg: &'static str,
    header: String,
    file: Option<File>,
    what: &'static str,
}
fn send(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    opts: SendOptions<'_>,
    payload: Payload,
) -> MachineResult<Sent> {
    check(opts.cancelled)?;
    let cmd = script_command(
        &format!("{}{}", payload.script, scripts::STATE),
        &[tree, payload.arg],
    );
    let file: Box<dyn Read> = match payload.file {
        Some(file) => Box::new(file),
        None => Box::new(std::io::empty()),
    };
    let input = payload.header.as_bytes().chain(file);
    let child = spawn_ssh(env, target, &cmd)?;
    let result = process::stream(
        child,
        BufReader::new(input),
        opts.deadlines.bundle_ms,
        opts.cancelled,
    );
    check(opts.cancelled)?;
    let what = format!("could not {} on {}", payload.what, target.destination);
    let out = result.map_err(|e| format!("{what}: {e}"))?;
    match out.status.code() {
        Some(3) => Ok(Sent::Missing),
        Some(0) => Ok(Sent::State(git_state_of(&String::from_utf8_lossy(
            &out.stdout,
        )))),
        _ => Err(format!(
            "{what}: {}",
            if out.last().is_empty() {
                out.status.to_string()
            } else {
                out.last().into()
            }
        )
        .into()),
    }
}
pub fn send_git(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    local: &GitState,
    base: Option<&str>,
    opts: SendOptions<'_>,
) -> MachineResult<Sent> {
    let ms = opts.deadlines.bundle_ms;
    let cancel = opts.cancelled;
    let step = |script, arg, refs: &str, file| {
        let payload = Payload {
            script,
            arg,
            header: format!("{refs}\n.\n"),
            file,
            what: "unpack the git bundle",
        };
        send(env, target, tree, opts, payload)
    };
    let sync = |file| step(scripts::SYNC, "", &local.refs, file);
    if let Some(base) = base {
        let path = opts.dir.join("since.bundle");
        // A branch or tag change alone can yield an empty bundle. Send refs
        // only, falling back to full history if the remote reports missing objects.
        let args = ["HEAD", "--tags", &format!("^{base}")];
        let file = create_git_bundle(env, &path, &args, ms, cancel)
            .ok()
            .map(|_| File::open(path))
            .transpose()?;
        return sync(file);
    }
    let failed = |e| match check(cancel) {
        Err(stopped) => stopped,
        Ok(()) => format!("git bundle failed: {e}").into(),
    };
    let copy = first_copy(env, local, opts.dir, ms, cancel).map_err(failed)?;
    let Some(since) = copy.since else {
        return sync(Some(copy.full));
    };
    let bundle = since.bundle.map(File::open).transpose()?;
    // The objects of an earlier commit's history, which no ref there names, then
    // the local HEAD. A connection lost in between leaves HEAD and refs as they
    // were, in a new repository none, and the next copy starts again.
    if matches!(
        step(scripts::FIRST, "", &since.refs, Some(copy.full))?,
        Sent::State(_)
    ) && let sent @ Sent::State(_) = step(scripts::SYNC, "first", &local.refs, bundle)?
    {
        return Ok(sent);
    }
    let full = shared_full_bundle(env, local, opts.dir, ms, cancel).map_err(failed)?;
    sync(Some(full))
}
pub fn send_index(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    opts: SendOptions<'_>,
) -> MachineResult<Sent> {
    let staged = staged_index(env, opts.dir, opts.deadlines.bundle_ms, opts.cancelled)?;
    send(
        env,
        target,
        tree,
        opts,
        Payload {
            script: scripts::INDEX_SCRIPT,
            arg: "",
            header: format!("{}.\n{}.\n", staged.lines, staged.intent),
            file: staged.pack.map(File::open).transpose()?,
            what: "set the git index",
        },
    )
}
pub fn ensure_git_tree(
    env: &WorktreeEnv,
    target: &SshTarget,
    tree: &str,
    deadlines: BootstrapDeadlines,
    cancelled: Option<&AtomicBool>,
) -> MachineResult<GitTree> {
    let local = local_git_state(env, cancelled).ok().flatten();
    check(cancelled)?;
    let none = |why: &str| Ok(GitTree::None { why: why.into() });
    let Some(local) = local else {
        return none("the worktree has no commit yet");
    };
    let remote = remote_git_state(env, target, tree, deadlines, cancelled)?;
    if let Some(state) = remote.as_ref()
        && state.key == local.key
    {
        return Ok(GitTree::Present {
            commit: local.head,
            state: state.clone(),
        });
    }
    let dir = tempfile::Builder::new()
        .prefix("squeal-git-bundle-")
        .tempdir_in(env.temp())?;
    let opts = SendOptions {
        dir: dir.path(),
        deadlines,
        cancelled,
    };
    let mut state = remote;
    if state.as_ref().is_none_or(|s| s.refs != local.refs) {
        let base = state.as_ref().map(|s| s.head.as_str()).filter(|head| {
            git::text(
                env,
                &["cat-file", "-e", &format!("{head}^{{commit}}")],
                cancelled,
            )
            .is_ok()
        });
        let transfer = |since| send_git(env, target, tree, &local, since, opts);
        let mut sent = transfer(base)?;
        if matches!(sent, Sent::Missing) && base.is_some() {
            sent = transfer(None)?;
        }
        let Sent::State(got) = sent else {
            return none("the git bundle lacked objects there");
        };
        state = got;
    }
    if state.as_ref().is_some_and(|s| s.key != local.key) {
        let Sent::State(got) = send_index(env, target, tree, opts)? else {
            return none("the staged index did not apply there");
        };
        state = got;
    }
    Ok(GitTree::Sent {
        commit: local.head,
        state,
    })
}
