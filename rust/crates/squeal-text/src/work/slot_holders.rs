//! The text of `src/core/status/slot-holders.ts`: who holds the slow slot while this worktree's
//! daemon waits for it. The slot's reads (`slowSlotOf`) are the snapshot's `slowSlot`, which
//! `squeal-sections` reads; each holder's `heldMs` was measured at that read.

use squeal_json::JsString;

use crate::js;
use crate::js::{js_max, num};
use crate::words::{duration_text, plural};
use crate::work::views::{HeldSlot, Holder, SlotHolding, WorkSnapshot};

/// `slowSlotLines(s)`: `Slow slot: held by ...`, while the daemon waits for it.
pub fn slow_slot_lines(s: &WorkSnapshot) -> Vec<JsString> {
    s.slow_slot
        .iter()
        .map(|slot| js!["Slow slot: ", slot_holders_text(slot)])
        .collect()
}

/// `slotHoldersText(slot)`: `held by ...` for one permit and one holder, else `3 of 4 permits
/// held: 2 by ...; 1 by ...`, or that none is held now.
pub fn slot_holders_text(slot: &HeldSlot) -> JsString {
    let holders = &slot.holders;
    if holders.is_empty() {
        return "no permit is held now; this worktree's daemon takes one on its next pass".into();
    }
    if slot.permits == 1.0 && holders.len() == 1 {
        return match &holders[0] {
            Holder::Holds(h) => js!["held by ", by_text(h)],
            Holder::Missing { .. } => "held; its lock file records no holder".into(),
            Holder::Unreadable { .. } => "held; its holder record cannot be read".into(),
        };
    }
    let held = holders.iter().fold(0.0, |sum, h| sum + h.permits());
    let parts: Vec<JsString> = holders
        .iter()
        .map(|h| match h {
            Holder::Holds(holding) => js![num(holding.permits), " by ", by_text(holding)],
            Holder::Missing { permits } => {
                js![num(*permits), " whose lock file records no holder"]
            }
            Holder::Unreadable { permits } => {
                js![num(*permits), " whose holder record cannot be read"]
            }
        })
        .collect();
    js![
        num(held),
        " of ",
        plural(slot.permits, "permit"),
        " held: ",
        js::join(&parts, "; ")
    ]
}

/// `byText(h)`: `/wt/b (pid 4242) for 3 min, running a, with 2 more slow test files queued
/// there`, or a stale record.
fn by_text(h: &SlotHolding) -> JsString {
    let who = if h.own {
        JsString::from("this worktree")
    } else {
        match &h.root {
            Some(root) => root.clone(),
            None => js!["worktree ", h.worktree_id, " of another repository"],
        }
    };
    if !h.live {
        return js![
            "pid ",
            num(h.pid),
            " of ",
            who,
            ", which is not running: a stale holder record, ",
            duration_text(h.held_ms),
            " old"
        ];
    }
    js![
        who,
        " (pid ",
        num(h.pid),
        ") for ",
        duration_text(h.held_ms),
        work_text(h)
    ]
}

/// `workText(h)`: what the holder's worktree runs or has pending.
fn work_text(h: &SlotHolding) -> JsString {
    if let Some(running) = &h.running {
        let count = running.len() as f64;
        let rest = js_max(0.0, h.pending.unwrap_or(count) - count);
        let queued = if rest == 0.0 {
            String::new()
        } else {
            format!(
                ", with {} queued there",
                plural(rest, "more slow test file")
            )
        };
        return js![", running ", listed(running), queued];
    }
    match h.pending {
        None => JsString::new(),
        Some(p) => format!(", with {} pending there", plural(p, "slow test file")).into(),
    }
}

/// `listed(names)`: `a`, `a and b`, `a, b and c`; `""` for none.
fn listed(names: &[JsString]) -> JsString {
    match names.split_last() {
        None => JsString::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => js![js::join(rest, ", "), " and ", last],
    }
}
