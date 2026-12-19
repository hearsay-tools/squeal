//! Remote evidence and recovery for named waits, retry and proof (026 D8.3, D12).
#[cfg(test)]
#[path = "../tests/remote/outage.rs"]
mod tests;

#[path = "remote/outage.rs"]
mod evidence;
pub use evidence::{FileOutage, RemoteOutage, file_outage, snapshot_outage, wait_outage};
use squeal_json::Value;
use squeal_text::words::shell_word;

const NOT_RUN: &str = "whenLost \"not-run\"";

fn details(o: &RemoteOutage) -> String {
    let since = o
        .since
        .as_ref()
        .map(|s| format!(" since {s}"))
        .unwrap_or_default();
    let reason = o
        .reason
        .as_ref()
        .map(|r| format!(" ({r})"))
        .unwrap_or_default();
    format!("{}{since}{reason}", o.state)
}

pub fn outage_text(o: &RemoteOutage, command: &str, worktree: Option<&str>) -> String {
    let mut line = format!(
        "remote {} {}; nothing runs here in its place ({NOT_RUN})",
        o.remote,
        details(o)
    );
    if let Some((at, force)) = &o.next_check {
        line.push_str(&format!(
            "; its disk is measured again at the first run or wait from {at}"
        ));
        if *force {
            match worktree {
                None => line.push_str(&format!(
                    ", or at once by a wait after `{command} pools sleep`"
                )),
                Some(root) => line.push_str(&format!(
                    ", or at once by the next call after `{command} pools sleep {}`",
                    shell_word(&root.into())
                )),
            }
        }
    }
    line
}

pub fn outage_proof_text(o: &RemoteOutage, worktree: Option<&str>) -> String {
    format!(
        "{}; the side stays unknown; run the proof again once the remote is ready",
        outage_text(o, "squeal", worktree)
    )
}

pub fn held_run_text(file: &FileOutage) -> String {
    let o = &file.outage;
    if let Some(now) = file.now {
        return format!(
            "it has no result because remote {} was {} and nothing ran here in its place ({NOT_RUN}); the remote reads {now} now, so this request asks the daemon to call it again, and the asked run starts once it answers.",
            o.remote,
            details(o)
        );
    }
    let when = if o.next_check.is_none() {
        "; when it is ready again is not known"
    } else {
        ""
    };
    format!(
        "{}{when}. This request asks the daemon to try the remote once more now; nothing tries it again on its own: the stored run starts once a later retry, named wait or edit reaches the remote while it is ready.",
        outage_text(o, "squeal", None)
    )
}

pub fn retry_text(command: &str, paths: &str) -> String {
    format!("`{command} retry {paths}` runs them again")
}
pub fn recovery_text(
    command: &str,
    paths: &str,
    listed: bool,
    outage: Option<&RemoteOutage>,
) -> String {
    let when = if outage.is_some_and(|o| o.next_check.is_some()) {
        "once a check finds the disk healthy".into()
    } else {
        format!(
            "check `{command} status`; when the remote is ready again is not known; once it is ready"
        )
    };
    let (retry, what) = if listed {
        (format!("{} and ", retry_text(command, paths)), "the result")
    } else {
        (String::new(), "the listing and the result")
    };
    format!("{when}, {retry}`{command} status --wait 60000 {paths}` waits for {what}")
}

/// The wait owner supplies its already shell-quoted `namedPaths`. Use the
/// internal snapshot, before status JSON omits the structured not-run reasons.
pub fn named_remote_lines(
    snapshot: &Value,
    files: &[Value],
    command: &str,
    paths: &str,
) -> Vec<String> {
    if let Some(o) = wait_outage(snapshot, files) {
        let listed = snapshot["testFilesListed"].as_bool() != Some(false);
        let recovery = recovery_text(command, paths, listed, Some(&o));
        return vec![format!(
            "Remote: {}; {recovery}.",
            outage_text(&o, command, None)
        )];
    }
    let Some((o, now)) = evidence::healed(snapshot, files) else {
        return vec![];
    };
    vec![format!(
        "Remote: remote {} was {}, and nothing ran here in its place ({NOT_RUN}); it reads {now} now: `{command} retry {paths}` asks it again and `{command} status --wait 60000 {paths}` waits for the result.",
        o.remote,
        details(&o)
    )]
}

#[path = "remote/outage_store.rs"]
pub mod store;

/// The daemon refused placement or the stack forbids a local fallback (030 D2).
pub(crate) fn exec_refusal(command: &str, why: &str) -> String {
    format!(
        "squeal exec: `{command}` did not start: {why}; run `squeal hold -- {command}` to run it here on hold"
    )
}
