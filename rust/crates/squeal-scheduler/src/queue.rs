use super::*;

const BACKLOG_MS: u64 = 20_000;
const CATCH_UP_MS: u64 = 120_000;

#[derive(Default)]
pub(super) struct Quiet {
    backlog: BTreeMap<Lane, u64>,
    catch_up: BTreeMap<Lane, u64>,
    released: Option<u64>,
}

impl Quiet {
    pub fn expire(&mut self, now: u64) {
        self.backlog.retain(|_, end| *end > now);
        self.catch_up.retain(|_, end| *end > now);
    }

    pub fn cancelled(&mut self, now: u64, lane: Lane) {
        self.backlog.insert(lane, now.saturating_add(BACKLOG_MS));
    }

    fn queued(&mut self, now: u64, work: &Work, origin: Origin, was_catch_up: bool) {
        let lane = work.lane;
        if self.backlog.get(&lane).is_some_and(|&end| end > now) {
            self.cancelled(now, lane);
        }
        if work.slot.is_some() || self.released.is_some_and(|r| work.revision <= r) {
            return;
        }
        let restart = (was_catch_up || origin == Origin::CatchUp)
            && self.catch_up.get(&lane).is_some_and(|&end| end > now);
        if origin == Origin::EditCatchUp || restart {
            self.catch_up.insert(lane, now.saturating_add(CATCH_UP_MS));
        }
    }

    pub fn holds(&self, now: u64, e: &Entry, kind: Kind, wake: &mut Wake) -> bool {
        if e.is_broad() {
            return false;
        }
        let lane = &e.work.lane;
        let backlog = (kind == Kind::Backlog)
            .then(|| self.backlog.get(lane))
            .flatten();
        // Somebody waits for a file that was asked for (032-1415).
        let rest = e.origin == Origin::CatchUp && !e.requested;
        let caught = (rest && matches!(kind, Kind::Backlog | Kind::Turn))
            .then(|| self.catch_up.get(lane))
            .flatten();
        if let Some(&end) = backlog.max(caught).filter(|&&end| end > now) {
            wake.at(end);
            return true;
        }
        false
    }
}

#[derive(Default)]
pub(super) struct Wake(pub Option<u64>);
impl Wake {
    pub fn at(&mut self, time: u64) {
        self.0 = Some(self.0.map_or(time, |old| old.min(time)));
    }
}

/// A catch-up wait states its held files this long before it ends (TS
/// `QUIET_DEMAND_LEAD_MS`, row 011-424). The 20 s wait after a cancel is
/// shorter, so it states nothing.
pub const QUIET_DEMAND_LEAD_MS: u64 = 30_000;
/// The most files a wait for quiet states (TS `QUIET_DEMAND_FILES`).
pub const QUIET_DEMAND_FILES: usize = 64;

impl Scheduler {
    /// The queued fast catch-up files of the lanes whose catch-up wait ends
    /// within `QUIET_DEMAND_LEAD_MS` of `now`, at most `QUIET_DEMAND_FILES`
    /// (TS `quietDemand`, 011 C4 step 5 and C10), and when that count next
    /// changes with no new event: a wait's entry into its lead, or its end.
    /// None without a catch-up wait. Like stable, this is demand, not
    /// admission: a background route (possibly stale until `refresh_routes`)
    /// or a dormant remote does not remove a file still queued under a live
    /// wait. Reads only: the queue is walked only while a lane is in its lead.
    pub fn quiet_demand(&self, now: u64) -> (usize, Option<u64>) {
        let mut soon = BTreeSet::new();
        let mut wake = Wake::default();
        for (&lane, &end) in self.quiet.catch_up.iter().filter(|(_, end)| **end > now) {
            let lead = end.saturating_sub(QUIET_DEMAND_LEAD_MS);
            if lead > now {
                wake.at(lead);
            } else {
                soon.insert(lane);
                wake.at(end);
            }
        }
        if soon.is_empty() {
            return (0, wake.0);
        }
        let files = self
            .pending()
            .filter(|e| {
                e.work.group.is_none() && e.origin == Origin::CatchUp && soon.contains(&e.work.lane)
            })
            .take(QUIET_DEMAND_FILES)
            .count();
        (files, wake.0)
    }

    /// Each lane's open waits for quiet, for status: after a cancel, and (`true`)
    /// before its catch-up. Reads no file.
    pub fn quiet_ends(&self, now: u64) -> impl Iterator<Item = (Lane, bool, u64)> {
        let ends = |of: &BTreeMap<Lane, u64>, catch_up| {
            let open = of.iter().filter(move |(_, end)| **end > now);
            open.map(move |(&lane, &end)| (lane, catch_up, end))
                .collect::<Vec<_>>()
        };
        ends(&self.quiet.backlog, false)
            .into_iter()
            .chain(ends(&self.quiet.catch_up, true))
    }

