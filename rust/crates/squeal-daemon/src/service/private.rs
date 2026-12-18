//! One inherited event. There is deliberately no Service, engine, or listener.
mod first;
#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../../tests/launch/grace.rs"]
pub(crate) mod grace;
mod idle;
mod wait;
pub(crate) use wait::wait;
mod step;
use super::{
    hooks::{Call, Continuation, now},
    preflight::{self, Child, Launch},
    registry,
};
use crate::{
    consumers,
    hook_presence::Decision,
    launch::with_private_entry,
    receipts::{Private, PrivateError, Suspended},
    scratch::Scratch,
    settlement::Settled,
    socket::{
        Refusal, Request, Settings,
        native::{self, Operation, Prior, Route},
    },
    waiter_lock,
};
use squeal_hooks::{Action, Event, Hook, Reply, ReportId};
use std::{
    ops::ControlFlow::{self, Break, Continue},
    thread,
    time::{Duration, Instant},
};
pub(crate) use step::Packet;

pub(crate) type Output = (Vec<u8>, Option<Offer>);
type Result<T> = std::result::Result<T, Refusal>;

/// The trusted preflight can finish a zero-Main start without opening writers
/// (Break with eligibility), or return its decision and the owner it checked
/// after Git. Other operations continue directly with a fresh Private::open.
pub(crate) type Access<T> = ControlFlow<bool, (T, Private<Continuation>)>;

pub(crate) struct Offer {
    book: Suspended<Continuation>,
    consumer: consumers::Pin,
    report: ReportId,
}

pub(crate) fn dispatch(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    by: Instant,
) -> Result<Output> {
    if let Request::Native {
        op: Operation::Admit {
            engine: None,
            prior,
        },
        hook: Hook {
            action: Action::Prepare(p),
            ..
        },
        ..
    } = request
    {
        match (prior, &p.event) {
            (Prior::Missing, Event::Stop { guarded: false, .. }) => {
                return Packet::new(scratch, token, request)?.first(prior, by);
            }
            (Prior::Expected(_), Event::Wait { .. }) => {
                return idle::observe(scratch, token, request, by);
            }
            (
                Prior::Expected(_),
                Event::Stop { guarded: false, .. } | Event::SubagentStop { .. },
            ) => {
                return Packet::new(scratch, token, request)?.fast(prior, by);
            }
            _ => {}
        }
    }
    prepare(
        scratch,
        token,
        request,
        by,
        acquire,
        |ctx, hook, op, launch| match op {
            Operation::Admit {
                engine: None,
                prior,
            } => Ok(private_reply(ctx.admit_native(hook, prior)?)),
            _ => ctx.native_prelude(hook, op, launch),
        },
    )
}

fn private_reply(reply: Reply) -> native::Reply {
    native::Reply::Hook {
        route: Route::Private,
        reply,
    }
}

