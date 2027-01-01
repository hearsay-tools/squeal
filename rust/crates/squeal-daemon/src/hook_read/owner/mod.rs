//! One registered worktree, never a lookup by the client's current directory.
mod command;
mod durable;
mod lists;
mod projection;
pub use command::Command;
#[cfg(all(test, feature = "daemon-allocator"))]
pub(super) use durable::closures;
pub(crate) use projection::Opening;

use super::{Moved, Walks};
use crate::{
    consumers::Pin,
    context,
    registration::{Handle, SLOW, evidence::Evidence},
    scratch::Scratch,
    socket::Settings,
    test_news::{self, Movement, Told},
    writer,
};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::Process;
use squeal_policy::load_bounded_policy;
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{
    io,
    sync::Arc,
    time::{Duration, Instant},
};

pub struct Owner<'a> {
    scratch: &'a Scratch,
    handle: &'a Handle,
    env: WorktreeEnv,
    stop: Option<std::sync::OnceLock<Arc<Evidence>>>,
    /// Bound for a tool or prompt hook, by `answers`.
    answers: bool,
    once: Option<Once>,
}

/// A read whose one comparison with the disk comes after it.
struct Once {
    began: Instant,
    /// When a comparison before the read would have given up.
    by: Instant,
    /// That comparison found a change, or did not end by `look_until`.
    unproven: std::sync::atomic::AtomicBool,
}

impl<'a> Owner<'a> {
    /// Call on the service's retained handle and settings, outside the registry lock.
    pub fn bind(
        scratch: &'a Scratch,
        handle: &'a Handle,
        s: &Settings,
        registration: &str,
    ) -> io::Result<Self> {
        if registration != handle.incarnation() || !handle.matches(s) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        scratch.validate_root(&s.root)?;
        let env = s.worktree_env(handle.temp())?;
        Ok(Self {
            scratch,
            handle,
            env,
            stop: None,
            answers: false,
            once: None,
        })
    }

    pub fn environment(&self) -> &WorktreeEnv {
        &self.env
    }

    pub(crate) fn handle(&self) -> &Handle {
        self.handle
    }

    /// Pending lanes only. Never used as the input to a fresh projection.
    pub fn inspect(&self, end: Instant) -> io::Result<Evidence> {
        self.scratch.validate_root(self.env.root())?;
        self.handle.hook_status(end)
    }
    /// Then no publication covers the files that are kept without a key.
    pub(crate) fn runner_fails(&self) -> bool {
        self.handle.last().is_ok_and(|o| o.failed_runners > 0)
    }
}

/// The evidence is private: a caller cannot substitute a pending inspection or mutate a key.
pub struct Cut<'a> {
    owner: &'a Owner<'a>,
    evidence: Arc<Evidence>,
    end: Instant,
    /// For the news of a tool hook, before the projection.
    pub(super) allow_foreign_walks: bool,
    /// `Plan::Told`: for a draft that names files, and leaves out the withheld.
    pub(super) told: bool,
}

/// All borrowed from, or verified in, this one main read. The callback must not wait.
pub struct Inputs<'a> {
    pub evidence: &'a Evidence,
    pub external: &'a context::External,
    pub closures: &'a [Option<Vec<squeal_json::JsString>>],
    pub read: test_news::Read,
    pub status: context::Status,
    /// Set by what reads the text of all lists itself.
    pub(crate) lists: &'a std::cell::Cell<bool>,
}

/// How a hook with news compares the publication with the disk. The comparison
/// after the read is the proof of its message.
#[cfg(feature = "daemon-allocator")]
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Compare {
    /// Also before the read: an edit is then found sooner.
    Twice,
    /// Not before it, for the first read after a tool. Where it finds a change
    /// or does not end, the hook tells what is recorded (032-691).
    After,
    /// Not before it where the last one was slow: two would not end in time.
    OnceIfSlow,
    /// As `Twice`, for a hook that waits a short time only: it owes the report
    /// of a commit (032-690).
    Soon,
    /// Not before it. For a hook that tells nothing else without the proof, so
    /// that nothing is lost if it does not end either (032-625).
    Once,
    /// Not at all: the engine is not asked, and the news is told as recorded.
    Never,
}

/// Only for immediate actions. A receipt instead compares the prior consumer marks.
pub struct Guard {
    handle: Handle,
    evidence: Arc<Evidence>,
    end: Instant,
    worktree: String,
    pub(super) allow_edit_launch: bool,
    allow_foreign_walks: bool,
    tests: test_news::Guard,
    mark: durable::Mark,
}

