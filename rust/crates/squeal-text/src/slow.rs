//! `src/core/state/slow-text.ts`: the slow-tier line and the words lane lines share.

use squeal_json::JsString;

use crate::group::GroupWords;
use crate::js;
use crate::js::num;
use crate::views::{
    Activity, HolderKind, Lane, LaneWait, SlotHolders, SlotWait, SlowPending, TierHeader,
};
use crate::words::{duration_text, plural, test_file_text};
use crate::zone::{Zone, clock_text};

/// `WAITING_FOR`: a published wait's words.
fn waiting_for(wait: LaneWait) -> &'static str {
    match wait {
        LaneWait::Fast => "fast test files",
        LaneWait::Idle => "the agent to pause",
        LaneWait::Slot => {
            "capacity (whether the slow slot or the shared worker pool holds it is not known)"
        }
        LaneWait::Pool => "the shared worker pool",
        LaneWait::Load => "host load to drop",
    }
}

/// `slotWaitText(slot, why)`: `the slow slot (in use)`, or the turn it gave to a waiter.
pub fn slot_wait_text(slot: &JsString, why: SlotWait) -> JsString {
    let tail = match why {
        SlotWait::InUse => " (in use)",
        SlotWait::Free => " (taken at its last try, free now)",
        SlotWait::Held => " (taken at its last try)",
        SlotWait::Turn => " (its turn went to another worktree that waits for it)",
    };
    js![slot, tail]
}

/// `SLOT_HELD`: live holders in other worktrees hold every permit of the slot.
const SLOT_HELD: &str = "the slow slot another worktree's slow tier holds";

/// `slotHeld(slot)`.
fn slot_held(slot: Option<&SlotHolders>) -> bool {
    let Some(slot) = slot else { return false };
    let held = slot.holders.iter().fold(0.0, |sum, h| sum + h.permits);
    held >= slot.permits
        && slot
            .holders
            .iter()
            .all(|h| h.kind == HolderKind::Live && h.own != Some(true))
}

/// `filesText(paths)`: `a`, `a and b`, `a, b and 2 more`.
fn files_text(paths: &[JsString]) -> JsString {
    match paths {
        [a] => a.clone(),
        [a, b] => js![a, " and ", b],
        [a, b, ..] => js![a, ", ", b, " and ", num((paths.len() - 2) as f64), " more"],
        // `a ?? ""` and `${undefined}`: no caller passes fewer than one path.
        [] => "undefined, undefined and -2 more".into(),
    }
}

/// `LaneWords`: how a lane's line words what its files wait for and run as.
pub enum LaneWords<'a> {
    /// The slow tier's (`slowWords`), with the slot's holders when status read them.
    Slow(Option<&'a SlotHolders>),
    /// A configured group's (`groupWords`).
    Group(GroupWords<'a>),
}

impl LaneWords<'_> {
    fn waiting_for(&self, wait: LaneWait, slot: Option<SlotWait>) -> JsString {
        match self {
            LaneWords::Slow(holders) => {
                if wait != LaneWait::Slot {
                    return waiting_for(wait).into();
                }
                if slot_held(*holders) {
                    return SLOT_HELD.into();
                }
                match slot {
                    None => waiting_for(LaneWait::Slot).into(),
                    Some(why) => slot_wait_text(&"the slow slot".into(), why),
                }
            }
            LaneWords::Group(group) => group.waiting_for(wait, slot),
        }
    }

    fn files(&self) -> JsString {
        match self {
            LaneWords::Slow(_) => "slow files".into(),
            LaneWords::Group(group) => js![group.name(), " files"],
        }
    }
}

/// `sharedWaitText(wait)`: a wait's words that name no lane (the pause, the pool, the load).
pub fn shared_wait_text(wait: LaneWait) -> &'static str {
    waiting_for(wait)
}

/// `pendingText(pending, activity, late, words)`: what a lane's pending files are doing.
pub fn pending_text(
    pending: f64,
    activity: Option<&Activity>,
    late: bool,
    words: &LaneWords<'_>,
    zone: &dyn Zone,
) -> JsString {
    let Some(activity) = activity else {
        return js![num(pending), " pending"];
    };
    let reported = if late { "last reported " } else { "" };
    let (path, paths, since, last_duration_ms) = match activity {
        Activity::Waiting { wait, slot } => {
            let what = words.waiting_for(*wait, *slot);
            return js![num(pending), " pending, ", reported, "waiting for ", what];
        }
        Activity::Running {
            path,
            paths,
            since,
            last_duration_ms,
        } => (path, paths, *since, *last_duration_ms),
    };
    let paths = paths.clone().unwrap_or_else(|| vec![path.clone()]);
    let several = paths.len() > 1;
    let since = clock_text(since, zone);
    let last = match last_duration_ms {
        None => "no earlier run".to_owned(),
        Some(ms) => {
            let longest = if several { "longest " } else { "" };
            format!("{longest}last run {}", duration_text(ms))
        }
    };
    let what = if several {
        js![
            num(paths.len() as f64),
            " ",
            words.files(),
            " since ",
            since,
            ": ",
            files_text(&paths)
        ]
    } else {
        js![path, " since ", since]
    };
    let running = js![reported, "running ", what, " (", last, ")"];
    if pending == paths.len() as f64 {
        running
    } else {
        js![num(pending), " pending, ", running]
    }
}

/// A revision as a template writes `RevisionNumber | null`.
fn revision(at: Option<f64>) -> String {
    at.map_or_else(|| "null".to_owned(), num)
}

