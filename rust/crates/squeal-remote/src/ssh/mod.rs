//! One connection per awake machine (026 D8.1), through the user's ssh only.
mod look;
pub use look::{missing_there, ssh_look};
mod process;
mod run;
pub use process::SshChild;
pub(crate) use run::local_probe;
pub use run::{RunOptions, SshResult, ssh_failure, ssh_run};
use squeal_worktree::WorktreeEnv;
use std::{
    io,
    process::{Command, Stdio},
};

use crate::provider::SshTarget;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn shell_quote(word: &str) -> String {
    if !word.is_empty()
        && word
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_./:=@%+,-".contains(&c))
    {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// Two questions go unanswered, 10 s apart, and the third time ssh gives up:
/// a machine that is gone ends the connection within 30 s. sshd answers them,
/// so a runner may take longer over its own answer (032-1363).
pub(crate) const ALIVE: [&str; 4] = [
    "-o",
    "ServerAliveInterval=10",
    "-o",
    "ServerAliveCountMax=2",
];

/// For a connection that stays. The target's own choice comes first.
pub(crate) fn watched(target: &SshTarget) -> SshTarget {
    let mut target = target.clone();
    if !target.args.iter().any(|a| a.contains("ServerAlive")) {
        target.args.splice(0..0, ALIVE.map(Into::into));
    }
    target
}

pub fn ssh_args(target: &SshTarget, command: &str) -> Vec<String> {
    let mut args = vec!["-T".into(), "-o".into(), "BatchMode=yes".into()];
    args.extend_from_slice(&target.args);
    args.extend([target.destination.clone(), command.into()]);
    args
}

/// The name is scoped to the registration. Give OpenSSH room for its temporary
/// listener (dot + 16 characters) and the NUL even on Darwin (104 bytes).
/// Prefer a short symlink spelling. Never fall back to another temp directory.
pub fn control_socket(
    target: &SshTarget,
    machine_id: &str,
    root: &Path,
    temp_dir: &Path,
) -> Option<PathBuf> {
    if target.ssh.is_some() || !temp_dir.is_absolute() {
        return None;
    }
    let digest = Sha256::new()
        .chain_update(machine_id)
        .chain_update([0])
        .chain_update(root.as_os_str().as_encoded_bytes())
        .finalize();
    let name = format!(
        "squeal-ssh-{:016x}",
        u64::from_be_bytes(digest[..8].try_into().unwrap())
    );
    let socket = |dir: &Path| {
        let path = dir.join(&name);
        let text = path.to_str()?;
        // ControlPath is a config value: avoid token and environment expansion.
        (text.len() + 18 <= 104
            && !text.contains(['%', '$', '\'', '"', '\\', '\0'])
            && !text.contains(char::is_whitespace))
        .then_some(path)
    };
    socket(temp_dir).or_else(|| socket(&temp_dir.canonicalize().ok()?))
}

/// User options come first: OpenSSH uses the first value of each option.
pub fn multiplexed(target: &SshTarget, socket: &Path, persist_seconds: f64) -> SshTarget {
    let mut shared = watched(target);
    shared.args.extend([
        "-o".into(),
        "ControlMaster=auto".into(),
        "-o".into(),
        format!("ControlPath={}", socket.display()),
        "-o".into(),
        format!("ControlPersist={}", persist_seconds.ceil().max(1.)),
    ]);
    shared
}

fn program(target: &SshTarget) -> &Path {
    target.ssh.as_deref().unwrap_or(Path::new("ssh"))
}

fn command(env: &WorktreeEnv, target: &SshTarget) -> io::Result<Command> {
    if !crate::provider::valid_target(&target.destination) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid ssh destination",
        ));
    }
    let mut cmd = Command::new(program(target));
    cmd.current_dir(env.root())
        .env_clear()
        .envs(target.env.as_ref().unwrap_or_else(|| env.vars()));
    Ok(cmd)
}

/// Start a channel with all three streams piped. Dropping the handle shuts it down.
pub fn spawn_ssh(env: &WorktreeEnv, target: &SshTarget, remote: &str) -> io::Result<SshChild> {
    SshChild::spawn(
        command(env, target)?
            .args(ssh_args(target, remote))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
}

pub const CLOSE_MASTER_MS: u64 = 10_000;

/// Best effort, even when the master disappears between the check and `-O exit`.
pub fn close_master(env: &WorktreeEnv, target: &SshTarget, socket: &Path, deadline_ms: u64) {
    if !socket.exists() {
        return;
    }
    let Ok(mut cmd) = command(env, target) else {
        return;
    };
    cmd.args(&target.args).args([
        "-o",
        &format!("ControlPath={}", socket.display()),
        "-O",
        "exit",
        &target.destination,
    ]);
    if let Ok(mut child) = SshChild::spawn(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    ) {
        child.wait_for(std::time::Duration::from_millis(deadline_ms));
    }
}

/// JSON.stringify(text.slice(0, units)), including a split surrogate pair.
pub(crate) fn quoted_prefix(text: &str, units: usize) -> String {
    squeal_json::quote_js(&squeal_json::JsString::from_utf16(
        text.encode_utf16().take(units).collect(),
    ))
}