impl Owner<'_> {
    /// Also available independently for historical reads (without engine evidence).
    pub fn external(
        &self,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        end: Instant,
    ) -> io::Result<context::External> {
        context::External::acquire(
            self.scratch,
            &self.env,
            at,
            process,
            live,
            squeal_keys::volatile::VtPattern::Node24_21,
            end,
        )
    }

    /// Compare the ready publication to disk during a flight instead of
    /// queuing discovery behind it. Still project and recheck the cut.
    pub fn fresh(&self, end: Instant) -> io::Result<Cut<'_>> {
        self.scratch.validate_root(self.env.root())?;
        self.cut(self.handle.fresh(end)?, end)
    }

    // One synchronous fast Stop loop. A tree read or missed End starts
    // another attempt. Never carry the cut into another poll or invocation.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn start_stop_attempt(&mut self) {
        self.stop = Some(Default::default());
    }

    /// The first cut of an attempt, kept for its projection. False when the
    /// engine does not answer and leave `rest` until `end`: it lists, or its
    /// thread is busy. False at once when it is not ready or says so, as
    /// beside a run with an edit it has not published (032-669). Any other
    /// failure stays a failure (032-545).
    ///
    /// The guard compares the publication with the disk after the read. That
    /// is the proof; a comparison here only finds a change sooner. So `After`
    /// takes the publication as it is (032-549, 032-691), and `unproven` says
    /// when what is recorded is to be read instead. Where a comparison takes
    /// longer, or none was made, the last one might not end in time: then ask
    /// here, where a miss costs only the passes. A hook whose last comparison
    /// does not end tells what is recorded (032-702), and so does the next one,
    /// without a wait.
    ///
    /// `waits`: also for an engine that settles a run (032-716).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn answers(
        &mut self,
        end: Instant,
        rest: Duration,
        compare: Compare,
        waits: bool,
    ) -> io::Result<bool> {
        const KNOWN: std::ops::Range<Duration> = Duration::from_millis(1)..SLOW.end;
        const UNREADY: Duration = Duration::from_millis(50);
        #[cfg(test)]
        super::ASKED.set(super::ASKED.get() + 1);
        let began = Instant::now();
        self.start_stop_attempt();
        self.answers = compare != Compare::Once;
        // A listing answers at its end, and a wait for that is lost. While a
        // finished run settles, its last publication still answers (032-669).
        let last = self
            .handle
            .last()
            .ok()
            // The live proof cannot cover the unkeyed files kept for a
            // failed runner. Read recorded news, as during discovery.
            .filter(|o| o.failed_runners == 0 && (o.ready || o.stands && waits));
        if self.answers && (self.handle.late(false) || last.is_none()) {
            self.handle.live()?;
            return Ok(false);
        }
        let once = match compare {
            Compare::Twice | Compare::Soon => false,
            Compare::After => KNOWN.contains(&self.handle.comparison()),
            Compare::OnceIfSlow => SLOW.contains(&self.handle.comparison()),
            Compare::Once | Compare::Never => true,
        };
        let ready = last.is_some_and(|o| o.ready);
        let rest = match compare {
            // No other read follows, only the comparison.
            Compare::Once if ready => rest.min(self.handle.comparison()),
            // It answers at once, or only when its listing ends.
            Compare::Once => end.saturating_duration_since(Instant::now() + UNREADY),
            _ if ready => rest,
            _ => rest + Duration::from_millis(300),
        };
        let by = end.checked_sub(rest).unwrap_or(end);
        self.once = (once && compare == Compare::After).then(|| Once {
            began,
            by,
            unproven: Default::default(),
        });
        let first = if once {
            self.pin_uncompared(false, by)
        } else {
            self.observe(by).map(|_| ())
        };
        match first {
            Ok(()) => Ok(true),
            Err(e) => match e.kind() {
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
                    self.handle.live()?;
                    Ok(false)
                }
                _ => Err(e),
            },
        }
    }

    /// The publication of a first read without a comparison is not current.
    #[cfg(feature = "daemon-allocator")]
    fn found_a_change(&self) {
        if let Some(once) = &self.once {
            once.unproven
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Whether the one comparison after this read found a change, or did not
    /// end in time.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn unproven(&self) -> bool {
        let unproven = |once: &Once| once.unproven.load(std::sync::atomic::Ordering::Relaxed);
        self.once.as_ref().is_some_and(unproven)
    }

    /// Another worktree's run read more in a file than its key holds (032-525),
    /// or its second result is not saved yet (032-1057).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn names_a_grown_file(&self) -> bool {
        let answer = self.stop.as_ref().and_then(|pin| pin.get());
        answer.is_some_and(|answer| answer.files.iter().any(|f| f.grown || f.ended))
    }

    /// Until when the last comparison may take, see `last_look`.
    fn look_until(&self, end: Instant) -> Instant {
        let Some(once) = &self.once else { return end };
        last_look(once, Instant::now(), self.handle.comparison(), end)
    }

    /// For a caller whose next cut ends with `confirm`, or starts again.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn pin_uncompared(&self, report: bool, end: Instant) -> io::Result<()> {
        self.scratch.validate_root(self.env.root())?;
        let cut = self.cut(self.handle.uncompared(report, end)?, end)?;
        let pin = self.stop.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        pin.set(cut.evidence)
            .map_err(|_| io::ErrorKind::InvalidData.into())
    }

    pub(super) fn observe(&self, end: Instant) -> io::Result<(Cut<'_>, bool)> {
        let Some(pin) = &self.stop else {
            return Ok((self.fresh(end)?, false));
        };
        let evidence = match pin.get() {
            Some(evidence) => evidence.clone(),
            None => {
                let cut = self.fresh(end)?;
                pin.set(cut.evidence.clone())
                    .map_err(|_| io::ErrorKind::InvalidData)?;
                return Ok((cut, true));
            }
        };
        Ok((
            Cut {
                owner: self,
                end,
                evidence,
                allow_foreign_walks: false,
                told: false,
            },
            true,
        ))
    }

    /// Try the existing publication only. None means no stable proof, not a
    /// failed registration. Compare the saved seed inside `Cut::project` and
    /// discard the projection on any error, including the final recheck.
    pub fn published(&self, end: Instant) -> io::Result<Option<Cut<'_>>> {
        self.publication(true, end)
    }

    /// The recheck after the projection is the proof. `compare`: also with the
    /// disk here, which finds a change before the read (032-1018).
    pub(crate) fn publication(&self, compare: bool, end: Instant) -> io::Result<Option<Cut<'_>>> {
        #[cfg(test)]
        if let Some(run) = super::BEFORE_FRESH.take() {
            run();
        }
        self.scratch.validate_root(self.env.root())?;
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.handle.publication(compare, end) {
            Ok(e) => self.cut(e, end).map(Some),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                self.handle.live()?;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn cut(&self, e: Evidence, end: Instant) -> io::Result<Cut<'_>> {
        if !e.fresh || e.registration != self.handle.incarnation() || e.growth.is_none() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Cut {
            owner: self,
            evidence: Arc::new(e),
            end,
            allow_foreign_walks: false,
            told: false,
        })
    }
}

