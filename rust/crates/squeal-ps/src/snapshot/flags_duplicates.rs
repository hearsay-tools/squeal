//! `flags.ts`' `duplicates`: D7 `duplicate`, two daemon processes of one root. Without lock
//! state (D10) each is flagged once all have waited past the `no-lock` bound; otherwise by lock
//! file (`reviews/wave-5.md` B2). The rule is TypeScript's comment, kept there.

use crate::model::checkouts::PsFlag;
use crate::model::discover::FoundDaemon;
use crate::model::pids::PidMap;

use super::flags::{FlagContext, NO_LOCK_MARGIN_MS, pid_text};
use super::model::{LocksRead, flag_of};
use super::units::NO_BOOT;

fn pids(daemons: &[&FoundDaemon]) -> String {
    daemons
        .iter()
        .map(|d| pid_text(d.row.pid))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `daemon <pid> holds`, or `daemons <pids> held`.
fn held_by(daemons: &[&FoundDaemon]) -> String {
    if daemons.len() == 1 {
        format!("daemon {} holds", pids(daemons))
    } else {
        format!("daemons {} held", pids(daemons))
    }
}

pub(super) fn duplicates(c: &FlagContext<'_, '_>) -> PidMap<Vec<PsFlag>> {
    // A `Map` keyed by root, in insertion order.
    let mut by_root: Vec<(&str, Vec<&FoundDaemon>)> = Vec::new();
    for d in &c.model.discovery.daemons {
        let Some(root) = d.root.as_deref() else {
            continue;
        };
        match by_root.iter_mut().find(|(r, _)| *r == root) {
            Some((_, group)) => group.push(d),
            None => by_root.push((root, vec![d])),
        }
    }
    let mut out: PidMap<Vec<PsFlag>> = PidMap::new();
    let mut add = |d: &FoundDaemon, reason: String, command: String| {
        out.insert(d.row.pid, vec![flag_of("duplicate", reason, Some(command))]);
    };
    for (root, group) in &by_root {
        if group.len() < 2 {
            continue;
        }
        let waited = |d: &FoundDaemon| -> bool {
            let age = c.age_of(&d.row);
            if age.is_none() {
                c.name(
                    format!("daemon {} flag duplicate", pid_text(d.row.pid)),
                    NO_BOOT,
                );
            }
            age.is_some_and(|age| age > d.lock_wait_ms + NO_LOCK_MARGIN_MS)
        };
        if c.model.locks_read == LocksRead::None {
            // `group.every(waited)`: stops at the first that has not waited.
            if !group.iter().all(|d| waited(d)) {
                continue;
            }
            for d in group {
                let others: Vec<&FoundDaemon> = group
                    .iter()
                    .copied()
                    .filter(|o| !std::ptr::eq(*o, *d))
                    .collect();
                let others = pids(&others);
                add(
                    d,
                    format!(
                        "daemon {others} has its root {root} too; which holds the lock is unknown"
                    ),
                    format!(
                        "kill {}  # or {others}: whichever holds no lock",
                        pid_text(d.row.pid)
                    ),
                );
            }
            continue;
        }
        // A `Map` keyed by lock path (`null` a key too), in insertion order.
        let mut by_lock: Vec<(Option<&str>, Vec<&FoundDaemon>)> = Vec::new();
        for d in group.iter().filter(|d| d.holds_lock == Some(true)) {
            let lock = d.lock_path.as_deref();
            match by_lock.iter_mut().find(|(l, _)| *l == lock) {
                Some((_, ds)) => ds.push(d),
                None => by_lock.push((lock, vec![d])),
            }
        }
        for d in group {
            match d.holds_lock {
                None => c.name(
                    format!("daemon {} flag duplicate", pid_text(d.row.pid)),
                    format!("whether it holds a lock of its root {root} is unknown"),
                ),
                Some(true) => {
                    let lock = d.lock_path.as_deref();
                    let others: Vec<&FoundDaemon> = by_lock
                        .iter()
                        .filter(|(l, _)| *l != lock)
                        .flat_map(|(_, ds)| ds.iter().copied())
                        .collect();
                    if !others.is_empty() {
                        add(
                            d,
                            format!("{} a lock of its root {root} too", held_by(&others)),
                            format!(
                                "kill {}  # or {}: keep one",
                                pid_text(d.row.pid),
                                pids(&others)
                            ),
                        );
                    }
                }
                Some(false) => {
                    if by_lock.is_empty() || !waited(d) {
                        continue;
                    }
                    let lock = d.lock_path.as_deref();
                    let mine = by_lock.iter().find(|(l, _)| *l == lock).map(|(_, ds)| ds);
                    let by: Vec<&FoundDaemon> = match mine {
                        Some(ds) => ds.clone(),
                        None => by_lock
                            .iter()
                            .flat_map(|(_, ds)| ds.iter().copied())
                            .collect(),
                    };
                    let turn = if mine.is_some_and(|ds| ds.len() > 1) {
                        " in turn"
                    } else {
                        ""
                    };
                    add(
                        d,
                        format!("{} the lock of its root {root}{turn}", held_by(&by)),
                        format!("kill {}", pid_text(d.row.pid)),
                    );
                }
            }
        }
    }
    out
}