impl Packet<'_> {
    // Each step is its own private entry. Never serialize the whole loop:
    // Slow must be able to record its wait during Fast's 500 ms window.
    fn fast(&self, prior: &Prior, mut by: Instant) -> Result<Output> {
        let mut outcome = self.admit_step(by, |ctx| ctx.historical_fast(self.hook, prior))?;
        loop {
            let (pause, deadline) = match outcome {
                Break(output) => return Ok(output),
                Continue(paused) => paused,
            };
            // step drained the writers and released lifetime. Charge setup,
            // sleep and Git to the original (possibly tighter) Fast clock.
            by = deadline;
            if let Some(ms) = pause.delay_ms() {
                #[cfg(all(test, feature = "daemon-allocator"))]
                grace::delay(ms, by);
                thread::sleep(
                    Duration::from_millis(ms.into())
                        .min(by.saturating_duration_since(Instant::now())),
                );
            }
            registry::check(by)?;
            let resume = pause.outside()?;
            outcome = self.admit_step(by, |ctx| resume.reenter(ctx, self.hook))?;
        }
    }

    /// One fresh admission only, never the loop around it.
    pub(crate) fn admit_step<P>(
        &self,
        by: Instant,
        drive: impl FnOnce(&mut Call<'_>) -> Result<ControlFlow<Reply, P>>,
    ) -> Result<ControlFlow<Output, (P, Instant)>> {
        self.admit_step_checked(by, || false, drive)
    }

    /// Check cancellation while waiting and again before acquiring lifetime.
    /// The driver must still check at each effect. Only the original caller
    /// cutoff survives between Slow steps, not this entry's two-second cap.
    pub(crate) fn admit_step_checked<P>(
        &self,
        by: Instant,
        cancelled: impl FnMut() -> bool,
        drive: impl FnOnce(&mut Call<'_>) -> Result<ControlFlow<Reply, P>>,
    ) -> Result<ControlFlow<Output, (P, Instant)>> {
        with_private_entry(self.scratch, by, cancelled, |limit| {
            let owner = Private::open(self.scratch, &self.settings.root, limit)
                .map_err(|_| Refusal::Unavailable)?;
            self.step(owner, limit, |ctx| Ok(drive(ctx)?.map_break(private_reply)))
        })
        .map_err(|_| Refusal::Unavailable)?
    }
}

fn acquire(
    scratch: &Scratch,
    settings: &Settings,
    hook: &Hook,
    op: &Operation,
    by: Instant,
) -> Result<Access<Option<Launch>>> {
    if *op == Operation::Preflight {
        return Ok(match preflight::child(scratch, settings, hook, by)? {
            Child::Initial(decision) => ControlFlow::Break(decision == Decision::Open),
            Child::Ready(proof, owner) => ControlFlow::Continue((Some(proof), owner)),
        });
    }
    let owner = Private::open(scratch, &settings.root, by).map_err(|_| Refusal::Unavailable)?;
    Ok(ControlFlow::Continue((None, owner)))
}

/// Called only after pair decoding, including the literal root and expiry.
/// The driver owns prior comparisons and decision guards. Do not fork, wait
/// for output or issue a continuation inside `with_call`.
pub(crate) fn prepare<T>(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    by: Instant,
    before: impl FnOnce(&Scratch, &Settings, &Hook, &Operation, Instant) -> Result<Access<T>>,
    drive: impl FnOnce(&mut Call<'_>, &Hook, &Operation, T) -> Result<native::Reply>,
) -> Result<Output> {
    let packet = Packet::new(scratch, token, request)?;
    let (settings, hook, op) = (packet.settings, packet.hook, packet.op);
    // Preflight suspends lifetime across Git. Keep entry until its witness
    // is checked and the resumed owner has drained or suspended for output.
    let run = |by| {
        let (decision, owner) = match before(scratch, settings, hook, op, by)? {
            ControlFlow::Break(eligible) => {
                // Only 184 can prove zero Main under its own checked lifetime.
                // Do not sample it again here after releasing that lifetime.
                if !matches!(op, Operation::Preflight)
                    || !matches!(&hook.action, Action::Prepare(p) if matches!(p.event, Event::Start { .. } | Event::SubagentStart { .. }))
                {
                    return Err(Refusal::Conflict);
                }
                return Ok((
                    packet.encode(native::Reply::Prelude {
                        eligible,
                        stamp: None,
                    })?,
                    None,
                ));
            }
            ControlFlow::Continue(ready) => ready,
        };
        match packet.step::<std::convert::Infallible>(owner, by, |ctx| {
            drive(ctx, hook, op, decision).map(Break)
        })? {
            Break(output) => Ok(output),
            Continue((never, _)) => match never {},
        }
    };
    with_private_entry(scratch, by, || false, run).map_err(|_| Refusal::Unavailable)?
}

impl Offer {
    /// Both packets came from this pair. Do not resolve a new consumer on vote.
    pub(crate) fn verdict(
        self,
        scratch: &Scratch,
        original: &Request,
        vote: &Request,
        by: Instant,
    ) -> Result<native::Reply> {
        let Request::Native {
            settings,
            op: Operation::Admit { engine: None, .. },
            hook,
        } = original
        else {
            return Err(Refusal::Invalid);
        };
        let Request::Native {
            settings: actual,
            op: Operation::PrivateVerdict,
            hook: voter,
        } = vote
        else {
            return Err(Refusal::Invalid);
        };
        let Action::Verdict { report, accepted } = &voter.action else {
            return Err(Refusal::Invalid);
        };
        if actual != settings
            || voter.harness != hook.harness
            || voter.agent != hook.agent
            || voter.session != hook.session
            || *report != self.report
        {
            return Err(Refusal::Conflict);
        }
        let at = now()?;
        let settled = self.book.verdict(
            report,
            *accepted,
            at,
            by,
            |owner, book, (advanced, stamp), end| {
                // No other producers under the resumed lifetime. Revoke the
                // *advanced* receipt, not the one suspended before output.
                book.revoke(advanced).map_err(|_| Refusal::Conflict)?;
                book.drain().map_err(|_| Refusal::Unavailable)?;
                owner.end_marked_child(
                    &settings.root,
                    (&self.consumer, &stamp),
                    hook.harness,
                    at,
                    &mut waiter_lock::Offline(scratch),
                    end,
                )
            },
        );
        verdict_status(settled)?;
        Ok(native::Reply::Hook {
            route: Route::Private,
            reply: Reply::Verdict {
                report: report.clone(),
                accepted: *accepted,
            },
        })
    }
}

fn verdict_status(result: std::result::Result<Option<Settled>, PrivateError>) -> Result<()> {
    match result {
        Ok(Some(settled)) => super::hooks::drive::check_sides(settled.code, settled.lint),
        Ok(None) => Ok(()),
        Err(PrivateError::Settlement(error)) => Err(error.into()),
        // Departure and transport failures still invalidate the private exchange.
        Err(_) => Err(Refusal::Unavailable),
    }
}

#[test]
fn private_verdict_distinguishes_rollback_from_superseded_side() {
    use crate::settlement::Error;
    use squeal_hooks::{Generation, Harness};
    let tmp = super::faults::repo::repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = crate::launch::ServerGuard::acquire(&scratch).unwrap();
    let writers = crate::writer::Writers::open(&scratch).unwrap();
    let book = crate::receipts::Authority::<(), ()>::new(
        crate::receipts::Route {
            server: guard.incarnation().into(),
            root: root.to_str().unwrap().into(),
            registration: "r".into(),
        },
        &writers,
    );
    let pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "main".into(),
            action: Generation("g".into()),
        })
        .unwrap();
    let status = |side| {
        verdict_status(Ok(Some(Settled {
            pin: pin.clone(),
            end_child: false,
            leave: None,
            code: None,
            lint: Some(side),
        })))
    };
    assert_eq!(status(Ok(false)), Ok(()));
    assert_eq!(status(Err(Error::RolledBack)), Err(Refusal::Failed));
    assert_eq!(
        verdict_status(Err(PrivateError::Settlement(Error::TooLarge))),
        Err(Refusal::TooLarge)
    );
    writers.close().unwrap();
}
