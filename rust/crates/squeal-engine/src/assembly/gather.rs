//! 032-1034. While a whole project runs, the end of each run costs a look at all
//! files and often a new listing, and that is much more than a quick test takes.
//! So the runs that end meanwhile wait a little for each other, and one look
//! that begins after the last of them judges them all. The slots are filled
//! again during that time, and nothing that somebody waits for is part of it.
use super::*;
use std::time::Instant;

/// As in the stable (011 C4, `SLOT_GATHER_MS` and `SLOT_GATHER_COMMITS`): at
/// least so long, or so many times what the last common look and its saves took.
const LEAST: Duration = Duration::from_millis(25);
const ROUNDS: u32 = 3;
const LONGEST: Duration = Duration::from_secs(5);
/// A wait asks each 200 ms, and after a second without an answer again.
const AWAITED_MS: u64 = 3_000;
/// What all of them may keep, in memory and in their log folders.
const BYTES: usize = 32 << 20;

pub(super) struct Gather {
    least: Duration,
    bytes: usize,
    /// A hook or a command waits for an answer of this engine.
    asked: bool,
    /// What waits ask for again and again, each until then.
    awaited: Vec<(Vec<TestFileRef>, u64)>,
    /// Until then somebody waits for every import list to be read here.
    lists: u64,
    /// The first of the runs has waited since then.
    since: Option<Instant>,
    began: Option<Instant>,
    took: Duration,
    /// The queue has more for the slots. None: look again.
    goes_on: Option<bool>,
    /// How often runs that had ended were judged by a look at all files.
    pub looks: u64,
}

impl Default for Gather {
    fn default() -> Self {
        Self {
            least: LEAST,
            bytes: BYTES,
            asked: false,
            awaited: vec![],
            lists: 0,
            since: None,
            began: None,
            took: Duration::ZERO,
            goes_on: None,
            looks: 0,
        }
    }
}

impl Gather {
    /// The runs that wait are being judged.
    pub fn begins(&mut self) {
        self.began.get_or_insert_with(Instant::now);
    }
    /// All that this look judged are saved.
    pub fn ends(&mut self) {
        self.since = None;
        if let Some(began) = self.began.take() {
            self.took = began.elapsed();
        }
    }
}

impl WorktreeEngine {
    /// Somebody waits for an answer, and the runs that ended go first.
    pub fn set_asked(&mut self, asked: bool) {
        self.gather.asked = asked;
    }
    /// A wait has asked for the end of these files.
    pub fn await_files(&mut self, files: &[(TestFileRef, String)]) {
        // The short gathering deadline is not the lifetime of the answer.
        for (file, key) in files {
            if let Some(id) = self.inventory.id(&self.ledger, file) {
                self.scheduler.await_result(id, key);
                self.planner_wake = None;
            }
        }
        let files: Vec<_> = files.iter().map(|(file, _)| file.clone()).collect();
        let (now, until) = (self.now, self.now.saturating_add(AWAITED_MS));
        let awaited = &mut self.gather.awaited;
        awaited.retain(|(own, end)| *end > now && *own != files);
        awaited.push((files, until));
    }
    /// A run that has ended is being judged, or has to be: not one that only
    /// waits for others. Nobody has seen the end of that one, so it is like a
    /// run that takes a little longer.
    pub(super) fn judges(&self) -> bool {
        self.ended().next().is_some() && (self.gather.began.is_some() || !self.all_wait())
    }
    /// The files that waits have asked for in these last seconds.
    pub(super) fn awaited(&self) -> impl Iterator<Item = &TestFileRef> {
        let awaited = self.gather.awaited.iter();
        awaited.filter(|w| w.1 > self.now).flat_map(|w| &w.0)
    }
    /// Whether import lists of another worktree are still to be read here, at
    /// `revision`: a wait asks it that needs all of them, and they come sooner
    /// for it (032-1227). `None`: not to be told yet, as in `holding`.
    pub fn await_lists(&mut self, revision: i64) -> Option<bool> {
        self.gather.lists = self.now.saturating_add(AWAITED_MS);
        let control = self.status_view().control();
        let open = control.revision == revision && control.unconfirmed > 0;
        (control.ready && !control.judging).then_some(open)
    }
    pub(super) fn awaits_lists(&self) -> bool {
        self.gather.lists > self.now
    }
    pub fn asked(&self) -> bool {
        self.gather.asked
    }
    /// Other limits than the constants above. For tests.
    pub fn gather_for(&mut self, least: Duration, bytes: usize) {
        (self.gather.least, self.gather.bytes) = (least, bytes);
    }
    /// The run that is being saved is none of those that wait for each other:
    /// an edit's, a failed one, one that somebody waits for.
    pub fn pending_hurries(&self) -> bool {
        let first = self.flights.first();
        first.is_some_and(|f| !self.can_wait(|other| other.tier.id == f.tier.id))
    }
    /// Files run, or more are due for the slots.
    pub fn goes_on(&self) -> bool {
        !self.flights.is_empty() || self.scheduler.slots_go_on(self.now)
    }
    /// Looks at all files that judged runs. Diagnostic only.
    pub fn judging_looks(&self) -> u64 {
        self.gather.looks
    }