    /// Suppress new starts and edit cancellations, but not host deadlines.
    pub fn hold_until(&mut self, until: Option<u64>) {
        self.hold = until;
    }

    /// A keyed admission barrier, e.g. a held claim or an external retry gate.
    /// A new key drops the barrier. A time at or before now releases it.
    pub fn defer(&mut self, id: FileId, key: &str, until: u64) -> bool {
        let Some(e) = self.files.get_mut(&id) else {
            return false;
        };
        if e.work.key != key || e.phase != Phase::Queued {
            return false;
        }
        e.ready_at = until;
        true
    }

    /// Named waits take open files in request order. Unseen files can join
    /// up to (but not at) `until`. Open members survive that boundary.
    pub fn promote(&mut self, now: u64, files: &[FileId], until: u64) {
        if until <= now {
            return;
        }
        let rank = self.sequence();
        let broad = self.are_many(files.iter().copied());
        for &id in files {
            match self.files.get_mut(&id) {
                Some(e) if matches!(e.phase, Phase::Queued | Phase::Running(_)) => {
                    e.join(rank, broad);
                }
                Some(e) if e.phase == Phase::Settled => (),
                _ => {
                    if self.waits.get(&id).is_none_or(|&(_, end)| end <= now) {
                        self.waits.insert(id, (rank, until));
                    }
                }
            }
        }
    }

    /// A named wait's source readers (011 C15): fast work already queued at
    /// its key joins one batch. Unlike `promote` this never remembers an
    /// unseen file and never touches a group's entry, so it only reorders.
    pub fn move_up(&mut self, files: &[(FileId, &str)]) -> usize {
        let rank = self.sequence();
        let broad = self.are_many(files.iter().map(|f| f.0));
        let mut moved = 0;
        for &(id, key) in files {
            if let Some(e) = self.files.get_mut(&id)
                && e.phase == Phase::Queued
                && e.work.group.is_none()
                && e.work.key == key
            {
                e.join(rank, broad);
                moved += 1;
            }
        }
        moved
    }

    /// The same for one file that only waits until nobody edits. Without that wait
    /// it runs as soon, and on a warm runner.
    pub fn move_up_held(&mut self, now: u64, id: FileId, key: &str) {
        let held = self.files.get(&id).is_some_and(|e| {
            let wake = &mut Wake::default();
            e.phase == Phase::Queued && self.quiet.holds(now, e, Kind::Backlog, wake)
        });
        if held {
            self.move_up(&[(id, key)]);
        }
    }

    /// A HEAD move releases even the delayed runner part of that revision.
    /// A named wait uses None: release current waits but do not set a watermark.
    pub fn release_catch_up(&mut self, through: Option<u64>) {
        self.quiet.released = self.quiet.released.max(through);
        self.quiet.catch_up.clear();
    }

    pub fn release_all(&mut self) {
        self.release_catch_up(None);
        self.quiet.backlog.clear();
    }

    /// Use for unlisted, deleted or unkeyable files. A late run cannot recreate one.
    pub fn forget(&mut self, id: FileId) {
        self.files.remove(&id);
        self.waits.remove(&id);
        self.unlisted.remove(&id);
    }

    /// Seed a trusted result or consume a store hit. A forced request cannot be met by a hit.
    pub fn cached(&mut self, work: Work) -> bool {
        if work.forced
            || self.files.get(&work.id).is_some_and(|e| {
                e.work.revision > work.revision
                    || (e.work.key == work.key
                        && (matches!(e.phase, Phase::Running(_))
                            || (e.phase == Phase::Queued && e.work.forced)))
            })
        {
            return false;
        }
        let id = work.id;
        self.waits.remove(&id);
        self.unlisted.remove(&id);
        self.files
            .insert(id, Entry::new(work, 0, Origin::Backlog, Phase::Settled));
        true
    }

    /// Supply a miss, including the content key. Only an actual input change
    /// supersedes a run: a newer revision alone does not invalidate the key.
    pub fn enqueue(&mut self, now: u64, work: Work, origin: Origin) {
        self.miss(now, work, origin, false);
    }

    /// A peer added reads between runs. Keep any count and rest, including
    /// the original deadline: another report cannot postpone the next try.
    pub fn enqueue_peer(&mut self, now: u64, work: Work) {
        self.miss(now, work, Origin::Backlog, true);
    }

