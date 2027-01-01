//! 032-642: what a wait does between two full looks. A full look reads every
//! test file's row and results and builds the whole status report. Most of
//! them came while the waited-for files still ran, so none could end the wait.
//! Now a wait asks the daemon if one of a few of those files is still queued
//! or running at the key it had. While one is, at the same revision and with
//! no new hold, no verdict is possible. Every other answer, and none, leads
//! to a full look: this one decides nothing.
use super::*;
use squeal_store::repos::TestFileRef;

/// As a wait for `squeal run` looks (032-638).
const LOOK: Duration = Duration::from_millis(200);
/// After a run the daemon looks at the tree again: some 10 to 100 ms.
const SOON: Duration = Duration::from_millis(50);
/// The last full looks belong to `pace`, which plans them by the deadline.
pub(super) const NEAR: Duration = Duration::from_secs(2);
/// So many times as long as a look took passes before the next one that can only
/// find the daemon not ready again. On a busy computer a look takes longer, and
/// many waits would else take the processor from the daemon (032-1392).
const SHARE: u32 = 4;
/// But no longer than this.
const LONGEST: Duration = Duration::from_secs(10);
/// How many files one question names. With a broad edit it takes long until
/// the last of so many, spread over the queue, has run.
const FILES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    /// A waited-for file is queued or runs: no verdict is possible.
    Held,
    /// The daemon cannot prove a verdict yet, but soon.
    NotReady,
    /// Look in full.
    Look,
}

pub(super) struct Still {
    pub revision: i64,
    /// The wait asked all it will at this revision. Until then each full look
    /// has a request to make, so none is left out.
    pub asked: bool,
    files: Vec<(TestFileRef, String)>,
    holds: selection::Holds,
}

impl Still {
    /// `None` when something could change without the daemon's queue: a file
    /// that is neither current nor in it can still be queued, and then the
    /// wait may have to ask for it. A look that proved nothing, as beside the
    /// save of another run, asks about such files too: they can have their
    /// results, and the daemon says when a look can prove them (032-1034).
    pub fn of(selected: &Selection, proved: bool) -> Option<Self> {
        let revision = selected.files.first()?.row.revision;
        let (mut queued, mut running) = (vec![], vec![]);
        for f in &selected.files {
            match (f.state, f.live) {
                (state, live) if !proved && state != Validity::Pending => {
                    if live != Some(phases::Phase::Awaits) {
                        running.push((f.row.test_file.clone(), f.row.key.clone()?));
                    }
                }
                (Validity::Current, _) | (_, Some(phases::Phase::Awaits)) => (),
                (Validity::Pending, live) => {
                    let file = (f.row.test_file.clone(), f.row.key.clone()?);
                    match live {
                        Some(phases::Phase::Queued) => queued.push(file),
                        _ => running.push(file),
                    }
                }
                _ => return None,
            }
        }
        let mut files = spread(queued, FILES);
        files.extend(spread(running, FILES - files.len()));
        (!files.is_empty()).then(|| Self {
            revision,
            asked: false,
            files,
            holds: selected.holds.clone(),
        })
    }

    /// `None` without an answer: the daemon is busy, gone or an older one.
    fn hear(&self, live: &Live, store: &Store, by: Instant) -> Option<Heard> {
        if store.holds()? != self.holds {
            return Some(Heard::Look);
        }
        let held = live.holding(self.revision, &self.files, by).ok()?;
        Some(match held {
            Some(true) => Heard::Held,
            Some(false) => Heard::Look,
            None => Heard::NotReady,
        })
    }
}

/// At most `most` of them, evenly over the list, the last one with them.
fn spread<T>(mut all: Vec<T>, most: usize) -> Vec<T> {
    let n = all.len();
    if n > most {
        let mut at = 0;
        all.retain(|_| {
            at += 1;
            at * most / n > (at - 1) * most / n
        });
    }
    all
}

/// The pause before the next full look. Without this row there was one each
/// `pause`. A look here can come earlier, or be left out while nothing can
/// have ended the wait, but none that can end it comes later.
#[derive(Default)]
pub(super) struct Rest {
    /// The last look came early and did not end the wait. The next one comes
    /// by this time, as before, and none comes early until then: changes that
    /// come and go cost at most twice the looks.
    due: Option<Instant>,
}

impl Rest {
    pub fn take(
        &mut self,
        paced: (Duration, Duration),
        still: Option<Still>,
        live: Option<&Live>,
        store: &Store,
        end: Instant,
    ) {
        let skip = still.as_ref().is_some_and(|s| s.asked);
        let ask = still
            .zip(live)
            .map(|(still, live)| move |by| still.hear(live, store, by));
        self.until(paced, skip, ask, end);
    }

