//! The lane and stack summary writers and the matching reader (026 D12, D21, D23).
pub use crate::pools::pool_names;
use crate::{
    connect::Step,
    dormant::{self, BREAKS},
    pools::WhenFull,
    settings::{EnvironmentMode, Planning},
};
use squeal_keys::js::is_js_whitespace;
use squeal_zone::iso::{InvalidTime, iso_string};

pub const REMOTE_SUMMARY_TOPIC: &str = "remote-lane:summary";
pub const REMOTE_POOL_TOPIC: &str = "remote-lane:pool";
pub const DORMANT_TEXT: &str = "dormant: starts on first code edit or squeal run";
pub const IDLE_RELEASED_PREFIX: &str = "remote machine released after ";
pub const FINDING_PREFIX: &str = "stack: finding a free pool of ";
pub const PREPARING_PREFIX: &str = "stack: preparing pool ";
pub const LEASE_WAIT_TEXT: &str = "waiting for lease";
const NEXT: &str = "disk measured again at the first run or wait from ";
const RETRY: &str = "Squeal tries again by itself from ";
const FORCE: &str = ", or at once after squeal pools sleep";
const LEGACY_FORCE: &str = ", or at once after squeal remote sleep";

names!(RemoteState {
    Awake => "awake", Sleeping => "sleeping", Connecting => "connecting",
    NotConnected => "not connected", DegradedDisk => "degraded-disk",
    Refused => "refused", Unreachable => "unreachable", Released => "released",
});
names!(LaneState {
    Ready => "ready", Asleep => "asleep", Connecting => "connecting",
    NotConnected => "not connected", Refused => "refused", Unreachable => "unreachable",
});

#[derive(Clone, Debug)]
pub struct LaneReport {
    pub state: LaneState,
    pub reason: Option<String>,
    pub proven_at: Option<i64>,
    pub machine: Option<String>,
    pub next_check_at: Option<i64>,
    /// From when Squeal connects again without a request.
    pub retry_at: Option<i64>,
    /// What it waits for, when that can take minutes.
    pub step: Option<Step>,
}

impl LaneReport {
    pub fn new(state: LaneState) -> Self {
        Self {
            state,
            reason: None,
            proven_at: None,
            machine: None,
            next_check_at: None,
            retry_at: None,
            step: None,
        }
    }
}

pub struct SummaryInput<'a> {
    pub provider: &'a str,
    pub machine: Option<&'a str>,
    pub lanes: &'a [&'a str],
    pub runners: &'a [&'a str],
    pub planning: Planning,
    pub environment_mode: EnvironmentMode,
    pub reports: &'a [LaneReport],
    pub degraded_disk: Option<&'a str>,
    pub released: bool,
    pub sleeps_on_idle: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Standing<'a> {
    pub state: RemoteState,
    pub reason: Option<&'a str>,
    pub next_check_at: Option<i64>,
}

pub fn remote_state<'a>(input: &SummaryInput<'a>) -> Standing<'a> {
    use RemoteState::*;
    let plain = |state| Standing {
        state,
        reason: None,
        next_check_at: None,
    };
    if input.released {
        return plain(Released);
    }
    let reports = input.reports;
    for (lane, state) in [
        (LaneState::Refused, Refused),
        (LaneState::Unreachable, Unreachable),
    ] {
        if let Some(report) = reports.iter().find(|r| r.state == lane) {
            let next_check_at = if state == Refused {
                reports.iter().filter_map(|r| r.next_check_at).min()
            } else {
                None
            };
            return Standing {
                state,
                reason: report.reason.as_deref().filter(|s| !s.is_empty()),
                next_check_at,
            };
        }
    }
    let waits = |state| Standing {
        reason: reports.iter().find_map(|r| r.step).map(Step::text),
        ..plain(state)
    };
    if reports.iter().any(|r| r.state == LaneState::Connecting) {
        return waits(Connecting);
    }
    if reports.iter().any(|r| r.state == LaneState::Ready) {
        return match input.degraded_disk {
            Some(reason) => Standing {
                reason: Some(reason),
                ..plain(DegradedDisk)
            },
            None => waits(Awake),
        };
    }
    if !reports.is_empty() && reports.iter().all(|r| r.state == LaneState::Asleep) {
        plain(Sleeping)
    } else {
        plain(NotConnected)
    }
}

pub fn remote_summary_line(input: &SummaryInput<'_>) -> Result<String, InvalidTime> {
    let Standing {
        state,
        reason,
        next_check_at,
    } = remote_state(input);
    let mut who = input.provider.to_owned();
    if let Some(m) = input.machine {
        who.push(' ');
        who.push_str(m);
    }
    let mut parts = vec![format!(
        "{who}: {state}{}",
        reason.map(|s| format!(" ({s})")).unwrap_or_default()
    )];
    if let Some(at) = next_check_at {
        parts.push(next_check_text(at, input.sleeps_on_idle)?);
    } else if matches!(state, RemoteState::Refused | RemoteState::Unreachable)
        && let Some(at) = input.reports.iter().filter_map(|r| r.retry_at).min()
    {
        parts.push(format!("{RETRY}{}", iso_string(at as f64)?));
    }
    let lanes = match input.lanes {
        [] => String::new(),
        [one] => one.to_string(),
        [others @ .., last] => format!("{} and {last}", others.join(", ")),
    };
    parts.push(format!("{lanes} runs of {}", input.runners.join(", ")));
    parts.push(format!("planning {}", input.planning));
    let keyed = input
        .reports
        .iter()
        .find_map(|r| r.machine.as_ref())
        .map(|m| format!(" ({m})"))
        .unwrap_or_default();
    parts.push(format!("environment {}{keyed}", input.environment_mode));
    if matches!(state, RemoteState::Awake | RemoteState::DegradedDisk)
        && let Some(at) = input.reports.iter().filter_map(|r| r.proven_at).max()
    {
        parts.push(format!("proven at {}", iso_string(at as f64)?));
    }
    Ok(parts.join("; "))
}

