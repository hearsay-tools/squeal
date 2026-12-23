use super::{Cause, Daemon, Hold, Pending, Required, View, pending};
use crate::{Event, Harness};

pub enum Entry {
    Skip,
    Unregister,
    End { pending_only: bool },
    Fast(Fast),
}

/// Routes normalized short Stop and end events. StopSlow and Wait have separate entries.
pub fn enter(
    harness: Harness,
    event: &Event,
    registered: bool,
    turn: u64,
    started: u64,
    wait_ms: f64,
) -> Entry {
    let (main, active) = match *event {
        Event::Interrupt | Event::Stop { guarded: true, .. } => {
            return Entry::End {
                pending_only: false,
            };
        }
        Event::EndTurn { continued, .. } => {
            return Entry::End {
                pending_only: continued,
            };
        }
        Event::SubagentStop { fork: true, .. } => {
            return if registered {
                Entry::Unregister
            } else {
                Entry::Skip
            };
        }
        Event::SubagentStop { active, .. } => (false, active),
        Event::Stop { active, .. } => (true, active),
        Event::Settle => (true, false),
        _ => return Entry::Skip,
    };
    let quiet = main && active && matches!(harness, Harness::Codex | Harness::Antigravity);
    if (!main || quiet) && !registered {
        return Entry::Skip;
    }
    Entry::Fast(Fast {
        harness,
        turn,
        main,
        active,
        quiet,
        registered,
        started,
        wait_by: started.saturating_add(wait_ms.clamp(0.0, 1500.0).ceil() as u64),
        waited: quiet,
        read_tree: false,
        prepared: quiet,
        attempts: 0,
    })
}

#[derive(Clone)]
pub struct Fast {
    harness: Harness,
    turn: u64,
    main: bool,
    active: bool,
    quiet: bool,
    registered: bool,
    started: u64,
    wait_by: u64,
    waited: bool,
    read_tree: bool,
    prepared: bool,
    attempts: u8,
}

#[derive(Default)]
pub struct FastRead {
    /// `Record::matches` on the consumer's own slot.
    pub recorded: bool,
    /// Pending checks or pending files without checks, excluding ALL group lanes.
    pub fast_pending: bool,
    pub worktree_held: bool,
    pub lane_pending: bool,
    pub news: bool,
    pub registration_failures: bool,
    pub block_known: bool,
    pub current_failure: bool,
    pub require_full: bool,
    pub full_at_revision: bool,
    pub complexity_blocking: bool,
    pub newly_over: bool,
    /// From the blocking lint surface, excluding required tools.
    pub other_lint_failure: bool,
}

#[derive(Debug, PartialEq)]
pub enum Reason<'a> {
    CurrentFailures,
    FullSuite,
    Required(Hold<'a>),
    Code,
    Lint,
    RevisionChangedThrice,
}

#[derive(Debug, PartialEq)]
pub struct Report<'a> {
    pub revision: u64,
    /// Empty for news alone; otherwise a block in this order.
    pub reasons: Vec<Reason<'a>>,
    pub news: bool,
    pub count_hold: bool,
    pub clear_leaving: bool,
    pub unregister: bool,
    /// Append the requested-stop information line and `start` only beside speech.
    pub stopped_notice: bool,
}

#[derive(Debug, PartialEq)]
pub struct End {
    pub at_revision: Option<u64>,
    pub handoff: bool,
    /// Only after successful end. Never request groups here.
    pub nudge: bool,
    exhausted: Option<Report<'static>>,
}

impl End {
    /// Only on a confirmed guarded revision miss. None means decide again with fresh facts.
    pub fn moved(self) -> Option<Report<'static>> {
        self.exhausted
    }
}

#[derive(Debug, PartialEq)]
pub enum FastAction<'a> {
    Pending(Pending),
    ReadTree { by_ms: u64 },
    PrepareNews { register: bool },
    Speak(Report<'a>),
    End(End),
    Unregister,
    Cancelled,
}

impl Fast {
    /// Mark this child leaving before ensure, not after the fast wait.
    pub fn mark_leaving(&self) -> bool {
        !self.main
    }
    pub fn ensure_if_stale(&self) -> bool {
        !self.quiet
    }
    pub fn deadline(&self) -> u64 {
        self.started.saturating_add(2_000)
    }

