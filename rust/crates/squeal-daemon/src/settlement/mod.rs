//! Scratch-only conditional delivery. A vote acknowledges the captured view,
//! not a new read. No ticket wait under the receipt gate. See NOTES.md.
mod bundle;
mod turn;
pub use bundle::{Bundle, Cleanup, Contact, Tests};
pub use turn::{Action, idle};

use crate::{
    consumers,
    receipts::{self, Authority, Pin, Reservation, Submission},
    surfaces,
    writer::{Completion, Job, Priority, Ticket},
};
use rusqlite::Transaction;
use squeal_hooks::ReportId;
use std::time::Instant;

/// The authority can retain only a bundle admitted for this consumer.
pub struct Held(Bundle);

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Busy,
    Stale,
    Expired,
    TooLarge,
    Closed,
    Entropy,
    /// A confirmed miss on a guarded end. Only this counts toward the retry cap.
    Moved,
    RolledBack,
    /// Revoke and drain before another admission. Never replay the operation.
    Ambiguous,
}
impl From<receipts::Error> for Error {
    fn from(e: receipts::Error) -> Self {
        use receipts::Error::*;
        match e {
            Busy => Self::Busy,
            Stale => Self::Stale,
            Expired => Self::Expired,
            Closed => Self::Closed,
            Entropy => Self::Entropy,
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

/// A committed main decision. Side CAS misses are independent. An absent
/// patch is None, a superseded patch is Some(Ok(false)).
pub struct Settled {
    pub pin: Pin,
    /// A positive vote committed this child’s exact report. Depart on this pin only.
    pub end_child: bool,
    /// If present, removal must use end_marked_child with this exact stamp.
    pub leave: Option<consumers::LeaveStamp>,
    pub code: Option<Result<bool>>,
    pub lint: Option<Result<bool>>,
}

fn await_result<T>(ticket: Ticket<T>, by: Instant) -> Result<T> {
    stored(ticket.settle(by))
}

fn stored<T>(completion: Option<Completion<T>>) -> Result<T> {
    // A withdrawn write stored nothing either: its slot is free again and what
    // it would have paid stays owed to the next hook (032-545).
    match completion {
        Some(Completion::Committed(value)) => Ok(value),
        Some(Completion::RolledBack { .. }) => Err(Error::RolledBack),
        None => Err(Error::Expired),
        Some(Completion::Ambiguous(_)) => Err(Error::Ambiguous),
    }
}

fn matches(pin: &Pin, root: &str, consumer: &consumers::Pin) -> bool {
    let id = pin.identity();
    let key = consumer.key().identity();
    root == key.worktree_id
        && id.action == *consumer.generation()
        && id.session == key.session_id.as_str()
        && id.agent == key.agent_id.as_str()
}

impl<P> Authority<Held, P> {
    /// Reserve before reading. Transfer only the shown effects under that lease.
    pub fn offer(&self, lease: Reservation, bundle: Bundle) -> Result<ReportId> {
        if let Err(e) = bundle.validate(lease.pin(), self.worktree(), false) {
            self.release(lease)?;
            return Err(e);
        }
        Ok(self.prepare(lease, Held(bundle))?)
    }

    /// None is a matching negative vote. EOF is not a call to this method.
    pub fn verdict(
        &self,
        pin: &Pin,
        report: &ReportId,
        accepted: bool,
        at: i64,
        by: Instant,
    ) -> Result<Option<Settled>> {
        if Instant::now() >= by {
            return Err(Error::Expired);
        }
        if !accepted {
            self.vote(pin, report, false)?;
            return Ok(None);
        }
        let (submission, Held(bundle)) = self.accepted(pin, report, by, |held| held.0.yields)?;
        submission.settle(bundle, at, |_| Ok(true), false).map(Some)
    }

    /// Only standalone silence. Nested changes belong to the outer report.
    pub fn silent(
        &self,
        lease: Reservation,
        bundle: Bundle,
        at: i64,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<Settled> {
        self.settle_silent(lease, bundle, at, by, check, false)
    }

    /// For `Bundle::contact_alone`: the writer stores it when it is free.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn leave_silent(
        &self,
        lease: Reservation,
        bundle: Bundle,
        at: i64,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<()> {
        if !bundle.contact_alone() {
            self.release(lease)?;
            return Err(Error::Stale);
        }
        if let Err(e) = bundle.validate(lease.pin(), self.worktree(), true) {
            self.release(lease)?;
            return Err(e);
        }
        let touches = bundle.touches();
        let job = Job::new(self.worktree(), Priority::Edit, move |tx| {
            Ok(check(tx)? && bundle.commit(tx, at)?)
        });
        Ok(self.leave_contact(lease, job.declared(touches))?)
    }

    pub(crate) fn settle_silent(
        &self,
        lease: Reservation,
        bundle: Bundle,
        at: i64,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
        ordinary_live: bool,
    ) -> Result<Settled> {
        if let Err(e) = bundle.validate(lease.pin(), self.worktree(), true) {
            self.release(lease)?;
            return Err(e);
        }
        self.writing(lease.pin(), Some(&lease), false, by)?
            .settle(bundle, at, check, ordinary_live)
    }
}

impl<P> Submission<'_, Held, P> {
    fn settle(
        self,
        mut bundle: Bundle,
        at: i64,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
        ordinary_live: bool,
    ) -> Result<Settled> {
        let [code, lint] = std::mem::take(&mut bundle.sides);
        let leave = bundle.append_guards();
        let advance = bundle.advance;
        let end_child = bundle.unmarked_end || leave.is_some();
        let consumer = bundle.consumer.clone();
        let main = self
            .main(
                bundle.touches(),
                move |tx| Ok((!consumer.current(tx)? || !check(tx)?).then_some(false)),
                move |tx| bundle.commit(tx, at),
            )
            .map_err(Error::from)
            .and_then(|t| self.answer(t));
        match main {
            Err(Error::Ambiguous) => {
                if ordinary_live && !advance {
                    self.lost_silent();
                }
                return Err(Error::Ambiguous);
            }
            Ok(true) => (),
            other => {
                self.finish(false)?;
                return Err(other.err().unwrap_or(Error::Stale));
            }
        }
        let code = self.ack(code)?;
        let lint = self.ack(lint)?;
        let pin = self.finish(advance)?;
        Ok(Settled {
            pin,
            end_child,
            leave,
            code,
            lint,
        })
    }
    fn answer<T>(&self, ticket: Ticket<T>) -> Result<T> {
        stored(ticket.settle_unless(self.withdrawn(), self.deadline()))
    }

    fn ack(&self, patch: Option<surfaces::Patch>) -> Result<Option<Result<bool>>> {
        let Some(patch) = patch else { return Ok(None) };
        let ticket = self.side(patch);
        let result = ticket.map_err(Error::from).and_then(|t| self.answer(t));
        if result == Err(Error::Ambiguous) {
            return Err(Error::Ambiguous);
        }
        Ok(Some(result))
    }
}
