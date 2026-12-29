//! A command can meet a daemon whose work on this worktree ends just then: a stop, an idle
//! end, or settings that list no runner (032-578). It then opens again, so that no such
//! moment ends as its answer.
use crate::{lifecycle::left, run::live::Live};
use squeal_daemon::{
    launch::{self, Registration, Target},
    scratch::Scratch,
    socket::{Pong, Refusal},
};
use squeal_json::Value;
use std::{
    fmt,
    io::{self, ErrorKind},
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// The launcher's own bound for one start.
const START: Duration = Duration::from_secs(30);
/// An owner that ended is out of the inventory, and its reason on record, within a moment.
const SETTLE: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(50);
/// The pause before a busy daemon is asked again.
pub(crate) const AGAIN: Duration = Duration::from_millis(5);

/// The daemon does not serve this worktree at this moment, but the next look can differ.
#[derive(Debug)]
struct Ended {
    text: String,
    /// This command registered what ended, so it ended for a reason that is still there: a
    /// later stop, or the settings as they are now.
    ours: bool,
    /// A startup request was acknowledged. It may have run even if a
    /// registration we joined was retired before answering the next call.
    admitted: Option<String>,
}
impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(id) = &self.admitted {
            write!(f, "the daemon stopped before confirming request {id}: ")?;
        }
        f.write_str(&self.text)
    }
}
impl std::error::Error for Ended {}

/// Keeps the kind, which other readers of the error match.
fn ended(kind: io::ErrorKind, text: String) -> io::Error {
    io::Error::new(
        kind,
        Ended {
            text,
            ours: false,
            admitted: None,
        },
    )
}
/// Marks an end as that of this command's own registration.
pub(crate) fn owned(mut e: io::Error, ours: bool) -> io::Error {
    let inner = e.get_mut().and_then(|e| e.downcast_mut::<Ended>());
    if let Some(end) = inner {
        end.ours = ours;
    }
    e
}
/// Keep the reason and ownership through the final look. Do not retry a
/// command that already left a request on the retiring registration.
pub(crate) fn admitted(mut e: io::Error, id: &str) -> io::Error {
    if let Some(end) = e.get_mut().and_then(|e| e.downcast_mut::<Ended>()) {
        end.admitted = Some(id.to_owned());
    }
    e
}
pub(crate) fn is_ended(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Ended>())
}
/// A request that got no answer.
pub(crate) fn lost(layout: &Scratch, owner: &Pong, e: io::Error, by: Instant) -> io::Error {
    if left(layout, owner, &e, by) {
        let text = format!("the daemon ended its work on this worktree before it answered: {e}");
        ended(e.kind(), text)
    } else {
        e
    }
}
/// The daemon serves a few calls of a kind at a time and refuses the next one
/// as Busy without a look at it. Sessions or commands that start together are
/// more than that (032-593, 032-681): ask again until `end`. Such a refusal
/// took nothing, so a call that changes something is not sent twice. A call
/// without an answer can have been taken, and is not repeated here.
pub(crate) fn when_free<T, E>(
    end: Instant,
    mut call: impl FnMut() -> Result<Result<T, Refusal>, E>,
) -> Result<Result<T, Refusal>, E> {
    let mut busy = false;
    loop {
        match call() {
            Ok(Err(Refusal::Busy)) if Instant::now() + AGAIN < end => thread::sleep(AGAIN),
            // The limit cut the last question short. The daemon counts it in whole milliseconds.
            Err(_) if busy && Instant::now() + AGAIN >= end => return Ok(Err(Refusal::Busy)),
            reply => return reply,
        }
        busy = true;
    }
}
/// The daemon counts the limit of a request in whole milliseconds and closes the
/// connection there, so this can come a moment before the caller's own limit. It
/// is a call that timed out, and not a daemon that left (032-1072).
pub(crate) fn cut_short(e: &io::Error, by: Instant) -> bool {
    e.kind() == io::ErrorKind::UnexpectedEof && Instant::now() + AGAIN >= by
}
/// `when_free` for a command, which names a daemon that stays busy.
pub(crate) fn answered<T>(
    end: Instant,
    call: impl FnMut() -> io::Result<Result<T, Refusal>>,
) -> io::Result<T> {
    when_free(end, call)?.map_err(|why| match why {
        Refusal::Busy => busy(),
        why => refused(why),
    })
}
/// The daemon runs, but was busy until the limit.
#[derive(Debug)]
struct Busy;
impl fmt::Display for Busy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the daemon is busy and did not answer in time")
    }
}
impl std::error::Error for Busy {}
pub(crate) fn busy() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, Busy)
}
pub(crate) fn is_busy(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Busy>())
}
pub(crate) const FULL: &str = "this repository's daemon is at its limit of 32 worktrees. End a session or run `squeal stop` in a worktree you do not need, then try again.";
#[derive(Debug)]
struct Full;
impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(FULL)
    }
}
impl std::error::Error for Full {}
pub(crate) fn is_full(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Full>())
}
pub(crate) fn refused(why: Refusal) -> io::Error {
    match why {
        Refusal::Full => io::Error::other(Full),
        Refusal::Busy => io::ErrorKind::WouldBlock.into(),
        Refusal::Unavailable | Refusal::NotRegistered => ended(
            io::ErrorKind::Other,
            format!("the daemon ended its work on this worktree before it answered ({why:?})"),
        ),
        _ => {
            let kind = match why {
                Refusal::Invalid => io::ErrorKind::InvalidInput,
                _ => io::ErrorKind::Other,
            };
            io::Error::new(kind, format!("daemon refused the request ({why:?})"))
        }
    }
}
/// No registration here, `ours` when this command just made one.
pub(crate) fn absent(ours: bool) -> io::Error {
    let text = "the daemon ended its work on this worktree as soon as it began".into();
    if ours {
        owned(ended(io::ErrorKind::NotFound, text), true)
    } else {
        io::ErrorKind::NotFound.into()
    }
}
/// This worktree's registration in the daemon's inventory.
pub(crate) fn registration(stats: &Value, owner: &Pong, id: &str) -> io::Result<Option<String>> {
    let passing = |kind, what| Err(ended(kind, format!("the daemon {what}")));
    match launch::registration_state(stats, &owner.incarnation, id) {
        Ok(Registration::Absent) => Ok(None),
        Ok(Registration::Active(registration)) => Ok(Some(registration)),
        Ok(Registration::Retiring(_)) => {
            // As for a daemon that is stopping.
            passing(
                ErrorKind::NotConnected,
                "is ending its work on this worktree",
            )
        }
        Err(e) => match launch::target_state(stats, &owner.incarnation, id) {
            Ok(Target::Starting) => passing(
                ErrorKind::InvalidData,
                "is only starting its work on this worktree",
            ),
            _ => Err(e),
        },
    }
}

