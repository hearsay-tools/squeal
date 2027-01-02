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
/// A wait without names is told soon that a run is stored, and later in
/// proportion: one fiftieth of what it has waited (032-1406).
const FIRST: Duration = Duration::from_millis(50);
const SHARE: u32 = 50;
/// After a run the daemon looks at the tree again: some 10 to 100 ms.
const SOON: Duration = Duration::from_millis(50);
/// The last full looks belong to `pace`, which plans them by the deadline.
const NEAR: Duration = Duration::from_secs(2);
/// Early looks of a wait without names take at most one part in this many.
const EARLY: u32 = 5;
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
    /// The wait asked all it will at this revision, and knows its tests. Until
    /// then each full look has a question to ask, so none is left out.
    pub asked: bool,
    files: Vec<(TestFileRef, String)>,
    holds: selection::Holds,
    /// A wait without names: what it has heard of, and how often it asks.
    edits: Option<Edits>,
}

#[derive(Clone, Copy)]
struct Edits {
    /// Each run after this one can have what the wait is for. `None` after a
    /// look that proved nothing: the next one that can, can have it.
    newest: Option<i64>,
    step: Duration,
}

impl Still {
    /// `None` when something could change without the daemon's queue: a file
    /// that is neither current nor in it can still be queued, and then the
    /// wait may have to ask for it. A look that proved nothing, as beside the
    /// save of another run, asks about such files too: they can have their
    /// results, and the daemon says when a look can prove them (032-1034).
    ///
    /// A file whose import list is not confirmed holds the wait beside such a file
    /// too, and only this question makes the daemon read its list first (032-1425).
    pub fn of(selected: &Selection, proved: bool) -> Option<Self> {
        let revision = selected.files.first()?.row.revision;
        let (mut queued, mut running) = (vec![], vec![]);
        let (mut lists, mut open) = (vec![], false);
        for f in &selected.files {
            match (f.state, f.live) {
                (state, live) if !proved && state != Validity::Pending => {
                    if live != Some(phases::Phase::Awaits) {
                        running.push((f.row.test_file.clone(), f.row.key.clone()?));
                    }
                }
                (Validity::Current, _) | (_, Some(phases::Phase::Awaits)) => (),
                // It gets its key and its run once nobody writes there (032-1394).
                (Validity::Pending, Some(phases::Phase::Folder(_))) => {
                    running.push((f.row.test_file.clone(), squeal_engine::ANY_KEY.into()));
                }
                (Validity::Pending, live) => {
                    let file = (f.row.test_file.clone(), f.row.key.clone()?);
                    match live {
                        Some(phases::Phase::Queued) => queued.push(file),
                        Some(phases::Phase::Confirms) => lists.push(file),
                        _ => running.push(file),
                    }
                }
                _ => open = true,
            }
        }
        if open {
            (queued, running) = (vec![], vec![]);
        }
        let mut files = spread(lists, FILES);
        files.extend(spread(queued, FILES - files.len()));
        files.extend(spread(running, FILES - files.len()));
        (!files.is_empty()).then(|| Self {
            revision,
            asked: false,
            files,
            holds: selected.holds.clone(),
            edits: None,
        })
    }

    /// For a wait without names, while a test of an edit waits or runs. It ends
    /// with the first news of an edit, so any run that is stored after `newest`
    /// can end it, and so can the next look after one that proved nothing, as
    /// beside the save of a run. It names no file to the daemon: a file that is
    /// asked about counts as asked for, and would no longer wait for the run of
    /// another worktree.
    pub fn of_edits(
        revision: i64,
        selected: &Selection,
        newest: Option<i64>,
        waited: Duration,
    ) -> Self {
        let step = (waited / SHARE).clamp(FIRST, LOOK);
        Self {
            revision,
            asked: false,
            files: vec![],
            holds: selected.holds.clone(),
            edits: Some(Edits { newest, step }),
        }
    }

