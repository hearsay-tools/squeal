//! 032-1085: another worktree stores a result after this one has listed. The
//! daemon tells which files at which keys, and nothing is read for that. Where
//! one of them has no result here at that very key, the files are listed once
//! more: that listing makes the keys from the disk as it is then and reads the
//! store, by the one way there is (`peer_results`). No walk is asked for again.
//!
//! A worktree at rest stays there. It only remembers that a result it lacks was
//! stored. Hooks are answered from the last listing without ending the rest
//! (032-1018), so the first one after such a result asks for one listing
//! (`look_after_rest`). Whatever else ends the rest begins a listing too, and
//! that one looks for every file without a result.
use super::*;

/// That worktree has no more to run: look when nothing else comes.
const SILENT_MS: u64 = 2_000;
/// It has more, and saves what has ended every few seconds (`gather.rs`). A
/// look between two saves costs its run time. Longer than this: a slow test,
/// or that worktree has stopped.
const BETWEEN_MS: u64 = 15_000;
/// Or when it goes on for this long. That run needs the processors: when 29
/// worktrees look, that takes 7 to 10 s of processor time in all.
const LONGEST_MS: u64 = 120_000;
/// Each look costs a listing and a save, in every worktree that waits. So the
/// next one comes after this many times what the last one took, which grows
/// with the files, the worktrees and the load of the machine.
const PAUSE_TIMES: u64 = 20;
const PAUSE_MS: u64 = 10_000;

#[derive(Default)]
struct Files {
    /// With the key that each was told at.
    named: HashMap<TestFileRef, String>,
    /// 032-1159: siblings can post the same file at different keys while
    /// this worktree is still listing. Keep all distinct keys until then,
    /// with no second allocation for the usual single key.
    others: HashSet<(TestFileRef, String)>,
    /// Any file: this worktree was at rest, or was not told all.
    all: bool,
}

impl Files {
    fn note(&mut self, file: &TestFileRef, key: &str) {
        if let Some(first) = self.named.get(file) {
            if first != key {
                self.others.insert((file.clone(), key.to_owned()));
            }
        } else {
            self.named.insert(file.clone(), key.to_owned());
        }
    }

    fn none(&self) -> bool {
        !self.all && self.named.is_empty()
    }
}

#[derive(Default)]
pub(super) struct Later {
    /// Keys the writer or a peer found while they were queued here. Gather
    /// them while other tests can run. No listing per post (032-1130).
    prompt: Option<u64>,
    /// Told since the last look at the store. A listing for another reason
    /// leaves them: to take over what a run elsewhere has so far costs that run
    /// time, and once is enough.
    told: Files,
    /// At rest: one that this worktree lacks was stored.
    pub missed: bool,
    /// Those that the next listing looks for, until one is published.
    asked: Files,
    /// Failures of other worktrees that came later. A run here confirms them,
    /// at the file's normal priority: nobody here has edited for it.
    confirm: HashSet<TestFileRef>,
    /// A peer failure can precede the very first queue entry. Hand that
    /// exact decision to the scheduler when this listing is published.
    pub(super) rejected: HashMap<TestFileRef, (String, String)>,
    /// When the first and the newest of `told` came.
    came: Option<(u64, u64)>,
    /// The worktree that told last had more to run.
    more: bool,
    /// When the listing for them began, until it is published.
    began: Option<u64>,
    /// Before this no other one.
    pause: u64,
}

