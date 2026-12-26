use super::{check, pause};
use crate::{
    provider::{MachineResult, SshTarget},
    ssh::{RunOptions, ssh_failure, ssh_run},
};
use squeal_worktree::WorktreeEnv;
use std::{sync::atomic::AtomicBool, time::Instant};

#[derive(Clone, Copy)]
pub struct SshReadyOptions<'a> {
    pub deadline_ms: u64,
    pub cancelled: Option<&'a AtomicBool>,
    pub pause_ms: u64,
    pub max_pause_ms: u64,
    pub connect_seconds: u64,
}
impl Default for SshReadyOptions<'_> {
    fn default() -> Self {
        Self {
            deadline_ms: super::BOOTSTRAP_DEADLINES.ssh_ms,
            cancelled: None,
            pause_ms: 500,
            max_pause_ms: 2000,
            connect_seconds: 5,
        }
    }
}
/// A single deadline includes backoff. Preserve the last SSH diagnostic if
/// the last probe times out, and never reserve a minimum for another probe.
pub fn wait_for_ssh(
    env: &WorktreeEnv,
    target: &SshTarget,
    opts: SshReadyOptions<'_>,
) -> MachineResult<()> {
    let mut probe = target.clone();
    probe.args.splice(
        0..0,
        [
            "-o".into(),
            format!("ConnectTimeout={}", opts.connect_seconds),
        ],
    );
    let start = Instant::now();
    let remaining = || {
        opts.deadline_ms
            .saturating_sub(start.elapsed().as_millis() as u64)
    };
    let mut wait = opts.pause_ms;
    let mut last = None;
    let mut diagnostic = None;
    let mut attempts = 0;
    loop {
        check(opts.cancelled)?;
        let left = remaining();
        if attempts > 0 && left == 0 {
            break;
        }
        attempts += 1;
        let result = ssh_run(
            env,
            &probe,
            "true",
            RunOptions {
                deadline_ms: left.max(1),
                input: &[],
                cancelled: opts.cancelled,
                let_in: None,
            },
        );
        check(opts.cancelled)?;
        if result.code == Some(0) {
            return Ok(());
        }
        if result.failure.is_none() {
            diagnostic = Some(result);
        } else {
            last = Some(result);
        }
        let sleep = wait.min(remaining() / 2);
        if sleep > 0 {
            pause(sleep, opts.cancelled)?;
        }
        wait = wait.saturating_mul(2).min(opts.max_pause_ms);
    }
    let what = format!(
        "SSH to {} did not answer within {} ms ({attempts} attempts)",
        target.destination, opts.deadline_ms
    );
    Err(ssh_failure(&what, &diagnostic.or(last).unwrap()).into())
}