    /// A missing main has no turn or policy view yet. Finish only the fast
    /// wait before registration, using the same clock and cap as a live turn.
    pub fn grace(&mut self, now: u64, pending_work: bool, held: bool) -> Option<Pending> {
        if !self.waited && now < self.wait_by && !held && pending_work {
            return Some(pending(now, self.wait_by, 100));
        }
        self.waited = true;
        None
    }

    pub fn poll<'a>(
        &mut self,
        now: u64,
        view: &View<'_>,
        required: &Required<'a>,
        read: &FastRead,
    ) -> FastAction<'a> {
        if self.turn != view.turn || now >= self.deadline() || self.attempts >= 3 {
            return FastAction::Cancelled;
        }
        if let Some(wait) = self.grace(
            now,
            read.fast_pending || required.refining,
            read.worktree_held,
        ) {
            return FastAction::Pending(wait);
        }
        let can_hold = if self.main {
            required.available(view.holds)
        } else {
            !self.active && required.enabled()
        };
        let waiting = self.harness.traits().waiting_stop;
        let elsewhere = self.main && waiting.is_some_and(|w| !w.recorded || read.recorded);
        let decides = can_hold && !elsewhere;
        let git_by = self.started.saturating_add(1_250);
        if decides
            && (!self.prepared || self.quiet)
            && !self.read_tree
            && view.needs_tree()
            && now < git_by
        {
            self.read_tree = true;
            return FastAction::ReadTree {
                by_ms: git_by.min(now.saturating_add(1_000)),
            };
        }
        let held = can_hold
            .then(|| required.hold(view, self.main, None))
            .flatten()
            .filter(|h| decides || matches!(h.cause, Cause::Failed { .. }));
        // No reservation across polls. Never wait again under prepared news.
        let record_by = self.started.saturating_add(500);
        if self.main
            && self.registered
            && view.holds == 0
            && waiting.is_some_and(|w| w.recorded)
            && !read.recorded
            && now < record_by
            && (!self.prepared || self.quiet)
            && matches!(&held, Some(h) if matches!(h.cause, Cause::Open {..}))
        {
            return FastAction::Pending(pending(now, record_by, 25));
        }
        if !self.prepared {
            self.prepared = true;
            return FastAction::PrepareNews {
                register: !self.registered,
            };
        }
        let count_hold = self.main && held.is_some();
        let reasons = self.reasons(read, held);
        let block = !reasons.is_empty();
        let news = if self.registered {
            !self.quiet && read.news && (self.main || block || self.harness != Harness::Codex)
        } else {
            read.registration_failures
        };
        if block || news {
            return FastAction::Speak(Report {
                revision: view.revision,
                reasons,
                news,
                count_hold,
                clear_leaving: !self.main && block,
                unregister: !self.main && !block,
                stopped_notice: view.daemon == Daemon::StoppedByRequest
                    && !view.unchanged()
                    && required.open(),
            });
        }
        if !self.main {
            return FastAction::Unregister;
        }
        self.attempts += 1;
        let blocking = decides
            || (can_hold && !required.lint.is_empty())
            || (!self.active
                && (read.block_known
                    || read.require_full
                    || read.complexity_blocking
                    || required.enabled()));
        FastAction::End(End {
            at_revision: blocking.then_some(view.revision),
            handoff: required.enabled(),
            nudge: read.lane_pending && view.endpoint,
            exhausted: (blocking && self.attempts == 3).then(|| Report {
                revision: view.revision,
                reasons: vec![Reason::RevisionChangedThrice],
                news: false,
                count_hold: decides,
                clear_leaving: false,
                unregister: false,
                stopped_notice: false,
            }),
        })
    }

    fn reasons<'a>(&self, read: &FastRead, held: Option<Hold<'a>>) -> Vec<Reason<'a>> {
        let mut reasons = Vec::new();
        if !self.active && read.block_known && read.current_failure {
            reasons.push(Reason::CurrentFailures);
        }
        if !self.active && read.require_full && !read.full_at_revision {
            reasons.push(Reason::FullSuite);
        }
        if let Some(hold) = held {
            reasons.push(Reason::Required(hold));
        }
        if !self.active && read.complexity_blocking && read.newly_over {
            reasons.push(Reason::Code);
        }
        if !self.active && read.other_lint_failure {
            reasons.push(Reason::Lint);
        }
        reasons
    }
}
