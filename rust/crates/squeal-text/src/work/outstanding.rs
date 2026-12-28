//! `src/core/status/outstanding-text.ts`: status's `Outstanding:` block, one line a group, each
//! with the command that advances it or why none does.

use squeal_json::JsString;
use squeal_zone::iso::InvalidTime;

use crate::daemon::{
    DEATH_CAUSE, Daemon, Stop, age_text, death_text, hold_across_edits_text, late_heartbeat_detail,
    start_stopped_text, stop_of, stopping_next, stopping_state, until_start_text,
};
use crate::js;
use crate::js::num;
use crate::views::TestFileRef;
use crate::words::{plural, test_file_text};
use crate::work::next_step::next_step;
use crate::work::next_step_text::{from_base, reason_words, step_text};
use crate::work::outstanding_retry::{retry_text, split_by_gate};
use crate::work::standing::Standing;
use crate::work::views::{Outstanding, OutstandingGroup, WorkSnapshot};
use crate::zone::Zone;

/// `OUTSTANDING_GROUPS_SHOWN`: the groups the default text prints before it counts the rest.
pub const OUTSTANDING_GROUPS_SHOWN: usize = 6;

/// `OUTSTANDING_FILES_SHOWN`: the paths a group's line names before "and N more".
pub const OUTSTANDING_FILES_SHOWN: usize = 3;

/// `LOCKED_TEXT`.
pub const LOCKED_TEXT: &str =
    "a daemon holds this worktree's lock but does not serve yet: it is starting or stopping";

/// `SPAWNED_TEXT`.
pub const SPAWNED_TEXT: &str = "a hook started a daemon that does not serve yet: it is starting";

/// `OutstandingTextOptions`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutstandingOptions {
    /// `--full`: every group, none counted.
    pub all: bool,
    /// The directory a printed command names its paths from (`fromBase`).
    pub base: Option<JsString>,
    /// A wait's last read found no daemon record while a daemon held the lock.
    pub locked: bool,
    /// The remote machine is away, and only its timer or a request calls it (#394).
    pub remote_lost: bool,
}

/// `outstandingLines(s, now, command, options)`: `Outstanding:`, then a line per group; empty
/// when nothing is outstanding. `Err` where TypeScript's `toISOString` throws.
pub fn outstanding_lines(
    s: &WorkSnapshot,
    now: f64,
    command: &JsString,
    options: &OutstandingOptions,
    zone: &dyn Zone,
) -> Result<Vec<JsString>, InvalidTime> {
    let groups = split_by_gate(groups_of(s), s, now);
    if groups.is_empty() {
        return Ok(vec![]);
    }
    let shown = if options.all {
        groups.len()
    } else {
        groups.len().min(OUTSTANDING_GROUPS_SHOWN)
    };
    let mut lines = vec![JsString::from("Outstanding:")];
    for g in &groups[..shown] {
        lines.push(js!["  ", group_line(g, s, now, command, options, zone)?]);
    }
    let rest = &groups[shown..];
    if !rest.is_empty() {
        let files: usize = rest.iter().map(|g| g.files.len()).sum();
        lines.push(js![
            "  and ",
            plural(files as f64, "test file"),
            " in ",
            plural(rest.len() as f64, "more group"),
            " (`",
            command,
            " status --full` lists every group)"
        ]);
    }
    Ok(lines)
}

/// `groupsOf(s)`: the snapshot's groups, or from its own fields: no daemon, or not listed yet.
fn groups_of(s: &WorkSnapshot) -> Vec<OutstandingGroup> {
    if let Some(groups) = &s.outstanding {
        return groups.clone();
    }
    let group = |standing| {
        vec![OutstandingGroup {
            standing,
            files: vec![],
        }]
    };
    let stopping = s.daemon.stopping().map(|st| st.since);
    if !s.daemon.is_alive() || stopping.is_some() {
        let since = stopping.or(match &s.daemon {
            Daemon::Alive(_) => None,
            Daemon::Down(d) => d.since,
        });
        return group(Outstanding::Standing(Standing::NoDaemon {
            since,
            revision: s.revision,
        }));
    }
    if s.test_files_listed == Some(false) {
        group(Outstanding::Listing)
    } else {
        vec![]
    }
}

fn group_line(
    group: &OutstandingGroup,
    s: &WorkSnapshot,
    now: f64,
    command: &JsString,
    options: &OutstandingOptions,
    zone: &dyn Zone,
) -> Result<JsString, InvalidTime> {
    let files = &group.files;
    let standing = match &group.standing {
        Outstanding::Listing if s.failed_runner => {
            return Ok(js![
                "no runner here can list its test files; `",
                command,
                " status --wait 60000` tries once more"
            ]);
        }
        Outstanding::Listing => {
            return Ok(js![
                "the daemon is still listing this worktree's test files; `",
                command,
                " status --wait 60000` waits for it"
            ]);
        }
        Outstanding::Retry(r) => return Ok(retry_text(r, files, s, now, command, zone)),
        Outstanding::Standing(standing) => standing,
    };
    match standing {
        Standing::NoDaemon { .. } => {
            return daemon_text(standing, s, command, options.locked, zone);
        }
        Standing::Checkpoint => return Ok(checkpoint_text(s, now, command)),
        _ => {}
    }
    let next = next_step(standing, false, zone)?;
    let paths: Vec<JsString> = files
        .iter()
        .map(|f| from_base(options.base.as_ref(), &f.path))
        .collect();
    let reason = reason_words(&next, &paths, command);
    let step = if options.remote_lost && matches!(standing, Standing::Runner { .. }) {
        js![
            "Squeal calls the lost remote again by itself, or at once on `",
            command,
            " run --all --wait`"
        ]
    } else {
        step_text(&next.step, &paths, command)
    };
    let head = if files.is_empty() {
        reason
    } else {
        js![
            plural(files.len() as f64, "test file"),
            " ",
            words_of(standing, reason),
            ": ",
            shown_text(files)
        ]
    };
    Ok(if step.is_empty() {
        head
    } else {
        js![head, "; ", step]
    })
}

