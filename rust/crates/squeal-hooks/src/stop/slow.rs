mod progress;
pub use progress::*;

use super::{Daemon, Hold, Pending, Required, View, pending};
use crate::{Harness, MAX_WAIT_MS};
use std::collections::HashSet;

const OUTER_MS: u64 = 3_600_000;
const HANDOFF_MS: u64 = 3_000;
const SLACK_MS: u64 = 2_000;
const DOWN_MS: u64 = 10_000;
const REQUEST_MS: u64 = 2_000;
const POLL_MS: u32 = 250;

/// One waiting entry. Does not retain evidence, an engine handle or a delivery reservation.
#[derive(Clone)]
pub struct Slow {
    harness: Harness,
    last_ms: u64,
    exportable: bool,
    bound: bool,
    started: u64,
    turn: u64,
    handoff: Option<u64>,
    wait_ms: f64,
    waiting_since: Option<u64>,
    asked: HashSet<String>,
    down_since: Option<u64>,
    done: bool,
}

#[derive(Debug, PartialEq)]
pub enum SlowAction<'a> {
    Pending(Pending),
    ReadTree {
        by_ms: u64,
    },
    /// All groups in parallel, sharing one deadline. No replay on ambiguous outcome.
    Request {
        groups: Vec<&'a str>,
        by_ms: u64,
    },
    /// Take this idle turn AND count a hold before preparing any news at this revision.
    TakeTurn(Hold<'a>),
    Silent,
}

fn names_fit<'a>(
    mut names: impl ExactSizeIterator<Item = &'a String>,
    groups: usize,
    bytes: usize,
) -> bool {
    names.len() <= groups
        && names
            .try_fold(bytes, |left, name| left.checked_sub(name.capacity()))
            .is_some()
}

impl Slow {
    /// Call only for an unguarded main StopSlow. On Some, write the harness/version Record
    /// for the pinned registration BEFORE polling, even at max holds or on sequential hosts.
    pub fn begin(
        harness: Harness,
        started: u64,
        turn: u64,
        wait_ms: f64,
        required: &Required<'_>,
    ) -> Option<Self> {
        harness.traits().waiting_stop?;
        required.enabled().then(|| Self {
            harness,
            last_ms: started,
            exportable: wait_ms.is_finite() && wait_ms >= 0.0,
            bound: false,
            started,
            turn,
            handoff: None,
            wait_ms: wait_ms.clamp(0.0, f64::from(MAX_WAIT_MS)),
            waiting_since: None,
            asked: HashSet::new(),
            down_since: None,
            done: false,
        })
    }

    /// Admission check for parking a continuation. Never forget an earlier request.
    pub fn fits(&self, groups: usize, bytes: usize) -> bool {
        names_fit(self.asked.iter(), groups, bytes)
    }

    pub fn deadline(&self) -> u64 {
        self.started.saturating_add(OUTER_MS)
    }

    /// When the wait for the required groups ends, or would end if it began now.
    pub fn groups_until(&self, now: u64) -> u64 {
        self.group_deadline(self.waiting_since.unwrap_or(now))
    }

    /// Use the writer's live snapshot for a terminal decision. A poll on a stale read may
    /// suggest dispatch, never authorize a takeover. A lost pin cancels instead of polling.
    pub fn poll<'a>(
        &mut self,
        now: u64,
        view: &View<'_>,
        required: &Required<'a>,
    ) -> SlowAction<'a> {
        if now < self.last_ms {
            self.done = true;
            return SlowAction::Silent;
        }
        self.last_ms = now;
        self.bound |= view.endpoint;
        let action = self.step(now, view, required);
        self.done = matches!(action, SlowAction::Silent | SlowAction::TakeTurn(_));
        action
    }

    /// Capture the durable handoff identity alongside the first observation of this stamp.
    pub fn accepted_handoff(&self) -> Option<u64> {
        self.handoff
    }

    fn accepts(&self, stamp: u64, now: u64) -> bool {
        let since = self.started.saturating_sub(SLACK_MS);
        let by = self.started.saturating_add(HANDOFF_MS);
        (since..=by.min(now)).contains(&stamp)
    }

    fn group_deadline(&self, start: u64) -> u64 {
        let by = start
            .saturating_add(self.wait_ms.ceil() as u64)
            .min(self.deadline());
        match self.down_since {
            Some(since) => by.min(since.saturating_add(DOWN_MS)),
            None => by,
        }
    }

    fn step<'a>(&mut self, now: u64, view: &View<'_>, required: &Required<'a>) -> SlowAction<'a> {
        if self.done
            || self.turn != view.turn
            || !required.available(view.holds)
            || now >= self.deadline()
        {
            return SlowAction::Silent;
        }
        if let Some(at) = self.handoff {
            if !view.idle || view.handoff_ms != Some(at) {
                return SlowAction::Silent;
            }
        } else {
            let by = self.started.saturating_add(HANDOFF_MS);
            let stamp = view
                .handoff_ms
                .filter(|at| view.idle && self.accepts(*at, now));
            let Some(at) = stamp else {
                return if now < by {
                    SlowAction::Pending(pending(now, by, POLL_MS))
                } else {
                    SlowAction::Silent
                };
            };
            self.handoff = Some(at);
            if view.needs_tree() {
                return SlowAction::ReadTree {
                    by_ms: now.saturating_add(1_000).min(self.deadline()),
                };
            }
        }
        if view.unchanged() {
            return SlowAction::Silent;
        }
        // Handoff and Git precede the group budget. Never reset it, including on a rekey.
        let start = *self.waiting_since.get_or_insert(now);
        if view.daemon == Daemon::Down {
            self.down_since.get_or_insert(now);
        } else {
            self.down_since = None;
        }
        let by = self.group_deadline(start);
        if view.daemon != Daemon::StoppedByRequest && now < by && required.open() {
            let request_by = start
                .saturating_add(self.wait_ms as u64)
                .min(by)
                .min(now.saturating_add(REQUEST_MS));
            if now < request_by {
                let groups: Vec<_> = required
                    .requests()
                    .filter(|&g| !self.asked.contains(g) && self.asked.insert(g.to_owned()))
                    .collect();
                if view.endpoint && !groups.is_empty() {
                    return SlowAction::Request {
                        groups,
                        by_ms: request_by,
                    };
                }
            }
            return SlowAction::Pending(pending(now, by, POLL_MS));
        }
        let elapsed = (now.saturating_sub(start) as f64).min(self.wait_ms);
        required
            .hold(view, true, Some(elapsed))
            .map_or(SlowAction::Silent, SlowAction::TakeTurn)
    }
}

#[test]
fn retained_groups_must_fit_both_limits_across_polls() {
    let mut slow = Slow::begin(
        Harness::ClaudeCode,
        0,
        0,
        1000.,
        &Required {
            tests: &["a"],
            ..Default::default()
        },
    )
    .unwrap();
    let view = View {
        idle: true,
        handoff_ms: Some(0),
        endpoint: true,
        ..Default::default()
    };
    for group in ["a", "é", "a"] {
        let groups = [group];
        slow.poll(
            1,
            &view,
            &Required {
                tests: &groups,
                open_tests: &groups,
                ..Default::default()
            },
        );
    }
    assert!(slow.fits(2, 3));
    assert!(!slow.fits(1, 3));
    assert!(!slow.fits(2, 2));
}
