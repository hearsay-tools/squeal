//! The TS stopped.ts print, not 115's clean-HEAD proof.
use crate::{scratch::Scratch, stop_facts::tree::bounded_git};
use squeal_json::number;
use squeal_keys::{digest::sha1_hex, js::stat_ms};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::MetadataExt,
    time::{Duration, Instant},
};

/// No locks or lifetime ownership. Any failure, including a partial or late
/// result, gives no print: the caller must leave a stop in place.
pub fn tree_print(scratch: &Scratch, env: &WorktreeEnv, deadline: Instant) -> Option<String> {
    let end = deadline.min(Instant::now() + Duration::from_secs(1));
    let git = |args: &[&str], max| bounded_git(scratch, env, end, args, max);
    let head = match git(&["rev-parse", "--verify", "-q", "HEAD"], 65)? {
        (0, bytes) => {
            let oid = bytes.strip_suffix(b"\n")?;
            if !matches!(oid.len(), 40 | 64) || !oid.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            oid.to_vec()
        }
        (1, empty) if empty.is_empty() => {
            // Accept only an unborn symbolic branch, not an arbitrary Git error.
            let (0, name) = git(&["symbolic-ref", "-q", "HEAD"], 4096)? else {
                return None;
            };
            let name = std::str::from_utf8(&name).ok()?.strip_suffix('\n')?;
            if !name.starts_with("refs/heads/")
                || git(&["show-ref", "--verify", "--quiet", name], 0)?.0 != 1
            {
                return None;
            }
            Vec::new()
        }
        _ => return None,
    };
    let (0, raw) = git(
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ],
        4 << 20,
    )?
    else {
        return None;
    };
    // runGit decodes the whole buffer as UTF-8 before hashing or splitting.
    let status = String::from_utf8_lossy(&raw);
    if !status.is_empty() && !status.ends_with('\0') {
        return None;
    }
    let mut fields = status.split_terminator('\0');
    let mut stats = String::new();
    while let Some(field) = fields.next() {
        let path = field.get(3..)?;
        if Instant::now() >= end
            || field.as_bytes()[2] != b' '
            || path.is_empty()
            || path
                .split_terminator('/')
                .any(|p| matches!(p, "" | "." | ".."))
        {
            return None;
        }
        if field.starts_with(['R', 'C']) {
            fields.next()?;
        }
        match fs::symlink_metadata(env.root().join(path)) {
            Ok(m) => {
                let size = number(m.size() as f64);
                let ms = number(stat_ms(m.mtime(), m.mtime_nsec()));
                let ino = number(m.ino() as f64);
                stats.push_str(&format!("{size} {ms} {ino}\0"));
            }
            Err(e) if squeal_store::layout::is_missing(&e) => stats.push_str("-\0"),
            Err(_) => return None,
        }
    }
    let print = sha1_hex(&[&head, b"\0", status.as_bytes(), stats.as_bytes()]);
    (Instant::now() < end).then_some(print)
}
