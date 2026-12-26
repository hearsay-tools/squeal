//! A new Stop may overlap a displaced waiter between its last Pending
//! and its refused Poll. Never repeat an Admit or inherit a continuation.
use super::*;
use squeal_keys::digest::sha256;
use std::ops::ControlFlow::{Break, Continue};

// One normal poll interval is 250 ms. Include room for dispatch and Cancel,
// never extending the original wait or host budget.
const OVERLAP: Duration = Duration::from_secs(1);

// How often a waiter without an owner looks again: at once after the loss,
// when a restart is likely, then seldom, yet inside a contender's OVERLAP.
const LOOK: Duration = Duration::from_millis(250);
const LOOK_LATER: Duration = Duration::from_millis(750);
const SOON: Duration = Duration::from_secs(10);

pub(in crate::hook) struct Waiter {
    pub(super) lock: waiter_lock::WaiterLock,
    until: Instant,
    /// The consumer, generation and turn this process may ever wait for.
    pub(super) pinned: Option<(Scratch, Stamp)>,
}

fn pin(session: &Session, stamp: &Stamp) -> Option<[u8; 32]> {
    if stamp.leave.is_some() {
        return None;
    }
    Some(sha256(&[
        session.owner.incarnation.as_bytes(),
        b"\0",
        session.engine.as_ref()?.as_bytes(),
        b"\0",
        stamp.generation.0.as_bytes(),
        &stamp.turn.to_be_bytes(),
    ]))
}

impl Waiter {
    pub(super) fn new(lock: waiter_lock::WaiterLock, until: Instant) -> Self {
        Self {
            lock,
            until,
            pinned: None,
        }
    }

    /// The durable turn left this waiter's. Let a Stop already contending for
    /// the lock take over at the current owner. A prompt between them takes
    /// two steps once its hook is answered. The contender checks that `now` is
    /// its own stamp.
    fn displaced(&self, session: &Session, old: &Stamp, now: &Stamp) {
        if now.generation == old.generation
            && now.turn > old.turn
            && let Some(digest) = pin(session, now)
        {
            // Our wait is over. A failed publication grants nothing.
            let _ = self.lock.notify(&digest);
        }
    }
}

impl Client<'_> {
    pub(super) fn overlap(
        &mut self,
        layout: Scratch,
        request: Admission<'_>,
        mut busy: waiter_lock::Contender,
        wait: Duration,
    ) -> Result<Option<Prepared>> {
        let call = request.call();
        let until = request.by().min(self.origin + wait);
        let by = until.min(Instant::now() + OVERLAP);
        let active = || Instant::now() < by && !request.entry().cancelled.load(Ordering::Acquire);
        if !call.input.event_name.as_ref().is_some_and(|s| s == "Stop") || !active() {
            return Ok(None);
        }
        let Some(stamp) = plan::observed(&layout, call)? else {
            return Ok(None);
        };
        // No preceding epoch exists for the initial stamp.
        if stamp.turn == 0 {
            return Ok(None);
        }
        let root = &call.at.root;
        // Unlike the uncontended entry, never launch or reselect an owner.
        let Some(session) = Session::joined(layout, root, by)? else {
            return Ok(None);
        };
        let Some(expected) = pin(&session, &stamp) else {
            return Ok(None);
        };
        while active() {
            match busy.try_handoff(&expected).map_err(|_| MISS)? {
                Continue(held) => busy = held,
                Break(None) => return Ok(None),
                Break(Some((lock, written))) => {
                    if !written.elapsed().is_ok_and(|age| age <= OVERLAP)
                        || plan::observed(&session.scratch, call)?.as_ref() != Some(&stamp)
                        || !active()
                    {
                        return Ok(None);
                    }
                    self.waiter = Some(Waiter::new(lock, until));
                    let layout = session.scratch.clone();
                    return self.enter_wait(request, layout, Ok(session), stamp);
                }
            }
            thread::sleep(
                by.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(25)),
            );
        }
        Ok(None)
    }

    /// 032-398: the owner stopped, died or refused before any Answer, or the
    /// session went on after a late end (032-510), so this waiter has printed
    /// nothing and accepted nothing. Keep its lock, deadline, entry
    /// clock and pinned turn. While the durable turn is unchanged, look for an
    /// engine serving this root and admit afresh. Never launch or start one.
    pub(super) fn resume_wait(&self, request: Admission<'_>) -> Result<Option<Prepared>> {
        let waiter = self.waiter.as_ref().ok_or(MISS)?;
        let (layout, stamp) = waiter.pinned.clone().ok_or(MISS)?;
        let root = &request.call().at.root;
        let lost = Instant::now();
        while Instant::now() < waiter.until {
            if request.entry().cancelled.load(Ordering::Acquire) {
                return Err(MISS);
            }
            let end = waiter.until.min(Instant::now() + Duration::from_secs(2));
            let owner = || {
                let session = Session::joined(layout.clone(), root, end).ok().flatten();
                session.filter(|s| s.engine.is_some())
            };
            // A closing or recovering store is unreadable, not a departure.
            if let Ok(now) = plan::observed(&layout, request.call()) {
                if now.as_ref() != Some(&stamp) {
                    if let Some(now) = &now
                        && let Some(session) = owner()
                    {
                        waiter.displaced(&session, &stamp, now);
                    }
                    return Ok(None);
                }
                // Silenced, it keeps its place: the next Stop's waiter loses to
                // this lock, moves the late end to its Stop and leaves.
                if !self.went_on(request.call())
                    && let Some(session) = owner()
                    && let generation = Some(stamp.generation.clone())
                    && let Ok(prepared) = admit(request.clone(), session, stamp.clone(), generation)
                {
                    return Ok(Some(prepared));
                }
            }
            let look = if lost.elapsed() < SOON {
                LOOK
            } else {
                LOOK_LATER
            };
            let left = waiter.until.saturating_duration_since(Instant::now());
            thread::sleep(left.min(look));
        }
        Ok(None)
    }

    /// The first admission at this stamp. Its failure is the same loss as a
    /// later Poll's. The slow Stop holds no waiter lock and never resumes.
    pub(super) fn enter_wait(
        &mut self,
        request: Admission<'_>,
        layout: Scratch,
        session: Result<Session>,
        stamp: Stamp,
    ) -> Result<Option<Prepared>> {
        let Some(waiter) = &mut self.waiter else {
            let session = session?;
            self.engine = session.engine.is_some();
            self.slow = Some(stamp.clone());
            let again = (!self.engine).then(|| request.clone());
            return admit(request, session, stamp, None)
                .map(Some)
                .or_else(|why| match again {
                    Some(request) => self.follow(request, why),
                    None => Err(why),
                });
        };
        waiter.pinned = Some((layout, stamp.clone()));
        let generation = Some(stamp.generation.clone());
        if !self.went_on(request.call())
            && let Ok(prepared) = session.and_then(|s| admit(request.clone(), s, stamp, generation))
        {
            return Ok(Some(prepared));
        }
        self.resume_wait(request)
    }
}

pub(super) fn admit(
    request: Admission<'_>,
    session: Session,
    stamp: Stamp,
    generation: Option<Generation>,
) -> Result<Prepared> {
    let client = session.client(request.by());
    let prior = Prior::Expected(stamp);
    request.admit_ready(client, session.engine, prior, generation, false)
}