    /// `looked`: how long the last look took, without the daemon's first answer.
    fn until(
        &mut self,
        (pause, looked): (Duration, Duration),
        skip: bool,
        ask: Option<impl Fn(Instant) -> Option<Heard>>,
        end: Instant,
    ) {
        let mut due = Instant::now() + pause;
        // While the daemon says that it is not ready, no look proves anything.
        // It is asked as often as before, so its first other answer is heard as
        // soon.
        let unready = due.max(Instant::now() + (looked * SHARE).min(LONGEST));
        let mut early = self.due.take();
        if let Some(ask) = ask {
            // The first question comes no later than the full look would have.
            let mut step = LOOK.min(pause);
            while end.saturating_duration_since(Instant::now()) > pause.max(LOOK) + NEAR {
                std::thread::sleep(step);
                let heard = ask(due.max(Instant::now() + LOOK));
                let now = Instant::now();
                let before = now < early.map_or(due, |t| t.min(due));
                match heard {
                    Some(Heard::Held) if skip || before => {
                        // Every look up to now would have been for nothing.
                        if now >= due {
                            due = now + pause.max(super::pace::PERIOD);
                        }
                        early = early.filter(|t| now < *t);
                        step = LOOK;
                    }
                    Some(Heard::NotReady) if before || (early.is_none() && now < unready) => {
                        step = SOON;
                    }
                    Some(Heard::Look) if early.is_none() => {
                        self.due = Some(due).filter(|due| now < *due);
                        return;
                    }
                    _ => break,
                }
            }
        }
        let due = early.map_or(due, |t| t.min(due));
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_names_few_files_spread_over_the_queue_and_the_last_one() {
        let all = |n: usize| (0..n).collect::<Vec<_>>();
        assert_eq!(spread(all(3), 32), [0, 1, 2]);
        let few = spread(all(2000), 32);
        assert_eq!(few.len(), 32);
        assert_eq!(few.last(), Some(&1999));
        assert!(few.windows(2).all(|w| w[1] - w[0] <= 63), "{few:?}");
        assert!(spread(all(5), 0).is_empty());
    }

    /// How long `rest` sleeps when `heard(ms)` is the answer at that time.
    fn slept(rest: &mut Rest, pause: u64, heard: impl Fn(u128) -> Option<Heard>) -> u128 {
        slept_after(rest, pause, Duration::ZERO, heard)
    }

    /// The same after a look that took so long.
    fn slept_after(
        rest: &mut Rest,
        pause: u64,
        looked: Duration,
        heard: impl Fn(u128) -> Option<Heard>,
    ) -> u128 {
        let from = Instant::now();
        let end = from + Duration::from_secs(60);
        let ask = |_| heard(from.elapsed().as_millis());
        rest.until((Duration::from_millis(pause), looked), true, Some(ask), end);
        from.elapsed().as_millis()
    }

    /// The daemon looks at the tree after a run: a result is stored, but a
    /// full look proves nothing yet and used to cost a whole second more.
    #[test]
    fn a_daemon_that_is_not_ready_is_asked_again_soon() {
        let after_the_run = |at| match at {
            0..150 => Some(Heard::Held),
            150..350 => Some(Heard::NotReady),
            _ => Some(Heard::Look),
        };
        let mut rest = Rest::default();
        let took = slept(&mut rest, 1000, after_the_run);
        assert!((350..900).contains(&took), "{took}");
    }

    /// The full looks still have something to ask for.
    #[test]
    fn a_held_file_leaves_out_no_look_that_has_a_request_to_make() {
        let from = Instant::now();
        let end = from + Duration::from_secs(60);
        let held = |_| Some(Heard::Held);
        Rest::default().until(
            (Duration::from_millis(500), Duration::ZERO),
            false,
            Some(held),
            end,
        );
        let took = from.elapsed().as_millis();
        assert!((500..950).contains(&took), "{took}");
    }

    #[test]
    fn a_daemon_that_stays_unready_gets_its_full_look_as_before() {
        let took = slept(&mut Rest::default(), 500, |_| Some(Heard::NotReady));
        assert!((500..950).contains(&took), "{took}");
    }

    /// 032-1392: each such look costs the daemon processor time and proves nothing.
    #[test]
    fn a_costly_look_comes_less_often_while_the_daemon_is_not_ready() {
        let looked = Duration::from_millis(500);
        let after = |heard: fn(u128) -> Option<Heard>| {
            slept_after(&mut Rest::default(), 1000, looked, heard)
        };
        let took = after(|_| Some(Heard::NotReady));
        assert!((2000..2500).contains(&took), "{took}");
        // Its first other answer, and none, end the longer pause at once.
        let looks = after(|at| {
            Some(if at < 1400 {
                Heard::NotReady
            } else {
                Heard::Look
            })
        });
        let silent = after(|at| (at < 1400).then_some(Heard::NotReady));
        for took in [looks, silent] {
            assert!((1400..1900).contains(&took), "{took}");
        }
        // A cheap look keeps its second.
        let took = slept_after(&mut Rest::default(), 1000, looked / 4, |_| {
            Some(Heard::NotReady)
        });
        assert!((1000..1450).contains(&took), "{took}");
    }

    #[test]
    fn after_an_early_look_for_nothing_the_next_comes_when_it_did_before() {
        let mut rest = Rest::default();
        let from = Instant::now();
        let ends = |at| Some(if at < 700 { Heard::Held } else { Heard::Look });
        let took = slept(&mut rest, 1000, ends);
        assert!((700..990).contains(&took), "{took}");
        // No other look within the second, and the next one at its end.
        slept(&mut rest, 1000, |_| Some(Heard::Look));
        let both = from.elapsed().as_millis();
        assert!((1000..1700).contains(&both), "{both}");
        let took = slept(&mut rest, 1000, |_| Some(Heard::Look));
        assert!((200..900).contains(&took), "{took}");
    }

    #[test]
    fn no_full_look_comes_while_a_file_is_held_and_one_soon_after() {
        let held = |at| match at {
            0..1300 => Some(Heard::Held),
            _ => Some(Heard::Look),
        };
        let took = slept(&mut Rest::default(), 500, held);
        assert!((1300..1900).contains(&took), "{took}");
        let gone = |at| (at < 700).then_some(Heard::Held);
        let took = slept(&mut Rest::default(), 1000, gone);
        assert!((1000..1700).contains(&took), "{took}");
    }
}
