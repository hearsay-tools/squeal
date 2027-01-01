//! 032-1392: the daemon has few places for the questions of all commands of a
//! clone, and refuses the next one unread (`socket/desk.rs`). Without its answer
//! a look in full proves nothing and cannot end a wait, but it reads the whole
//! store, and takes the processor from the daemon that all of them wait for.
//! So a refused wait only asks again, soon.
use super::*;

/// As the small question between two looks.
const AGAIN: Duration = Duration::from_millis(200);
/// One look in full in this time stays: for all that the store can say alone.
const FULL: Duration = Duration::from_secs(10);

/// The daemon's own word that it is busy. Any other error can mean that it is
/// gone, and only a look in full says so.
pub(super) fn busy(reply: &std::io::Result<Value>) -> bool {
    reply.as_ref().is_err_and(move_up::busy)
}

#[derive(Default)]
pub(super) struct Refused {
    /// When the last look in full ended.
    full: Option<Instant>,
}

impl Refused {
    /// Whether a refused wait asks again in place of the rest of this look. The
    /// first look of a wait, one in a while and the last ones are in full.
    pub fn again(&self, now: Instant, end: Instant) -> bool {
        self.full.is_some_and(|at| now.duration_since(at) < FULL)
            && end.saturating_duration_since(now) > still::NEAR + AGAIN
    }

    pub fn pause() {
        std::thread::sleep(AGAIN);
    }

    /// The pause after a look in full, which the next question ends cheaply
    /// if this look was refused.
    pub fn looked(
        &mut self,
        now: Instant,
        refused: bool,
        pause: Duration,
        end: Instant,
    ) -> Duration {
        self.full = Some(now);
        if refused && self.again(now, end) {
            pause.min(AGAIN)
        } else {
            pause
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_daemon_that_says_so_is_busy() {
        use std::io::{Error, ErrorKind::*};
        assert!(busy(&Err(crate::serving::refused(Refusal::Busy))));
        assert!(!busy(&Ok(Value::Null)));
        // A socket's own limit has the same kind, and says nothing of a daemon.
        assert!(!busy(&Err(Error::from_raw_os_error(libc::EAGAIN))));
        for kind in [
            NotFound,
            ConnectionRefused,
            NotConnected,
            UnexpectedEof,
            TimedOut,
        ] {
            assert!(!busy(&Err(kind.into())), "{kind:?}");
        }
        for gone in [Refusal::NotRegistered, Refusal::Unavailable, Refusal::Full] {
            assert!(!busy(&Err(crate::serving::refused(gone))), "{gone:?}");
        }
    }

    #[test]
    fn a_look_in_full_comes_first_once_in_a_while_and_at_the_end() {
        let start = Instant::now();
        let at = |s: f64| start + Duration::from_secs_f64(s);
        let end = at(60.);
        let mut r = Refused::default();
        assert!(!r.again(at(0.), end), "the first");
        assert_eq!(r.looked(at(1.), true, at(1.) - at(0.), end), AGAIN);
        assert!(r.again(at(1.2), end));
        assert!(r.again(at(10.9), end));
        assert!(!r.again(at(11.), end), "one in ten seconds");
        r.looked(at(56.), true, AGAIN, end);
        assert!(r.again(at(57.7), end));
        assert!(!r.again(at(57.8), end), "the last two seconds");
        // An answered look keeps its pause, and so does one near the end.
        let second = Duration::from_secs(1);
        assert_eq!(r.looked(at(1.), false, second, end), second);
        assert_eq!(r.looked(at(58.), true, second, end), second);
    }
}
