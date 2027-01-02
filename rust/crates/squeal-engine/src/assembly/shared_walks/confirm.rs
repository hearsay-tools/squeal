//! A walk that was taken over gives the first keys. This worktree then makes
//! its own, a few at a time beside everything else, and one that turns out
//! different gives its file a new key as an edit would. Until then:
//! - no result of a run here is saved for the file, or others would take it
//!   over at a key that may be wrong;
//! - the worktree does not rest.
//!
//! Its next daemon takes one that was confirmed without asking (`marks.rs`).
//!
//! Which of them (032-1413). Asking Vitest for all 2,958 of them cost each new
//! worktree 70 s of processor time, and none was ever found to be another. So
//! only some are asked for, and the others stand as they were taken over:
//! - the files of each run here, and those that somebody waits for;
//! - each one that is taken over after the first listing and did not stand here
//!   before: an edit led to it, and a message counts it;
//! - a random sample of the others, once for each worktree and not at each start.
//!   One that is not the same: then all of them, also those of `marks.rs`.
use super::*;
use squeal_wire::runner::Pending;
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
};

/// The session answers one question at a time, so an edit waits for these.
const PART: usize = 8;
/// Differences wait so long for others, as each round lists and keys again.
/// Twice as long each time.
const ROUND: Duration = Duration::from_secs(1);
/// So many of them are named in the log.
const NAMED: usize = 5;
/// The sample: one of so many, and at least so many.
const ONE_OF: usize = 100;
const AT_LEAST: usize = 20;
/// Who waits for so many files at once is about to ask for the rest.
const MANY: usize = 64;

struct Call {
    file: TestFileRef,
    part: usize,
    asked: i128,
    reply: Pending<Closure>,
}

#[derive(Default)]
pub(in crate::assembly) struct Unconfirmed {
    /// Test files whose walk here is one of another worktree.
    files: HashSet<TestFileRef>,
    /// Those of them that are asked for.
    wanted: HashSet<TestFileRef>,
    /// Not of `files`: an earlier daemon has made the walk here, and only what is
    /// compared says that it is the same still.
    known: HashSet<TestFileRef>,
    /// The order to ask in. It can name others, and miss some.
    queue: VecDeque<TestFileRef>,
    calls: Vec<Call>,
    /// Of `files`: the walk made here is another one.
    differ: HashSet<TestFileRef>,
    /// When the first of `differ` came, and how many rounds there were.
    since: Option<(Instant, u32)>,
    /// They differed once, so the store is not asked for them again.
    refuted: HashSet<TestFileRef>,
    began: Option<Instant>,
    same: usize,
    others: usize,
    sample: Option<usize>,
}

impl Unconfirmed {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
    /// Nothing is left to ask for.
    pub fn is_done(&self) -> bool {
        self.wanted.is_empty()
    }
    /// Up to the line that says so in the log.
    pub fn is_under_way(&self) -> bool {
        self.began.is_some()
    }
    pub fn has(&self, file: &TestFileRef) -> bool {
        self.files.contains(file)
    }
    pub fn is_wanted(&self, file: &TestFileRef) -> bool {
        self.wanted.contains(file)
    }
    pub fn is_asked(&self) -> bool {
        !self.calls.is_empty()
    }
    pub fn was_refuted(&self, file: &TestFileRef) -> bool {
        self.refuted.contains(file)
    }
    /// It counts as it is, until it is wanted.
    pub fn take(&mut self, file: &TestFileRef) {
        self.known.remove(file);
        self.files.insert(file.clone());
    }
    /// It counts as made here, as long as no walk differs (`marks.rs`).
    pub fn know(&mut self, file: &TestFileRef) {
        self.known.insert(file.clone());
    }
    pub fn want(&mut self, file: &TestFileRef) {
        if self.files.contains(file) && self.wanted.insert(file.clone()) {
            self.began.get_or_insert_with(Instant::now);
            self.queue.push_back(file.clone());
        }
    }
    pub fn want_all(&mut self) {
        for file in self.files.clone() {
            self.want(&file);
        }
    }
    /// Some of these, which nobody could tell before. `made`: so many others
    /// were made here by an earlier daemon, and they are part of the sample.
    pub fn sample(&mut self, files: &[&TestFileRef], made: usize) {
        let many = (files.len() + made).div_ceil(ONE_OF).max(AT_LEAST);
        let order = RandomState::new();
        let mut files = files.to_vec();
        files.sort_by_cached_key(|file| order.hash_one(file));
        let many = self.sample.unwrap_or(many).saturating_sub(made);
        files.iter().take(many).for_each(|file| self.want(file));
    }
    /// The runner walked it here, or it is gone.
    pub fn drop(&mut self, file: &TestFileRef) {
        self.files.remove(file);
        self.known.remove(file);
        self.wanted.remove(file);
        self.differ.remove(file);
    }
    /// A listing begins. What was asked before it may be older than an edit.
    pub fn interrupt(&mut self) {
        for call in std::mem::take(&mut self.calls) {
            self.queue.push_front(call.file);
        }
    }
    fn is_open(&self, file: &TestFileRef) -> bool {
        self.wanted.contains(file)
            && !self.differ.contains(file)
            && self.calls.iter().all(|c| c.file != *file)
    }
    fn next(&mut self) -> Option<TestFileRef> {
        for _ in 0..2 {
            while let Some(file) = self.queue.pop_front() {
                if self.is_open(&file) {
                    return Some(file);
                }
            }
            let open = self.wanted.iter().filter(|f| self.is_open(f)).cloned();
            self.queue = open.collect();
        }
        None
    }
}