impl Later {
    /// Whether the store may have a result for this file that no listing saw.
    pub fn wants(&self, file: &TestFileRef) -> bool {
        self.asked.all
            || self.asked.named.contains_key(file)
            || self.prompt.is_some() && self.told.named.contains_key(file)
    }
    pub fn confirms(&mut self, file: &TestFileRef) {
        self.confirm.insert(file.clone());
    }
    /// Once, when the run is queued.
    pub fn confirmed(&mut self, file: &TestFileRef) -> bool {
        self.confirm.remove(file)
    }
    /// The store was read. What is told from here on is newer.
    pub fn looked(&mut self) {
        if self.asked.all {
            (self.told, self.came) = Default::default();
        }
    }
    /// That listing is published. Until then another one may have to look.
    pub fn published(&mut self, now: u64) {
        if let Some(began) = self.began.take() {
            let took = now.saturating_sub(began);
            self.pause = now.saturating_add((took * PAUSE_TIMES).max(PAUSE_MS));
        }
        self.asked = Files::default();
        self.missed = false;
    }
    /// An edit has made a first part of that listing (`first.rs`). Its tests
    /// run before the rest is listed, and that time is none that the look took.
    pub fn gave_way(&mut self) {
        self.began = None;
    }
    fn tell(&mut self, now: u64, more: bool) {
        self.more = more;
        self.came = Some((self.came.map_or(now, |(first, _)| first), now));
    }
    fn due(&self, now: u64) -> bool {
        self.began.is_none()
            && now >= self.pause
            && self.came.is_some_and(|(first, newest)| {
                let silent = if self.more { BETWEEN_MS } else { SILENT_MS };
                now >= newest.saturating_add(silent) || now >= first.saturating_add(LONGEST_MS)
            })
    }
}

impl WorktreeEngine {
    pub(super) fn ask_lookup(&mut self, now: u64, file: &TestFileRef, key: &str) {
        self.later.told.note(file, key);
        // This was picked for a run. Unlike a broadcast, ask at the next
        // safe boundary even if the remaining queue is not drained yet.
        self.later.prompt = Some(now);
    }

    /// Another worktree of the clone has stored results for these files at
    /// these keys, and may have `more` to run. None: for some, and nobody knows
    /// which.
    pub fn stored_elsewhere(
        &mut self,
        now: u64,
        told: Option<&[(TestFileRef, String)]>,
        more: bool,
    ) {
        if self.state == State::Quiet {
            // `quiet` has asked for all: only whether it is worth a listing.
            self.later.missed |= told.is_none_or(|files| self.lacks_any(files));
            return;
        }
        if self.claim_before_send
            && let Some(files) = told
        {
            for (file, key) in files {
                if let Some(id) = self.inventory.id(&self.ledger, file)
                    && self.share_claim(file, key).is_some()
                    && self.scheduler.wait_on_peer(now, id, key, None)
                {
                    self.later
                        .prompt
                        .get_or_insert(now.saturating_add(PAUSE_MS));
                }
            }
        }
        match told {
            Some(files) => {
                for (file, key) in files {
                    self.later.told.note(file, key);
                }
            }
            None => self.later.told.all = true,
        }
        self.later.tell(now, more);
    }

    /// During the save of a run: whether others go on or wait.
    pub fn runs_more(&self) -> bool {
        self.flights.len() > 1 || self.scheduler.queued().next().is_some()
    }

    /// The runs under way, each with its files that have not ended.
    pub fn runs_left(&self) -> impl Iterator<Item = (squeal_scheduler::RunId, usize)> {
        let runs = self.flights.iter().map(|f| f.tier.id);
        runs.map(|id| (id, self.scheduler.left_of(id)))
    }
    /// Those files.
    pub fn running_files(&self) -> impl Iterator<Item = &TestFileRef> {
        let files = self.flights.iter().flat_map(|f| {
            let files = f.tier.files.iter().zip(&f.files);
            files.map(|(&id, file)| (f.tier.id, id, file))
        });
        files.filter_map(|(run, id, file)| {
            let (_, phase) = self.scheduler.state(id)?;
            (phase == Phase::Running(run)).then_some(file)
        })
    }