    fn miss(&mut self, now: u64, work: Work, mut origin: Origin, peer: bool) {
        if let Some(group) = work.group {
            assert!(
                self.groups.contains_key(&group),
                "unconfigured scheduler group {group}"
            );
        }
        let seq = self.sequence();
        let open = self.runs(work.id);
        let asked = self.asked_only(&work);
        let names = self.moved_names(&work);
        let cut = self.open_run_is_cut(work.id);
        let old = self.files.get_mut(&work.id);
        if let Some(e) = old.as_deref()
            && e.work.revision > work.revision
        {
            return;
        }
        let mut entry = Entry::new(work, seq, origin, Phase::Queued);
        // Whoever names it backlog has no edit that moved the key (032-760),
        // unless its settings were edited (032-761).
        entry.by_edit = origin != Origin::Backlog || entry.work.edited;
        let news = entry.by_edit;
        let mut was_catch_up = false;
        if let Some(old) = old {
            // The engine queues it anew, for another key or at the same one. One
            // that its broken setup moved itself is no reason to start that again.
            if old.rest.take_if(|r| *r == rest::Rest::Setup).is_some()
                && self.unsure
                && old.work.key != entry.work.key
                && !entry.work.forced
                && !self.waits.contains_key(&entry.work.id)
            {
                entry.keep(old, news);
                entry.origin = origin.min(old.origin).kept();
                (entry.phase, entry.rest) = (Phase::Unknown, Some(rest::Rest::Setup));
                self.files.insert(entry.work.id, entry);
                return;
            }
            let same = old.work.key == entry.work.key;
            let only = matches!(old.phase, Phase::Running(_)) || old.by_run;
            entry.by_run = open && only && (entry.work.by_run || same && old.by_run);
            let only = matches!(old.phase, Phase::Running(_)) || old.itself;
            let itself = entry.work.by_run || entry.work.itself;
            entry.itself = open && only && (itself || same && old.itself);
            if old.phase != Phase::Settled {
                origin = origin.min(old.origin);
                entry.keep(old, news);
            }
            // Without a run of the file somebody else moved the key: an edit.
            // Names that come and go in the worktree itself are none.
            let names_only =
                old.by_names && old.phase != Phase::Settled && entry.work.same_but_names(&old.work);
            let outside = entry.work.outside && !open && !names_only;
            let ours = open || names_only || outside || peer;
            if !same && ours && !entry.work.forced && !entry.work.edited {
                entry.carry(old, (asked, cut), outside, names.as_ref());
                if entry.rest.is_some() {
                    entry.origin = origin.kept();
                    self.files.insert(entry.work.id, entry);
                    return;
                }
            }
            if old.phase == Phase::Queued {
                entry.seq = old.seq;
                was_catch_up = old.origin == Origin::CatchUp;
                // A second look ends with its key, and a stronger ask is none.
                if !entry.work.forced && (same || !old.work.second) {
                    entry.work.forced = old.work.forced;
                    entry.work.second = old.work.second;
                    entry.explicit |= old.explicit && old.work.forced;
                }
                if same {
                    entry.cap = old.cap;
                    entry.count_on(old);
                    entry.requested = old.requested;
                    entry.lost_starts = old.lost_starts;
                    entry.commit_asked = old.commit_asked;
                    entry.ready_at = old.ready_at;
                    entry.claim = std::mem::take(&mut old.claim);
                    if entry.work.forced || origin == Origin::Edit {
                        entry.wake_claim();
                    }
                    entry.cut = old.cut;
                    entry.left = old.left;
                    entry.work.here = old.work.here;
                }
            } else if same && !entry.work.forced && old.phase != Phase::Unknown {
                // The selected revision remains frozen on the flight. Remember
                // this observation too, so a delayed older rekey cannot win.
                old.work.revision = entry.work.revision;
                return;
            }
            (entry.batch, entry.broad) = (old.batch, old.broad);
            entry.explicit |= old.batch.is_some();
        } else if let Some(left) = self.unlisted.remove(&entry.work.id) {
            origin = origin.min(left);
        }
        // Neither wait for quiet is about a key that moved by itself.
        if news {
            self.quiet.queued(now, &entry.work, origin, was_catch_up);
        }
        entry.origin = origin.kept();
        if let Some((rank, end)) = self.waits.remove(&entry.work.id)
            && now < end
        {
            entry.batch.get_or_insert(rank);
            entry.explicit = true;
        }
        self.files.insert(entry.work.id, entry);
    }
}

impl Scheduler {
    /// Queued at a start, for no edit: it takes no place in an edit's run, whose
    /// results would wait for it.
    pub fn left_waiting(&mut self, id: FileId) {
        if let Some(entry) = self.files.get_mut(&id) {
            entry.left = true;
        }
    }
}

impl Entry {
    fn new(work: Work, seq: u64, origin: Origin, phase: Phase) -> Self {
        Self {
            work,
            seq,
            origin,
            phase,
            cap: usize::MAX,
            refused: 0,
            retry: Retry::Ordinary,
            spared: 0,
            counted: None,
            by_names: false,
            by_run: false,
            itself: false,
            tried: vec![],
            rest: None,
            batch: None,
            broad: false,
            cut: false,
            left: false,
            by_edit: false,
            explicit: false,
            requested: false,
            lost_starts: 0,
            commit_asked: false,
            ready_at: 0,
            claim: Default::default(),
        }
    }
}