/// `currentText(tier)`: `current at revision 4`, or `current at revisions 4 to 6`.
pub fn current_text(lane: &Lane) -> String {
    match lane.current_up_to {
        None => format!("current at revision {}", revision(lane.current_at)),
        Some(up_to) => format!(
            "current at revisions {} to {}",
            revision(lane.current_at),
            num(up_to)
        ),
    }
}

/// `slowTierText(header, command)`: the slow-tier line; `None` without a slow tier.
pub fn slow_tier_text(
    header: &TierHeader,
    command: &JsString,
    zone: &dyn Zone,
) -> Option<JsString> {
    let tier = header.slow_tier.as_ref()?;
    let lane = &tier.lane;
    let stop = stop_text(tier);
    if lane.test_files == 0.0 {
        return Some(js!["Slow tier: no slow test files listed yet; ", stop, "."]);
    }
    let mut parts: Vec<JsString> = Vec::new();
    if lane.current > 0.0 {
        parts.push(format!("{} {}", num(lane.current), current_text(lane)).into());
    }
    if lane.pending > 0.0 {
        let words = LaneWords::Slow(header.slow_slot.as_ref());
        parts.push(pending_text(
            lane.pending,
            lane.activity.as_ref(),
            header.late(),
            &words,
            zone,
        ));
    }
    if lane.not_run > 0.0 {
        let at = num(header.revision);
        parts.push(format!("{} not run at revision {at}", num(lane.not_run)).into());
    }
    let open = lane.test_files - lane.current;
    let runs = if open <= 0.0 {
        JsString::new()
    } else {
        js!["; ", slow_wait_text(command, open)]
    };
    Some(js![
        "Slow tier: ",
        plural(lane.test_files, "test file"),
        "; ",
        js::join(&parts, "; "),
        ". ",
        capitalized(&stop.as_str().into()),
        runs,
        "."
    ])
}

/// `slowWaitText(command, open)`: the one wait for the results of `open` slow files.
pub fn slow_wait_text(command: &JsString, open: f64) -> JsString {
    let results = if open == 1.0 {
        "its result"
    } else {
        "their results"
    };
    js![
        "`",
        command,
        " run --slow --wait 60000` waits for ",
        results
    ]
}

/// `slowAffectedText(slow, command)`: the slow files among the affected checks' pending work,
/// and the wait for them; empty with none pending.
pub fn slow_affected_text(slow: Option<&SlowPending>, command: &JsString) -> JsString {
    let Some(slow) = slow else {
        return JsString::new();
    };
    let n = slow.test_files;
    if n == 0.0 {
        return JsString::new();
    }
    let shown: Vec<JsString> = slow.files.iter().flatten().map(test_file_text).collect();
    let rest = n - shown.len() as f64;
    let named = if shown.is_empty() {
        JsString::new()
    } else if rest > 0.0 {
        js![" ", js::join(&shown, ", "), " and ", num(rest), " more"]
    } else {
        js![" ", listed(&shown)]
    };
    let named = if named.is_empty() {
        JsString::new()
    } else {
        js![",", named]
    };
    let wait = slow_wait_text(command, n);
    js![
        "; among them ",
        plural(n, "slow test file"),
        named,
        ": ",
        wait
    ]
}

/// `listed(names)`: `a`, `a and b`, `a, b and c`.
fn listed(names: &[JsString]) -> JsString {
    match names.split_last() {
        None => JsString::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => js![js::join(rest, ", "), " and ", last],
    }
}

/// `stopText(tier)`: what Squeal or Stop does about the slow files.
fn stop_text(tier: &crate::views::SlowTier) -> String {
    let lane = &tier.lane;
    if let Some(ms) = lane.stop_wait_ms {
        let holds = holds_text(tier.max_holds);
        return format!(
            "Stop waits up to {} for them or holds the agent {holds}",
            duration_text(ms)
        );
    }
    let when = slow_runs_when(tier.pauses_only);
    if lane.not_run == 0.0 {
        return format!("Squeal runs them {when}");
    }
    if lane.pending == 0.0 {
        return format!("Squeal {} them", lane.not_queued());
    }
    let rest = lane.not_queued();
    format!("Squeal runs the pending ones {when} and {rest} the rest")
}

/// `holdsText(maxHolds)`: `once`, or `up to N times in a turn`.
pub fn holds_text(max_holds: Option<f64>) -> String {
    match max_holds {
        // `maxHolds <= 1` is false for `NaN` too.
        Some(n) if n > 1.0 || n.is_nan() => format!("up to {} times in a turn", num(n)),
        _ => "once".to_owned(),
    }
}

/// `slowRunsWhen(tier)`: when Squeal runs queued slow files.
pub fn slow_runs_when(pauses_only: Option<bool>) -> &'static str {
    if pauses_only == Some(true) {
        "when the agent pauses"
    } else {
        "after the fast tests"
    }
}

/// `capitalized(text)`: the first code unit in upper case. Every caller's text starts with an
/// ASCII letter (`Squeal ...`, `Stop ...`), so only ASCII is mapped; another first unit is kept.
pub(crate) fn capitalized(text: &JsString) -> JsString {
    let mut units: Vec<u16> = text.units().collect();
    if let Some(first) = units.first_mut()
        && let Ok(c) = u8::try_from(*first)
    {
        *first = u16::from(c.to_ascii_uppercase());
    }
    JsString::from_utf16(units)
}