    /// `None` without an answer: the daemon is busy, gone or an older one.
    fn hear(&self, live: &Live, store: &Store, by: Instant) -> Option<Heard> {
        if store.holds()? != self.holds {
            return Some(Heard::Look);
        }
        if let Some(newest) = self.edits.and_then(|e| e.newest)
            && store.newest_run()? <= newest
        {
            return Some(Heard::Held);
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
    /// When the last pause ended.
    woke: Option<Instant>,
    /// A wait without names looks early no sooner than this. The first early
    /// look is free, and each waits until the time since the one before pays
    /// for that one. The ordinary looks between them change nothing of it.
    paid: Option<Instant>,
}

impl Rest {
    pub fn take(
        &mut self,
        pause: Duration,
        still: Option<Still>,
        live: Option<&Live>,
        store: &Store,
        end: Instant,
    ) {
        let skip = still.as_ref().is_some_and(|s| s.asked);
        let edits = still.as_ref().and_then(|s| s.edits);
        let step = edits.map_or(LOOK, |e| e.step);
        self.looked();
        let again = edits.map(|_| self.paid.unwrap_or_else(Instant::now));
        let ask = still
            .zip(live)
            .map(|(still, live)| move |by| still.hear(live, store, by));
        self.until(pause, skip, step, ask, end, again);
        self.woke = Some(Instant::now());
    }

    /// A look has ended, and with it what an early one costs.
    fn looked(&mut self) {
        if let Some(woke) = self.woke.filter(|_| self.due.is_some()) {
            self.paid = Some(woke + woke.elapsed() * EARLY);
        }
    }

    /// `again`: a wait without names, and when its next early look is paid for.
    fn until(
        &mut self,
        pause: Duration,
        skip: bool,
        look: Duration,
        ask: Option<impl Fn(Instant) -> Option<Heard>>,
        end: Instant,
        again: Option<Instant>,
    ) {
        let mut due = Instant::now() + pause;
        let mut early = self.due.take();
        if let Some(ask) = ask {
            // The first question comes no later than the full look would have.
            let mut step = look.min(pause);
            while end.saturating_duration_since(Instant::now()) > pause.max(LOOK) + NEAR {
                std::thread::sleep(step);
                let heard = ask(due.max(Instant::now() + LOOK));
                let now = Instant::now();
                let next = early.map_or(due, |t| t.min(due));
                let before = now < next;
                match heard {
                    Some(Heard::Held) if skip || before => {
                        // Every look up to now would have been for nothing.
                        if now >= due {
                            due = now + pause.max(super::pace::PERIOD);
                        }
                        early = early.filter(|t| now < *t);
                        step = look;
                    }
                    Some(Heard::NotReady) if before => {
                        step = SOON;
                    }
                    Some(Heard::Look) if again.map_or(early.is_none(), |t| t <= now) => {
                        self.due = before.then_some(next);
                        return;
                    }
                    Some(Heard::Look) if again.is_some_and(|t| t < next) => {
                        step = again.map_or(SOON, |t| t - now);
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
        let from = Instant::now();
        let end = from + Duration::from_secs(60);
        let ask = |_| heard(from.elapsed().as_millis());
        rest.until(
            Duration::from_millis(pause),
            true,
            LOOK,
            Some(ask),
            end,
            None,
        );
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
            Duration::from_millis(500),
            false,
            LOOK,
            Some(held),
            end,
            None,
        );
        let took = from.elapsed().as_millis();
        assert!((500..950).contains(&took), "{took}");
    }

    #[test]
    fn a_daemon_that_stays_unready_gets_its_full_look_as_before() {
        let took = slept(&mut Rest::default(), 500, |_| Some(Heard::NotReady));
        assert!((500..950).contains(&took), "{took}");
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

    /// How many looks of `cost` ms a wait without names makes in `span` ms, and
    /// how many of them early, when the daemon always says that one can end it.
    fn looks(cost: u64, span: u64) -> (u32, u32) {
        let rest = &mut Rest::default();
        let (from, pause) = (Instant::now(), Duration::from_millis(200));
        let end = from + Duration::from_secs(60);
        let (mut all, mut early) = (0, 0);
        while from.elapsed() < Duration::from_millis(span) {
            rest.looked();
            let again = Some(rest.paid.unwrap_or_else(Instant::now));
            let ask = |_| Some(Heard::Look);
            rest.until(pause, false, FIRST, Some(ask), end, again);
            rest.woke = Some(Instant::now());
            all += 1;
            early += u32::from(rest.due.is_some());
            std::thread::sleep(Duration::from_millis(cost));
        }
        (all, early)
    }

    /// The ordinary looks between them do not make the next early one free.
    #[test]
    fn early_looks_of_a_wait_without_names_take_a_fifth_of_its_time() {
        let (looks, early) = looks(120, 3000);
        // One is free, and each of the others is paid for by 600 ms.
        assert!((2..=6).contains(&early), "{early} of {looks}");
        assert!(looks >= 8, "{early} of {looks}");
    }

    /// A new failure has a second run, and only that one has the news. A named
    /// wait keeps its one early look.
    #[test]
    fn a_wait_without_names_looks_early_again_when_looks_cost_little() {
        for (names, cost, soon) in [(false, 20, true), (false, 120, false), (true, 20, false)] {
            let from = Instant::now();
            let end = from + Duration::from_secs(60);
            let mut rest = Rest::default();
            for at in [100, 300] {
                let ask = |_| {
                    let now = from.elapsed().as_millis();
                    Some(if now < at { Heard::Held } else { Heard::Look })
                };
                rest.looked();
                let again = (!names).then(|| rest.paid.unwrap_or_else(Instant::now));
                let pause = Duration::from_secs(1);
                rest.until(pause, false, FIRST, Some(ask), end, again);
                rest.woke = Some(Instant::now());
                if at == 100 {
                    std::thread::sleep(Duration::from_millis(cost));
                }
            }
            let took = from.elapsed().as_millis();
            assert_eq!((300..600).contains(&took), soon, "{names} {cost} {took}");
            assert!(took < 1400, "{names} {cost} {took}");
        }
    }
}