impl WorktreeEngine {
    /// Test files whose walk another worktree made, and this one not yet.
    pub fn has_unconfirmed(&self, file: &TestFileRef) -> bool {
        self.walks.unconfirmed.has(file)
    }
    pub fn unconfirmed(&self) -> usize {
        self.walks.unconfirmed.files.len()
    }

    /// Somebody counts on these files: a walk of another worktree is not enough.
    pub fn want_walks<'a>(&mut self, files: impl IntoIterator<Item = &'a TestFileRef>) {
        let unconfirmed = &mut self.walks.unconfirmed;
        files.into_iter().for_each(|file| unconfirmed.want(file));
    }
    /// Somebody waits for these.
    pub(in crate::assembly) fn want_awaited_walks(&mut self, files: &[TestFileRef]) {
        match files.len() {
            MANY.. => self.walks.unconfirmed.want_all(),
            _ => self.want_walks(files),
        }
    }
    /// How many a sample has. For tests.
    pub fn sample_walks(&mut self, many: usize) {
        self.walks.unconfirmed.sample = Some(many);
    }

    /// The first run that has ended and needs a walk still. One that has all
    /// goes before it. Where nothing confirms a walk nothing waits for one:
    /// those results are dropped, and their tests run again.
    pub(in crate::assembly) fn awaits_walks(&mut self) -> bool {
        if self.walks.unconfirmed.is_empty() {
            return false;
        }
        if !self.can_confirm() || self.restart {
            for f in self.flights.iter_mut().filter(|f| !f.active()) {
                let files = f.files.iter().zip(&f.tier.files);
                let open = files.filter(|(file, _)| self.walks.unconfirmed.has(file));
                f.barred.extend(open.map(|(_, id)| *id));
            }
        }
        for f in self.flights.iter().filter(|f| !f.active()) {
            f.files.iter().for_each(|f| self.walks.unconfirmed.want(f));
        }
        let unconfirmed = &self.walks.unconfirmed;
        // Nothing of a barred file is saved, so nothing waits for its walk.
        let free = |f: &Flight| {
            let mut files = f.files.iter().zip(&f.tier.files);
            f.bar_all || files.all(|(file, id)| f.barred.contains(id) || !unconfirmed.has(file))
        };
        let Some(n) = self.flights.iter().position(|f| !f.active() && free(f)) else {
            return self.flights.iter().any(|f| !f.active());
        };
        self.flights[..=n].rotate_right(1);
        false
    }

    /// The walk that the published key of this file was made with.
    fn published_walk(&self, part: usize, file: &TestFileRef) -> Option<&Closure> {
        let kept = self.cache.get(&part).and_then(|p| p.walk(file));
        // A listing for a run that ended is kept until that run is judged.
        kept.or_else(|| self.scan.closures.iter().find(|c| c.test_file == *file))
    }

    /// What somebody waits for: the runs that have ended, then named files.
    fn hurried_walk(&self) -> Option<TestFileRef> {
        let unconfirmed = &self.walks.unconfirmed;
        let ended = self.flights.iter().filter(|f| !f.active() && !f.bar_all);
        let mut files = ended.flat_map(|f| &f.files).chain(self.awaited());
        files.find(|f| unconfirmed.is_open(f)).cloned()
    }

    /// Something that a person or an agent waits for has the runner.
    fn gives_way(&self) -> bool {
        self.asked()
            || self.scheduler.edit_is_due(self.now)
            || self.flights.iter().any(|f| {
                f.active()
                    && (f.tier.kind != squeal_scheduler::Kind::Backlog
                        || self.scheduler.is_edit(f.tier.id))
            })
    }

    fn can_confirm(&self) -> bool {
        !self.stopping && !self.inventory.partial && !self.tentative_inventory()
    }

    /// Goes on with the walks. True: one was another, and a listing is due.
    pub(in crate::assembly) fn confirm_walks(&mut self) -> io::Result<bool> {
        if self.state != State::Ready || !self.can_confirm() {
            return Ok(false);
        }
        if !self.published() {
            return Ok(false);
        }
        self.take_confirmed()?;
        if self.state != State::Ready {
            return Ok(true);
        }
        while self.walks.unconfirmed.calls.len() < PART {
            let next = match self.hurried_walk() {
                Some(file) => Some(file),
                None if self.gives_way() => None,
                None => self.walks.unconfirmed.next(),
            };
            let Some(file) = next else { break };
            let id = self.inventory.id(&self.ledger, &file);
            let part = id.map(|id| self.inventory.part(id));
            let Some(part) = part.filter(|p| matches!(self.hosts.get(*p), Some(Host::Js(_))))
            else {
                self.give_up_walk(&file);
                continue;
            };
            if self.published_walk(part, &file).is_none() {
                self.differs(file, false);
                continue;
            }
            let budget = self.call_budget(part).saturating_mul(PART as u32);
            let Host::Js(host) = &mut self.hosts[part] else {
                unreachable!()
            };
            let asked = now() - STEP_NS;
            let reply = host.closure(&file, budget).map_err(io::Error::other)?;
            let call = Call {
                file,
                part,
                asked,
                reply,
            };
            self.walks.unconfirmed.calls.push(call);
        }
        // A walk of a run that is being judged is marked before the rest.
        if self.told_confirmed() && self.scan.parts.is_empty() {
            self.keep_walks_for_others();
        }
        self.correct_walks()
    }

    fn take_confirmed(&mut self) -> io::Result<()> {
        let mut calls = std::mem::take(&mut self.walks.unconfirmed.calls);
        let mut waiting = vec![];
        while let Some(mut call) = calls.pop() {
            match call.reply.try_take() {
                None => waiting.push(call),
                Some(Ok(walk)) => {
                    let known = self.published_walk(call.part, &call.file);
                    if known.is_some_and(|known| same(known, &walk)) {
                        let unconfirmed = &mut self.walks.unconfirmed;
                        unconfirmed.drop(&call.file);
                        unconfirmed.same += 1;
                        self.walks.made_again(call.file, call.asked);
                    } else {
                        self.differs(call.file, true);
                    }
                }
                Some(Err(e)) => {
                    // The next listing asks the runner, and tells what is wrong.
                    self.walks.unconfirmed.refuted.insert(call.file);
                    return self.lost_session(call.part, &e.to_string());
                }
            }
        }
        self.walks.unconfirmed.calls = waiting;
        Ok(())
    }

    /// The part starts again, or all of them do.
    fn lost_session(&mut self, part: usize, why: &str) -> io::Result<()> {
        if !self.fail_part(part, why) {
            return Err(io::Error::other(why));
        }
        self.reconcile();
        Ok(())
    }

    /// Its runner is gone, or the file. The next listing walks it again.
    fn give_up_walk(&mut self, file: &TestFileRef) {
        self.bar(file);
        for part in self.cache.values_mut() {
            part.forget(std::slice::from_ref(file));
        }
        self.walks.unconfirmed.drop(file);
    }

    /// Its runs so far count for nothing.
    fn bar(&mut self, file: &TestFileRef) {
        if let Some(id) = self.inventory.id(&self.ledger, file) {
            for f in self.flights.iter_mut() {
                if f.tier.files.contains(&id) {
                    f.barred.insert(id);
                }
            }
        }
    }

    /// Its runs so far were of a key that was not the file's. `another`: the
    /// runner said so, and then the walks that nobody has looked at are in doubt.
    fn differs(&mut self, file: TestFileRef, another: bool) {
        self.bar(&file);
        let unconfirmed = &mut self.walks.unconfirmed;
        let rounds = unconfirmed.since.map_or(0, |(_, n)| n);
        if unconfirmed.differ.is_empty() {
            unconfirmed.since = Some((Instant::now(), rounds));
        }
        unconfirmed.others += 1;
        if unconfirmed.refuted.len() < NAMED
            && let Some(on) = &self.walks.on
        {
            let of = &file.path;
            (on.log)(&format!(
                "walks of test files: the one of {of} is another here"
            ));
        }
        let unconfirmed = &mut self.walks.unconfirmed;
        unconfirmed.refuted.insert(file.clone());
        unconfirmed.differ.insert(file);
        // What an earlier daemon made rests on the comparison that just failed.
        if another {
            unconfirmed.files.extend(unconfirmed.known.drain());
        }
        let more = unconfirmed.files.len() - unconfirmed.wanted.len();
        if another {
            unconfirmed.want_all();
        }
        if another
            && more > 0
            && let Some(on) = &self.walks.on
        {
            (on.log)(&format!(
                "walks of test files: so {more} more that were taken over are made here too"
            ));
        }
    }

    /// New keys for those that differ, by the way of a file that has a new input.
    fn correct_walks(&mut self) -> io::Result<bool> {
        let unconfirmed = &self.walks.unconfirmed;
        let Some((since, rounds)) = unconfirmed.since else {
            return Ok(false);
        };
        if unconfirmed.differ.is_empty() {
            return Ok(false);
        }
        let more = unconfirmed.wanted.len() > unconfirmed.differ.len();
        let hurried = self.flights.iter().flat_map(|f| &f.files);
        let hurried = hurried
            .chain(self.awaited())
            .any(|f| unconfirmed.differ.contains(f));
        if more && !hurried && since.elapsed() < ROUND * 2u32.saturating_pow(rounds) {
            return Ok(false);
        }
        let files: Vec<_> = unconfirmed.differ.iter().cloned().collect();
        self.walks.unconfirmed.since = Some((since, rounds.saturating_add(1).min(8)));
        self.walks.unconfirmed.interrupt();
        // The walk stays unconfirmed until the runner has answered the listing.
        self.walks.unconfirmed.differ.clear();
        let ids: Vec<_> = (files.iter())
            .filter_map(|f| self.inventory.id(&self.ledger, f))
            .collect();
        // The listing for a run that is being judged has the walks still.
        if !self.scan.parts.is_empty() {
            self.interrupt_scan();
        }
        for part in self.cache.values_mut() {
            part.forget(&files);
        }
        self.list_again(ids)?;
        Ok(true)
    }

    /// True: the last one was confirmed now.
    fn told_confirmed(&mut self) -> bool {
        let unconfirmed = &mut self.walks.unconfirmed;
        if !unconfirmed.is_done() {
            return false;
        }
        let Some(began) = unconfirmed.began.take() else {
            return false;
        };
        let (same, others) = (unconfirmed.same, unconfirmed.others);
        (unconfirmed.same, unconfirmed.others) = (0, 0);
        unconfirmed.queue.clear();
        unconfirmed.since = None;
        let after = began.elapsed().as_secs_f64();
        let which = match unconfirmed.files.len() {
            0 => "all confirmed here".into(),
            left => format!("{left} stand as they were taken over, the others confirmed here"),
        };
        if let Some(on) = &self.walks.on {
            (on.log)(&format!(
                "walks of test files: {which} in {after:.1} s: {same} the same, {others} not"
            ));
        }
        true
    }
}