    /// This file has no result here at this very key, its key now, and none is
    /// about to come from a run.
    fn lacks(&self, file: &TestFileRef, key: &str) -> bool {
        // Told at another key: the listing that gives a file that key looks.
        let index = self.inventory.index.as_ref();
        let now = index.and_then(|i| i.get(&self.ledger, file));
        let known = self.outcomes.known(&self.ledger, file);
        let id = self.inventory.id(&self.ledger, file);
        let runs = id.and_then(|id| self.scheduler.state(id));
        !key.is_empty()
            && now.is_some_and(|k| k.key == key)
            && known.is_none_or(|k| k.key.as_deref() != Some(key))
            && !matches!(runs, Some((_, Phase::Running(_))))
            && !self.forced(file)
    }
    fn lacks_any<'a>(&self, told: impl IntoIterator<Item = &'a (TestFileRef, String)>) -> bool {
        told.into_iter().any(|(file, key)| self.lacks(file, key))
    }

    /// The rest begins: does it miss something told a moment ago?
    pub(super) fn rest_later(&mut self) {
        let (told, asked) = (&self.later.told, &self.later.asked);
        let mut named = told.named.iter().chain(&asked.named);
        self.later.missed = told.all
            || asked.all
            || named.any(|(f, k)| self.lacks(f, k))
            || self.lacks_any(&told.others);
        self.later.asked.all = true;
    }

    /// Someone uses this worktree again. Ends its rest if it missed something.
    pub fn look_after_rest(&mut self) -> bool {
        let look = self.state == State::Quiet && std::mem::take(&mut self.later.missed);
        if look {
            self.reconcile();
        }
        look
    }

    /// Lists once more if a file without a result here can get one that way.
    pub fn take_later(&mut self, now: u64) -> bool {
        // An unsent run would be dropped by a listing and count as crashed. A
        // runner that cannot keep its walks gets them with its next listing.
        let prompt = self.later.prompt.is_some_and(|at| {
            self.flights.is_empty() && (now >= at || self.planner_wake.is_some())
        });
        if !prompt && !self.later.due(now)
            || !self.control().ready
            || !prompt && !self.can_grow_files()
            || self.flights.iter().any(|f| f.unsent.is_some())
        {
            return false;
        }
        self.later.prompt = None;
        self.later.came = None;
        let mut told = std::mem::take(&mut self.later.told);
        told.named.retain(|f, k| self.lacks(f, k));
        // At most one key per file now matches our published inventory.
        told.named
            .extend(told.others.drain().filter(|(f, k)| self.lacks(f, k)));
        told.all = told.all
            && (self.inventory.rows())
                .any(|(id, _, key)| self.lacks(&self.inventory.file(&self.ledger, id), &key.key));
        if told.none() {
            return false;
        }
        self.later.asked.all |= told.all;
        self.later.asked.named.extend(told.named);
        self.later.began = Some(now);
        if self.can_grow_files() {
            self.regrow();
        } else {
            self.reconcile();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks of one worktree while another one tells a result every `step` ms
    /// until `end`, when a look takes `took` ms. Only the last says it is the last.
    fn looks(step: u64, end: u64, took: u64) -> Vec<u64> {
        let (mut later, mut looks) = (Later::default(), vec![]);
        for now in (0..end + 400_000).step_by(100) {
            if now <= end && now % step == 0 {
                later.tell(now, now + step <= end);
            }
            if later.began.is_some_and(|at| now >= at + took) {
                later.published(now);
            }
            if later.due(now) {
                looks.push(now);
                (later.began, later.came) = (Some(now), None);
            }
        }
        looks
    }

    #[test]
    fn a_run_of_many_files_costs_few_looks() {
        assert_eq!(looks(100, 100, 200), [2100]);
        // One while it goes on, and one when it is over.
        assert_eq!(looks(200, 60_000, 200), [62_000]);
        assert_eq!(looks(200, 130_000, 200), [120_000, 132_000]);
        // It saves every few seconds.
        assert_eq!(looks(5_000, 60_000, 200), [62_000]);
        // Single results of slow tests, and looks that take long.
        assert_eq!(looks(20_000, 60_000, 200), [15_000, 35_000, 55_000, 65_200]);
        assert_eq!(looks(20_000, 60_000, 3_000), [15_000, 78_000]);
    }

    #[test]
    fn the_tests_of_an_edit_lengthen_no_pause() {
        let (file, key) = (TestFileRef::new("", "a.test.ts"), "k".to_owned());
        let mut later = Later {
            began: Some(1_000),
            ..Default::default()
        };
        later.asked.named.insert(file.clone(), key);
        // The edit came. Its tests run for a minute before the rest is listed.
        later.gave_way();
        assert!(later.wants(&file), "the rest looks for it still");
        later.tell(30_000, false);
        later.published(61_000);
        assert!(!later.wants(&file));
        assert!(
            later.due(61_000),
            "what was told meanwhile is looked for now"
        );
    }
}