impl Cut<'_> {
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    /// Acquire presence at the decision boundary, after refresh and before projection.
    pub fn project<T>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>) -> Result<T>,
    ) -> io::Result<(T, Guard)> {
        let (value, guard, _) = self.project_with_external(
            pin,
            at,
            process,
            live,
            |_| Ok(()),
            |tx, inputs, ()| project(tx, inputs),
        )?;
        Ok((value, guard))
    }

    /// Run external work (e.g. edit existence) before opening the decision
    /// snapshot. Return that same acquisition for the immediate writer guard.
    pub fn project_with_external<T, P>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        before: impl FnOnce(&context::External) -> io::Result<P>,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>, P) -> Result<T>,
    ) -> io::Result<(T, Guard, context::External)> {
        let result = self.prepare_projection(
            pin,
            at,
            process,
            live,
            |ext| Ok((before(ext)?, Walks::Decode)),
            project,
        )?;
        result.1.recheck(self.owner)?;
        Ok(result)
    }

    // Live Step callers confirm after side projections. Standalone callers
    // above still receive an already confirmed projection.
    pub(super) fn prepare_projection<T, P>(
        &self,
        pin: &Pin,
        at: i64,
        process: Option<&Process>,
        live: context::Presence,
        before: impl FnOnce(&context::External) -> io::Result<(P, Walks)>,
        project: impl FnOnce(&Transaction<'_>, Inputs<'_>, P) -> Result<T>,
    ) -> io::Result<(T, Guard, context::External)> {
        let mut external = self.owner.external(at, process, live, self.end)?;
        external.retain_previous(self.evidence.loaded())?;
        let wt = external.worktree();
        if external.policy() != self.evidence.loaded() {
            // The engine has not read the new settings yet, and no comparison
            // before this read said so.
            #[cfg(feature = "daemon-allocator")]
            self.owner.found_a_change();
        }
        if external.policy() != self.evidence.loaded() || wt != pin.key().identity().worktree_id {
            return Err(io::Error::other("policy or worktree changed"));
        }
        let (prepared, walks) = before(&external)?;
        let projection = self.projection();
        let (value, guard) = writer::snapshot(self.owner.scratch, StoreKind::Main, |tx| {
            projection.read(tx, pin, at, &external, walks, |inputs| {
                project(tx, inputs, prepared)
            })
        })?;
        Ok((value, guard, external))
    }
}

impl Guard {
    /// Repeat before submission if any work intervened. No transaction or service lock held.
    pub fn recheck(&self, owner: &Owner<'_>) -> io::Result<()> {
        self.confirm(owner)?;
        if !writer::snapshot(owner.scratch, StoreKind::Main, |tx| self.revalidate(tx))? {
            return Err(io::Error::other(Moved("durable evidence changed")));
        }
        Ok(())
    }

