//! One decision step for a pinned hook driver. No reservation, wait or mutation here.
mod first;
mod guard;
mod held;
#[cfg(feature = "daemon-allocator")]
mod named;
#[cfg(feature = "daemon-allocator")]
mod own_proof;
mod owner;
mod presentation;
mod project;
#[cfg(feature = "daemon-allocator")]
mod quiet;
#[cfg(feature = "daemon-allocator")]
pub(crate) use quiet::{Asked, Quiet, UNREAD};

use crate::{
    consumers::Pin,
    context::{Event, Existing, External, Presence, Status},
    delivery, hook_registration,
    lifecycle::Sides,
    registration::evidence::Evidence,
    scratch::Scratch,
    stop_facts::{self, Facts, Policy},
    test_news, writer,
};
pub use first::{FirstDecision, FirstPlan, FirstRequest, FirstSeed, FirstStop};
pub use guard::Guard;
pub(crate) use guard::{Stand, holds};
pub(crate) use held::Held;
#[cfg(feature = "daemon-allocator")]
pub(crate) use named::Question;
#[cfg(feature = "daemon-allocator")]
pub(crate) use owner::Compare;
use owner::Opening;
pub(crate) use owner::check_policy;
pub use owner::{Command, Cut, Guard as CutGuard, Inputs, Owner};
pub use presentation::Presentation;
use squeal_hooks::{Generation, Harness, Process, header::Display, news};
use squeal_json::JsString;
use squeal_keys::volatile::VtPattern;
use squeal_store::{StoreKind, repos::TestFileRef};
use squeal_worktree::WorktreeEnv;
use std::{io, sync::Arc, time::Instant};

/// The evidence no longer matches the publication this read began with. Any
/// caller must refuse; a registration may also discard everything it read
/// and start again (032-521). Never a reason to compare less.
#[derive(Debug)]
pub(crate) struct Moved(&'static str);
impl std::fmt::Display for Moved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Moved {}
impl Moved {
    pub(crate) fn sql(what: &'static str) -> rusqlite::Error {
        rusqlite::Error::ToSqlConversionFailure(Box::new(Self(what)))
    }
}

/// Also an owner that withdrew its publication or was busy during a comparison.
pub(crate) fn moved(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::WouldBlock || published(error)
}

/// Only a publication since the read, not a workspace that differs from it.
pub(crate) fn published(error: &io::Error) -> bool {
    let Some(inner) = error.get_ref() else {
        return false;
    };
    match inner.downcast_ref::<rusqlite::Error>() {
        Some(e) => is_moved(e),
        _ => inner.is::<Moved>(),
    }
}
fn is_moved(error: &rusqlite::Error) -> bool {
    matches!(error, rusqlite::Error::ToSqlConversionFailure(e) if e.is::<Moved>())
}

enum Walks {
    MarkOnly,
    Slots,
    Decode,
}

#[derive(Clone, Copy)]
pub enum Mode<'a> {
    Fresh(&'a Owner<'a>),
    /// Observe pending work only. Never prepare news from an inspection.
    Pending(&'a Owner<'a>),
    /// Deliberately read recorded history, including before engine admission.
    History(&'a WorktreeEnv),
    /// History beside an engine that did not answer in time (032-545).
    Unanswered(&'a WorktreeEnv),
    /// No engine proof. Use witnessed recorded validity for Stop decisions only.
    RecordedStop(&'a WorktreeEnv),
}
impl<'a> Mode<'a> {
    fn environment(self) -> &'a WorktreeEnv {
        match self {
            Self::Fresh(owner) | Self::Pending(owner) => owner.environment(),
            Self::History(env) | Self::Unanswered(env) | Self::RecordedStop(env) => env,
        }
    }
}

pub struct Request<'a> {
    /// Possible writer in this tool batch; not durable delivery evidence.
    pub writing: Option<(i64, Option<i64>)>,
    pub pin: &'a Pin,
    pub turn: u64,
    pub harness: Harness,
    pub endpoint: bool,
    pub process: Option<&'a Process>,
    pub command: &'a JsString,
    pub at: i64,
    pub end: Instant,
}

pub struct News<'a> {
    pub event: Event,
    pub edited: bool,
    pub at_revision: Option<i64>,
    pub handed: Option<&'a Generation>,
}

