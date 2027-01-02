//! The note of a sleeping remote can come after the last look for it (032-1439).
use super::super::{Store, wake};
use super::{Explicit, Live, told_wake};
use std::{
    io,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

/// Between two looks for the note: the first, and the longest.
const PAUSE: Duration = Duration::from_millis(50);
const PAUSES: Duration = Duration::from_secs(1);

/// What became of the wake when the look ended.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::status_wait) enum Woken {
    No,
    /// The daemon was asked, and has not said yet that it has done so.
    Asked,
    Done,
}

#[derive(Default)]
struct Sent {
    /// The look has ended: nothing is sent any more.
    over: bool,
    wake: Option<Option<io::Result<()>>>,
}

impl Live {
    /// Runs `look`, which waits for the daemon's list. A daemon whose remote
    /// sleeps lists nothing until it is woken. So its note is read meanwhile, and
    /// the remote is woken once. The request has all the time until `end`, or a
    /// slow daemon could drop it, but the answer of the look waits for none of it.
    pub(in crate::status_wait) fn waking<T>(
        self: &Arc<Self>,
        store: &Arc<Store>,
        end: Instant,
        io: &mut crate::Io<'_>,
        look: impl FnOnce() -> T,
    ) -> (T, Woken) {
        let sent = Arc::new(Mutex::new(Sent::default()));
        let (ended, over) = mpsc::channel::<()>();
        let (live, store, state) = (self.clone(), store.clone(), sent.clone());
        let watch = move || {
            let mut pause = PAUSE;
            while over.recv_timeout(pause) == Err(mpsc::RecvTimeoutError::Timeout) {
                if wake::remote(&store, end) != Some(wake::Remote::Dormant) {
                    pause = (pause * 2).min(PAUSES);
                    continue;
                }
                // The caller asks again for what only a list can tell.
                if !wake::relevant(&live.root, &store, end) {
                    return;
                }
                let mut sent = state.lock().unwrap();
                if sent.over {
                    return;
                }
                sent.wake = Some(None);
                drop(sent);
                let done = live.explicit(Explicit::Wake(None), end);
                state.lock().unwrap().wake = Some(Some(done));
                return;
            }
        };
        // Without a thread the look goes on as it did.
        let _ = std::thread::Builder::new().spawn(watch);
        let seen = look();
        drop(ended);
        let mut sent = sent.lock().unwrap();
        sent.over = true;
        let woken = match sent.wake.take() {
            None => Woken::No,
            Some(None) => Woken::Asked,
            Some(Some(done)) => {
                told_wake(done, io);
                Woken::Done
            }
        };
        (seen, woken)
    }
}
