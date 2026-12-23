//! A new Stop may overlap a displaced waiter between its last Pending
//! and its refused Poll. Never repeat an Admit or inherit a continuation.
use super::*;
use squeal_hooks::shell::Call;
use squeal_keys::digest::sha256;
use std::ops::ControlFlow::{Break, Continue};

// One normal poll interval is 250 ms. Include room for dispatch and Cancel,
// never extending the original wait or host budget.
const OVERLAP: Duration = Duration::from_secs(1);

pub(in crate::hook) struct Waiter {
    pub(super) lock: waiter_lock::WaiterLock,
    until: Instant,
    next: Option<(Scratch, Stamp, [u8; 32])>,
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
            next: None,
        }
    }

    pub(super) fn displaced(&self, call: &Call, entry: &Entry) {
        if let Some((layout, next, digest)) = &self.next
            && Instant::now() < self.until
            && let Ok(Some(current)) = plan::observed(layout, call)
            && current == *next
            && !entry.cancelled.load(Ordering::Acquire)
            && Instant::now() < self.until
        {
            // Poll already failed. A failed publication grants nothing.
            let _ = self.lock.notify(digest);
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
        let owner = socket::ping(&layout, by).map_err(|_| MISS)?;
        if owner.lifecycle != Greeting::Ready {
            return Ok(None);
        }
        let settings = settings(Path::new(root)).map_err(|_| MISS)?;
        let session = Session::connected(layout, root, settings, owner, by)?;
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
                    return self.admit_wait(request, session, stamp, wait);
                }
            }
            thread::sleep(
                by.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(25)),
            );
        }
        Ok(None)
    }

    pub(super) fn admit_wait(
        &mut self,
        request: Admission<'_>,
        session: Session,
        stamp: Stamp,
        wait: Duration,
    ) -> Result<Option<Prepared>> {
        let generation = (!wait.is_zero()).then(|| stamp.generation.clone());
        if let Some(waiter) = &mut self.waiter
            && let Some(turn) = stamp.turn.checked_add(1)
        {
            let next = Stamp {
                turn,
                ..stamp.clone()
            };
            if let Some(digest) = pin(&session, &next) {
                waiter.next = Some((session.scratch.clone(), next, digest));
            }
        }
        let client = session.client(request.by());
        request
            .admit_ready(
                client,
                session.engine,
                Prior::Expected(stamp),
                generation,
                false,
            )
            .map(Some)
    }
}