/// `open` until a daemon serves this worktree, within one start's bound from the first end it
/// meets. An end of what this command registered itself is its answer.
pub(crate) fn opened<T>(
    root: &Path,
    until: Instant,
    mut open: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let unserved = |e: io::Error, since: Instant| {
        let waited = since.elapsed().as_secs();
        io::Error::other(format!("{e}; none served it for {waited} s"))
    };
    let mut met: Option<(io::Error, Instant)> = None;
    loop {
        let e = match open() {
            Ok(done) => return Ok(done),
            Err(e) => e,
        };
        let Some(end) = e.get_ref().and_then(|e| e.downcast_ref::<Ended>()) else {
            // The deadline cut this look short, and says less than the end before it (032-615).
            return Err(match met {
                Some((end, since)) if e.kind() == io::ErrorKind::TimedOut && !is_busy(&e) => {
                    unserved(end, since)
                }
                _ => e,
            });
        };
        let now = Instant::now();
        let since = met.as_ref().map_or(now, |(_, since)| *since);
        let by = until.min(since + START);
        if end.ours || end.admitted.is_some() {
            let by = by.min(now + SETTLE);
            while Instant::now() < by && Live::connect(root, by, false).is_ok() {
                thread::sleep(LOOK);
            }
            return Err(e);
        }
        if now + LOOK >= by {
            return Err(unserved(e, since));
        }
        met = Some((e, since));
        thread::sleep(LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 032-615: the deadline cuts a look short. The answer still names the end met before it.
    #[test]
    fn a_deadline_inside_a_look_still_names_the_end_it_met() {
        let until = Instant::now() + Duration::from_millis(100);
        let mut looks = 0;
        let e = opened::<()>(Path::new("/"), until, || {
            looks += 1;
            if looks == 1 {
                return Err(refused(Refusal::Unavailable));
            }
            thread::sleep(until.saturating_duration_since(Instant::now()));
            Err(io::ErrorKind::TimedOut.into())
        })
        .unwrap_err();
        assert_eq!(looks, 2);
        assert_ne!(e.kind(), io::ErrorKind::TimedOut);
        let text = e.to_string();
        assert!(text.contains("ended its work on this worktree"), "{text}");
        assert!(text.contains("none served it for 0 s"), "{text}");
    }

    /// A daemon that only takes long keeps the general answer.
    #[test]
    fn a_deadline_without_an_end_stays_a_timeout() {
        let e = opened::<()>(Path::new("/"), Instant::now(), || {
            Err(io::ErrorKind::TimedOut.into())
        });
        assert_eq!(e.unwrap_err().kind(), io::ErrorKind::TimedOut);
    }
}