    /// Outside SQL only. The driver pairs this with revalidate in the same
    /// snapshot as the other main guards, not a series of independent reads.
    pub(crate) fn confirm(&self, owner: &Owner<'_>) -> io::Result<()> {
        projection::confirm(
            owner,
            &self.handle,
            &self.evidence,
            self.end,
            self.allow_edit_launch,
        )
    }

    /// Instead of another `confirm` of the same evidence some ms after it.
    #[cfg(feature = "daemon-allocator")]
    pub(super) fn stands(&self, owner: &Owner<'_>) -> io::Result<()> {
        let stands = projection::look(owner, &self.handle, &self.evidence, self.end, |h, end| {
            h.stands(&self.evidence, end)
        })?;
        match stands {
            true => Ok(()),
            false => Err(io::Error::other(Moved("engine changed"))),
        }
    }

    /// The same look, for a message that names files (032-584).
    pub(super) fn look(
        &self,
        owner: &Owner<'_>,
        told: &Told,
        edit_launch: bool,
    ) -> io::Result<Movement> {
        let after = projection::look(owner, &self.handle, &self.evidence, self.end, |h, end| {
            h.look(&self.evidence, false, end)
        })?;
        after
            .and_then(|after| told.moved(&self.evidence, after, edit_launch))
            .ok_or_else(|| io::Error::other(Moved("engine changed")))
    }

    pub(super) fn evidence(&self) -> &Evidence {
        &self.evidence
    }
    pub(super) fn live(&self) -> bool {
        self.handle.live().is_ok()
    }

    /// Supply to 103 in the writer, alongside caller-specific slot/turn and side guards.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(Instant::now() < self.end
            && self.tests.revalidate(tx)?
            && self.revalidate_inventory(tx)?)
    }

    pub(super) fn revalidate_inventory(&self, tx: &Transaction<'_>) -> Result<bool> {
        let same = if self.allow_foreign_walks {
            durable::Mark::same_but_foreign
        } else {
            durable::Mark::same
        };
        Ok(Instant::now() < self.end
            && self.handle.live().is_ok()
            && (self.tests.unchanged(tx)
                || same(
                    &self.mark,
                    &self.mark.again(tx, &self.worktree, &self.evidence)?,
                ))
            && Instant::now() < self.end)
    }
}

/// Compare the selected policy after work outside the main read, including
/// for history-only steps without an engine guard.
pub(crate) fn check_policy(
    root: &std::path::Path,
    expected: &squeal_policy::LoadedPolicy,
) -> io::Result<()> {
    // A policy write can precede its watch notification. Keep the same
    // regular file and size requirement as context::External::acquire.
    let mut disk = load_bounded_policy(root)?;
    // Reproduce the fallback only for sections that did not validate. An
    // intervening repair or any other setting change still fails equality.
    disk.retain_previous(expected);
    if &disk != expected {
        return Err(io::Error::other("policy changed"));
    }
    Ok(())
}

/// Until when the one comparison may take that comes after the read, which ends
/// `now`. What is recorded then has as much time as this read took, and that of
/// the vote. Where that leaves less than a comparison before the read has, or
/// than twice the last one, it gets as long, and all of the hook if there is no
/// time for another read. After a slow read it gets as long as that read took:
/// what slowed one slows the other. It does not end sooner than it has to: one
/// that was quick before is slow beside the runs that an edit started (032-926).
fn last_look(once: &Once, now: Instant, comparison: Duration, end: Instant) -> Instant {
    const SPARE: Duration = Duration::from_millis(100);
    let took = now - once.began;
    let least = once.by.max(now + took.max(comparison * 2));
    let most = end.checked_sub(took + SPARE).unwrap_or(least);
    let by = least.max(most);
    if by + took < end { by } else { end }
}

#[test]
fn the_last_comparison_leaves_time_for_another_read() {
    let ms = Duration::from_millis;
    let began = Instant::now();
    // As `reads` and `answers` give them to a hook of 1.8 s.
    let until = |took, comparison| {
        let (by, unproven) = (began + ms(600), Default::default());
        let once = Once {
            began,
            by,
            unproven,
        };
        let by = last_look(&once, began + ms(took), ms(comparison), began + ms(1300));
        (by - began).as_millis()
    };
    // A quick read and a quick last comparison: all but that read again.
    assert_eq!(until(70, 100), 1130);
    assert_eq!(until(230, 250), 970);
    // Twice a slow comparison, if there is time for a read after it.
    assert_eq!(until(230, 400), 1030);
    assert_eq!(until(300, 600), 1300);
    // A slow read leaves none.
    assert_eq!(until(500, 100), 1300);
}