pub fn next_check_text(at: i64, sleeps: bool) -> Result<String, InvalidTime> {
    Ok(format!(
        "{NEXT}{}{}",
        iso_string(at as f64)?,
        if sleeps { FORCE } else { "" }
    ))
}

#[derive(Debug, PartialEq, Eq)]
pub struct NextCheck<'a> {
    pub at: &'a str,
    pub force: bool,
}

pub fn next_check_of(line: &str) -> Option<NextCheck<'_>> {
    line.match_indices("; ").find_map(|(i, _)| {
        let tail = line[i + 2..].strip_prefix(NEXT)?;
        let s = tail.split(';').next()?;
        let at = s
            .strip_suffix(FORCE)
            .or_else(|| s.strip_suffix(LEGACY_FORCE))
            .unwrap_or(s);
        (!at.is_empty() && !at.contains(is_js_whitespace))
            .then_some(NextCheck { at, force: s != at })
    })
}

#[derive(Clone, Copy, Debug)]
pub enum StackState<'a> {
    Dormant,
    Walking,
    /// Still part of the walk: a pool that cannot be used passes to the next.
    Preparing {
        pool: &'a str,
    },
    Remote {
        pool: &'a str,
        line: &'a str,
    },
    Local {
        pool: &'a str,
        lease: Option<&'a str>,
    },
    Here {
        forbidden: bool,
    },
    None {
        when_full: WhenFull,
    },
    Waiting {
        pools: &'a [&'a str],
    },
}

pub fn stack_summary_line(state: StackState<'_>, pools: &str, passed: &[&str]) -> String {
    let why = passed.join("; ");
    let after = if passed.is_empty() {
        String::new()
    } else {
        format!(" (passed {why})")
    };
    match state {
        StackState::Dormant => format!("stack {DORMANT_TEXT} ({pools})"),
        StackState::Walking => format!("{FINDING_PREFIX}{pools}"),
        StackState::Preparing { pool } => {
            format!("{PREPARING_PREFIX}{pool} (copying the repository, checking dependencies)")
        }
        StackState::Remote { line, .. } if line.starts_with(IDLE_RELEASED_PREFIX) => line.into(),
        StackState::Remote { pool, line } => {
            let lost = matches!(
                read_state(line),
                Some((_, RemoteState::Refused | RemoteState::Unreachable, _))
            );
            // 026 D20.6: a bound daemon never walks its stack again.
            let stays = if lost && pools != pool {
                format!(
                    "; this daemon stays with {pool}: squeal stop, then squeal start looks at each pool again ({pools})"
                )
            } else {
                String::new()
            };
            format!("pool {pool}: {line}{after}{stays}")
        }
        StackState::Local { pool, lease } => format!(
            "pool {pool}: runs are here{}{after}",
            lease.map(|l| format!(" (lease {l})")).unwrap_or_default()
        ),
        StackState::Here { forbidden: true } => format!("stack: runs are here{after}"),
        StackState::Here { forbidden: false } => {
            format!("stack: runs are here, no pool free ({why}; whenFull \"local\")")
        }
        StackState::None { when_full } => format!(
            "stack dormant: no pool free ({why}); not run until the next code edit or squeal run (whenFull \"{when_full}\")"
        ),
        StackState::Waiting { pools } => {
            format!("stack dormant: {LEASE_WAIT_TEXT}: {}", pools.join(", "))
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RemoteFacts<'a> {
    pub line: &'a str,
    pub remote: Option<&'a str>,
    pub state: Option<RemoteState>,
    pub reason: Option<&'a str>,
    pub next_check: Option<NextCheck<'a>>,
    pub planning_remote: bool,
    pub dormant: bool,
    pub lease_wait: Option<&'a str>,
    pub no_pool_free: Option<&'a str>,
    pub idle_released: bool,
}

// Deliberately keep 026-93's first `);` and single-line reason semantics.
fn read_state(line: &str) -> Option<(&str, RemoteState, Option<&str>)> {
    line.match_indices(": ").find_map(|(i, _)| {
        let tail = &line[i + 2..];
        let state = *RemoteState::ALL
            .iter()
            .find(|s| tail.starts_with(s.as_str()))?;
        let rest = &tail[state.as_str().len()..];
        let reason = if rest.is_empty() || rest.starts_with(';') {
            None
        } else {
            let text = rest.strip_prefix(" (")?;
            let reason = text
                .split_once(");")
                .map(|(s, _)| s)
                .or_else(|| text.strip_suffix(')'))?;
            if reason.contains(BREAKS) {
                return None;
            }
            Some(reason)
        };
        Some((&line[..i], state, reason))
    })
}

pub fn summary_facts(line: &str) -> RemoteFacts<'_> {
    let parsed = read_state(line);
    let state = parsed.map(|p| p.1);
    RemoteFacts {
        line,
        remote: parsed.map(|p| p.0),
        state,
        reason: parsed.and_then(|p| p.2),
        next_check: if state == Some(RemoteState::Refused) {
            next_check_of(line)
        } else {
            None
        },
        planning_remote: line.split(';').skip(1).any(|s| s == " planning remote"),
        dormant: dormant::is_dormant(line),
        lease_wait: dormant::lease_wait(line),
        no_pool_free: dormant::no_pool_free(line),
        idle_released: line.starts_with(IDLE_RELEASED_PREFIX),
    }
}