/// `wordsOf(kind, reason)`: a reason that does not read after "N test files" says what they
/// lack first.
fn words_of(standing: &Standing, reason: JsString) -> JsString {
    match standing {
        Standing::NoInstall { .. } | Standing::SetupFailed | Standing::Runner { .. } => {
            js!["without a result, ", reason]
        }
        Standing::NoResult { .. } => {
            let prefix = "no result: ";
            let p: Vec<u16> = prefix.encode_utf16().collect();
            if reason.units().take(p.len()).eq(p.iter().copied()) {
                js![
                    "without a result: ",
                    reason.slice(p.len(), reason.len_utf16())
                ]
            } else {
                reason
            }
        }
        Standing::Unlisted { .. } => js!["queued, ", reason],
        _ => reason,
    }
}

/// `shownText(files)`: `a, b, c and 21 more`, the project leading each path.
pub(crate) fn shown_text(files: &[TestFileRef]) -> JsString {
    let shown: Vec<JsString> = files
        .iter()
        .take(OUTSTANDING_FILES_SHOWN)
        .map(test_file_text)
        .collect();
    let shown = js::join(&shown, ", ");
    if files.len() > OUTSTANDING_FILES_SHOWN {
        js![
            shown,
            " and ",
            num((files.len() - OUTSTANDING_FILES_SHOWN) as f64),
            " more"
        ]
    } else {
        shown
    }
}

/// `daemonText(standing, s, command, locked)`: no daemon validates, why, and what starts one.
fn daemon_text(
    standing: &Standing,
    s: &WorkSnapshot,
    command: &JsString,
    locked: bool,
    zone: &dyn Zone,
) -> Result<JsString, InvalidTime> {
    let Standing::NoDaemon { revision, .. } = standing else {
        unreachable!("daemon_text takes a no-daemon standing")
    };
    if let Some(stopping) = s.daemon.stopping() {
        return Ok(js![
            "the daemon is ",
            stopping_state(stopping, None)?,
            "; results are as of revision ",
            num(*revision),
            "; ",
            stopping_next(stopping, command)
        ]);
    }
    let next = next_step(standing, false, zone)?;
    let reason = reason_words(&next, &[], command);
    let start = step_text(&next.step, &[], command);
    let Daemon::Down(down) = &s.daemon else {
        return Ok(js![reason, "; ", start]);
    };
    match stop_of(Some(&s.daemon)) {
        Some(Stop::UntilStart) => {
            return Ok(js![
                reason,
                "; ",
                until_start_text(command),
                ": no edit or Git operation starts one; ",
                start
            ]);
        }
        Some(Stop::UntilEdit) => {
            return Ok(js![
                reason,
                "; stopped by request (`",
                command,
                " stop`): a hook starts one at the next edit, or ",
                start,
                ". ",
                hold_across_edits_text(command)
            ]);
        }
        None => {}
    }
    // `startText` is read only where TypeScript reads it: it can throw.
    if let Some(age) = down.heartbeat_late
        && start_text(&s.daemon, locked)?.is_none()
    {
        return Ok(js![
            "the daemon's heartbeat is late: ",
            late_heartbeat_detail(age, down.since)?,
            "; results are as of revision ",
            num(*revision),
            "; ",
            start,
            " once it has exited"
        ]);
    }
    Ok(match &down.died {
        None => js![
            reason,
            "; ",
            start_text(&s.daemon, locked)?.unwrap_or(start)
        ],
        Some(died) => js![
            reason,
            "; it ",
            death_text(died),
            "; ",
            start,
            ". ",
            DEATH_CAUSE
        ],
    })
}

/// `startText(daemon, locked)`: what a text says of a starting daemon in place of `squeal
/// start`; `None` when no start is read.
pub fn start_text(daemon: &Daemon, locked: bool) -> Result<Option<JsString>, InvalidTime> {
    if let Daemon::Down(d) = daemon
        && d.start_stopped
    {
        return Ok(Some(start_stopped_text(d.starting_since)?.into()));
    }
    let marked = matches!(daemon, Daemon::Down(d) if d.starting_since.is_some());
    Ok((locked || marked).then(|| locked_text(daemon).into()))
}

/// `lockedText(daemon)`: `SPAWNED_TEXT` while only a hook's spawn mark says it starts.
pub fn locked_text(daemon: &Daemon) -> &'static str {
    match daemon {
        Daemon::Down(d) if d.start_mark == Some(crate::daemon::StartMark::Spawn) => SPAWNED_TEXT,
        _ => LOCKED_TEXT,
    }
}

/// `checkpointText(s, now, command)`: a checkpoint in progress, with what it has done.
fn checkpoint_text(s: &WorkSnapshot, now: f64, command: &JsString) -> JsString {
    let Some(c) = &s.checkpoint else {
        return "a checkpoint in progress".into();
    };
    let what = if c.run_all {
        format!("`run --all` requested at revision {}", num(c.revision))
    } else {
        format!("the baseline from revision {}", num(c.revision))
    };
    let done = format!("{} of {} done", num(c.done), plural(c.total, "test file"));
    js![
        "a checkpoint in progress: ",
        what,
        ", started ",
        age_text(now - c.started_at),
        " ago: ",
        done,
        "; `",
        command,
        " run --all --wait` waits for it"
    ]
}
