//! One connection per awake machine (026 D8.1), through the user's ssh only.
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
    let mut shared = target.clone();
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