    /// The runs that have ended wait for others that are about to.
    pub(super) fn gathers(&mut self) -> bool {
        if self.planned {
            self.gather.goes_on = None;
        }
        if self.gather.began.is_some() || !self.can_gather() {
            return false;
        }
        let wait = (self.gather.took * ROUNDS)
            .min(LONGEST)
            .max(self.gather.least);
        let since = self.gather.since.get_or_insert_with(Instant::now);
        since.elapsed() < wait
    }

    fn can_gather(&mut self) -> bool {
        let limit = self.scheduler.unsaved_limit();
        let runs = self.ended().count();
        if self.gather.asked
            || self.stopping
            || runs >= limit
            || self.keeps_much()
            || self.flights.len() == runs
            || !self.all_wait()
            || !self.settled_inventory()
        {
            return false;
        }
        let (scheduler, now) = (&self.scheduler, self.now);
        *(self.gather.goes_on).get_or_insert_with(|| scheduler.slots_go_on(now))
    }

    /// The runs that have ended keep so much that it is saved before more
    /// files start. What an edit changed itself starts all the same.
    pub(super) fn is_full(&self) -> bool {
        self.keeps_much() && !self.scheduler.edit_is_due(self.now)
    }

    /// Somebody waits for an answer that needs all runs judged that ended. If
    /// others went on to start and end, that moment would seldom come.
    pub(super) fn saves_first(&self) -> bool {
        let ended = self.ended().count();
        self.gather.asked
            && ended >= self.scheduler.slots()
            && !self.scheduler.edit_is_due(self.now)
    }

    fn keeps_much(&self) -> bool {
        let ended = self.flights.iter().filter(|f| !f.active());
        ended.map(|f| f.keeps).sum::<usize>() >= self.gather.bytes
    }

    /// Nobody needs the result of one of the runs that have ended now. A wait
    /// has its answer once all its files have one, so only the last of them to
    /// end ends the wait of the others. A wait for many leaves the rest alone.
    fn all_wait(&self) -> bool {
        self.can_wait(|_| true)
    }

    /// The same, asked of these runs only. The others count as ended.
    fn can_wait(&self, asked: impl Fn(&Flight) -> bool) -> bool {
        let ids: Vec<_> = self.ended().map(|f| f.tier.id).collect();
        if ids.is_empty() {
            return true;
        }
        let batches = self.scheduler.batches_that_go_on(&ids);
        let goes_on = |file: &TestFileRef| {
            let id = self.inventory.id(&self.ledger, file);
            let state = id.and_then(|id| self.scheduler.state(id));
            state.is_some_and(|(_, phase)| phase.goes_on(&ids))
        };
        let answered: Vec<_> = (self.gather.awaited.iter())
            .filter(|(files, end)| *end > self.now && !files.iter().any(goes_on))
            .flat_map(|(files, _)| files)
            .collect();
        self.ended().filter(|f| asked(f)).all(|f| {
            let id = f.tier.id;
            f.waits
                && !f.routed
                && !f.bar_all
                && f.barred.is_empty()
                && self.scheduler.in_slot(id)
                && !self.scheduler.is_edit(id)
                && self.scheduler.batches_of(id).all(|b| batches.contains(&b))
                && !f.files.iter().any(|file| answered.contains(&file))
        })
    }
}

impl Flight {
    /// It has no failure to tell, and it ended by itself.
    pub(super) fn passed(&self) -> bool {
        let none = |name: &str, of: fn(&Value) -> bool| {
            let rows = self.valid_report().and_then(|r| r[name].as_array());
            rows.is_some_and(|rows| !rows.iter().any(of))
        };
        self.clean() && none("fileErrors", |_| true) && none("results", |r| r["outcome"] == "fail")
    }

    /// What it keeps until it is saved.
    pub(super) fn weight(&self) -> usize {
        let told = self.report.iter().chain(&self.coverage);
        told.map(size).sum::<usize>() + on_disk(&self.logs.path)
    }
}

/// About what this value takes in memory.
fn size(v: &Value) -> usize {
    const OWN: usize = size_of::<Value>();
    OWN + match v {
        Value::String(s) => s.size(),
        Value::Array(a) => a.iter().map(size).sum(),
        Value::Object(o) => o.iter().map(|(k, v)| k.size() + OWN + size(v)).sum(),
        _ => 0,
    }
}

fn on_disk(folder: &Path) -> usize {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let sizes = entries.filter_map(|e| {
        let about = e.metadata().ok()?;
        Some(match about.is_dir() {
            true => on_disk(&e.path()),
            false => about.len() as usize,
        })
    });
    sizes.sum()
}