pub enum Plan<'a> {
    Facts,
    News(News<'a>),
    /// News for a caller that ends with `Step::settle`.
    Told(News<'a>),
    Both(News<'a>),
}

pub struct Step<'a> {
    pub facts: Option<Facts<'a>>,
    pub policy: Option<&'a Policy>,
    pub delta: Option<delivery::Delta>,
    pub status: Arc<Status>,
    /// Check identities in Facts::untold_indices order, not plan entry order.
    pub untold: Vec<news::CheckId>,
    pub guard: Guard,
    pub display: &'a Display<'a>,
    scratch: &'a Scratch,
    mode: Mode<'a>,
    at: i64,
    existing: Option<&'a Existing>,
    pending: Option<Evidence>,
    draft: Option<(delivery::Draft<'a>, delivery::Reads)>,
    edited: bool,
}

struct Setup {
    sides: Sides,
    policy: Option<Policy>,
    existing: Option<Existing>,
}

#[cfg(test)]
thread_local! {
    /// How often a tool or prompt hook asked the engine.
    pub(crate) static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static BEFORE_FRESH: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the engine's answer and the read of the store beside it.
    pub(crate) static BEFORE_STORE: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the last look at the disk and the last snapshot.
    pub(crate) static AFTER_LOOK: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the read of a hook with nothing to tell and its write.
    pub(crate) static AFTER_QUIET: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Before a hook compares the inputs of a pass with the disk by itself.
    pub(crate) static BEFORE_LOOK: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Before a hook asks the engine about the files of its message.
    pub(crate) static BEFORE_QUESTION: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Before a Stop reads the code and lint facts of its answer again.
    pub(crate) static BEFORE_SIDES: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the last comparison of a first Stop and its registration.
    pub(crate) static BEFORE_OPENING: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the last comparison of a known session's Stop and its hold.
    pub(crate) static BEFORE_HOLD: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// Between the read of a turn's end and its write.
    pub(crate) static BEFORE_END: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// The next sample of the engine meets one that looks at an edit.
    pub(crate) static LOOKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// After the read of a hook that has no engine.
    pub(crate) static AFTER_RECORDED: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    /// After the read of a hook whose engine did not answer.
    pub(crate) static AFTER_UNANSWERED: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

impl Request<'_> {
    /// Explicit historical evidence or fixed fixtures. Live drivers use observe_with.
    /// The callback runs after releasing SQL and finishing side projections.
    /// Call Step::recheck before an effect, then move the guard into the writer.
    pub fn observe<T>(
        &self,
        scratch: &Scratch,
        mode: Mode<'_>,
        presence: Presence,
        plan: Plan<'_>,
        decide: impl FnOnce(Step<'_>) -> io::Result<T>,
    ) -> io::Result<T> {
        self.observe_with(
            scratch,
            mode,
            || Ok((presence, ())),
            plan,
            |s, ()| decide(s),
        )?
    }

    /// Sample the pinned owner once, after Fresh and before any projection.
    /// Keep a provider refusal distinct from I/O. Pass its context (e.g. the
    /// mutable driver borrow and start stamp) back only after releasing SQL.
    pub(crate) fn observe_with<T, C, E>(
        &self,
        scratch: &Scratch,
        mode: Mode<'_>,
        sample: impl FnOnce() -> Result<(Presence, C), E>,
        plan: Plan<'_>,
        decide: impl FnOnce(Step<'_>, C) -> io::Result<T>,
    ) -> io::Result<Result<T, E>> {
        let env = mode.environment();
        let news = match &plan {
            Plan::Facts => None,
            Plan::News(n) | Plan::Told(n) | Plan::Both(n) => Some(n),
        };
        if matches!(mode, Mode::Pending(_)) && news.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let recorded = matches!(mode, Mode::RecordedStop(_));
        if recorded
            && !matches!(
                &plan,
                Plan::Facts
                    | Plan::Both(News {
                        event: Event::Stop,
                        ..
                    })
            )
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.check_time()?;
        scratch.validate_root(env.root())?;
        let presentation = Presentation::new(env)?;
        let display = presentation.display(self.command);
        let command = self.command.as_str().ok_or(io::ErrorKind::InvalidInput)?;
        // Both slots live through finish/decide. The pre-SQL callback fills
        // each exactly once. Neither is stored in the value it borrows.
        let setup = std::cell::OnceCell::new();
        let request = std::cell::OnceCell::new();
        let before = |ext: &External| -> io::Result<_> {
            let sides =
                hook_registration::sides(ext.policy()).map_err(|_| io::ErrorKind::InvalidData)?;
            let policy = (!matches!(plan, Plan::News(_) | Plan::Told(_)))
                .then(|| Policy::read(env, ext, &sides))
                .transpose()
                .map_err(io::Error::other)?;
            let existing = (matches!(mode, Mode::Fresh(_))
                && news.is_some_and(|n| n.edited)
                && ext
                    .policy()
                    .policy
                    .get("delivery")
                    .is_some_and(|d| d["uncoveredEdits"].as_bool() == Some(true)))
            .then(|| ext.existing(scratch, self.pin, self.end))
            .transpose()?;
            let inputs = setup.get_or_init(|| Setup {
                sides,
                policy,
                existing,
            });
            let delivery = news.map(|n| {
                request.get_or_init(|| delivery::Request {
                    writing: self.writing,
                    pin: self.pin,
                    harness: self.harness,
                    handed: n.handed,
                    event: n.event,
                    edited: n.edited,
                    existing: inputs.existing.as_ref(),
                    at: self.at,
                    at_revision: n.at_revision,
                    display: &display,
                    roots: &presentation.roots,
                    sides: &inputs.sides,
                })
            });
            self.check_time()?;
            Ok(project::Prepared {
                request: self,
                recorded,
                roots: &presentation.roots,
                policy: inputs.policy.as_ref(),
                delivery,
            })
        };
        let cut = if let Mode::Fresh(owner) = mode {
            #[cfg(test)]
            if let Some(run) = BEFORE_FRESH.take() {
                run();
            }
            let (mut cut, stop) = owner.observe(self.end)?;
            cut.allow_foreign_walks = plan.allows_foreign_walks();
            cut.told = matches!(plan, Plan::Told(_));
            Some((owner, cut, !stop && news.is_none()))
        } else {
            None
        };
        let (presence, context) = match sample() {
            Ok(value) => value,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if cut.is_some() && !matches!(plan, Plan::News(_) | Plan::Told(_)) && presence.looking() {
            return Err(io::Error::other(Moved("the engine looks at an edit")));
        }
        let mut pending = None;
        let (main, mut fresh, external) = match cut {
            Some((owner, cut, standalone)) => {
                let (main, guard, ext) = cut.prepare_projection(
                    self.pin,
                    self.at,
                    self.process,
                    presence,
                    |ext| {
                        let p = before(ext)?;
                        let walks = p.walks(cut.evidence());
                        Ok((p, walks))
                    },
                    |tx, i, p| {
                        p.read(
                            tx,
                            i.external,
                            i.read,
                            i.status,
                            Some(i.evidence),
                            Some(i.closures),
                        )
                    },
                )?;
                // Ordinary facts-only readers can branch without a Step
                // recheck. Keep their original projection fence.
                if standalone {
                    guard.recheck(owner)?;
                }
                (main, Some(guard), ext)
            }
            None => {
                if let Mode::Pending(owner) = mode {
                    pending = Some(owner.inspect(self.end)?);
                    #[cfg(test)]
                    if let Some(run) = BEFORE_STORE.take() {
                        run();
                    }
                }
                let mut ext = External::acquire(
                    scratch,
                    env,
                    self.at,
                    self.process,
                    presence,
                    VtPattern::Node24_21,
                    self.end,
                )?;
                ext.unanswered = matches!(mode, Mode::Unanswered(_));
                if let Some(e) = &pending {
                    ext.retain_previous(e.loaded())?;
                }
                if pending
                    .as_ref()
                    .is_some_and(|e| e.fresh || e.loaded() != ext.policy())
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let p = before(&ext)?;
                let main = writer::snapshot(scratch, StoreKind::Main, |tx| {
                    if !self.pin.current(tx)? {
                        return Err(rusqlite::Error::InvalidQuery);
                    }
                    let tests = if matches!(plan, Plan::Told(_)) {
                        test_news::cache::told(tx, self.pin, self.at, None, false)?
                    } else {
                        test_news::read(tx, self.pin, self.at, None)?
                    };
                    let status = if recorded && p.delivery.is_some() {
                        ext.recorded_status(tx, self.pin)?
                    } else {
                        ext.status(tx, self.pin, None)?
                    };
                    p.read(tx, &ext, tests, status, pending.as_ref(), None)
                })?;
                #[cfg(test)]
                if let Some(run) = match mode {
                    Mode::Unanswered(_) => AFTER_UNANSWERED.take(),
                    Mode::History(_) => AFTER_RECORDED.take(),
                    _ => None,
                } {
                    run();
                }
                (main, None, ext)
            }
        };
        let mut facts = main.facts;
        if let Some(f) = &mut facts {
            f.probe_sides(scratch, self.at, command);
        }
        let mut draft = None;
        let mut delta = None;
        if let Some(d) = main.draft {
            if matches!(plan, Plan::Told(_)) {
                let sides = d.sides(scratch)?;
                draft = Some((d, sides));
            } else {
                // RecordedStop permits a draft only for Stop/Both. Keep its basis
                // paired with this read, even for side-only news.
                let basis = facts.as_ref().and_then(|f| f.recorded.as_ref());
                if recorded != basis.is_some() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                delta = Some(d.finish_with_basis(scratch, basis)?);
            }
        }
        self.check_time()?;
        if let (Some(guard), Some(delta)) = (&mut fresh, &delta) {
            guard.allow_edit_launch = plan.edited() && holds(&delta.prepared.bundle.patches);
        }
        let guard = Guard::new(self, mode, fresh, external, main.check);
        let step = Step {
            facts,
            delta,
            status: main.status,
            untold: main.untold,
            guard,
            display: &display,
            policy: main.policy,
            existing: setup.get().and_then(|s| s.existing.as_ref()),
            scratch,
            mode,
            at: self.at,
            pending,
            draft,
            edited: plan.edited(),
        };
        decide(step, context).map(Ok)
    }
    fn check_time(&self) -> io::Result<()> {
        if Instant::now() >= self.end {
            Err(io::ErrorKind::TimedOut.into())
        } else {
            Ok(())
        }
    }
}
