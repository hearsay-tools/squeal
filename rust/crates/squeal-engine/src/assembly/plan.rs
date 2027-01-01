mod evidence;
use super::*;
use crate::outcomes::Check;
use squeal_scheduler::{Lane, Origin, Priority, Work};

#[derive(Default)]
pub(super) struct Inventory {
    pub index: Option<Index>,
    /// Only an edit's own tests, ahead of the rest (`first.rs`).
    pub partial: bool,
    /// Of a first part: what its lanes said of it.
    pub lanes: Option<std::sync::Arc<first::Lanes>>,
    pub cuts: HashMap<usize, edit::Cut>,
    pub admissions: HashMap<String, std::sync::Arc<host::Admission>>,
    /// The count of withdrawals that its listing answered for.
    pub withdrawals: Option<u64>,
    pub quiet_omitted: Option<usize>,
    pub install_roots: Vec<(String, Option<PathId>)>,
    projects: HashMap<String, u32>,
    names: Vec<String>,
    // Host part and path table id. Project slots survive a relist in a different order.
    entries: BTreeMap<FileId, Entry>,
}
struct Entry {
    part: u32,
    path: PathId,
    owner: u32,
    gap: Option<host::Gap>,
    settled: Settled,
}
impl Inventory {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    /// How many files each host part has.
    pub fn sizes(&self) -> HashMap<usize, usize> {
        let mut sizes = HashMap::new();
        for entry in self.entries.values() {
            *sizes.entry(entry.part as usize).or_default() += 1;
        }
        sizes
    }
    /// The projects of these host parts.
    pub fn projects_of(&self, part: impl Fn(usize) -> bool) -> Vec<&str> {
        let of = self.entries.iter().filter(|(_, e)| part(e.part as usize));
        // The entries are in the order of their projects.
        let mut projects: Vec<_> = of.map(|(id, _)| id.project).collect();
        projects.dedup();
        let name = |p| self.names[p as usize].as_str();
        projects.into_iter().map(name).collect()
    }
    /// One of its runners lists more tests than this.
    pub fn is_long(&self, tests: usize) -> bool {
        self.sizes().into_values().any(|n| n > tests)
    }
    /// `before`: the whole inventory that this one, a first part, came after.
    pub fn replace(
        &self,
        before: Option<&Self>,
        scan: &Scan,
        index: Index,
        ledger: &mut Ledger,
        config: &Config,
    ) -> io::Result<Self> {
        let mut next = Self {
            index: Some(index),
            partial: false,
            lanes: None,
            cuts: HashMap::new(),
            admissions: scan.admissions.clone(),
            withdrawals: Some(scan.withdrawals),
            quiet_omitted: None,
            install_roots: vec![],
            projects: self.projects.clone(),
            names: self.names.clone(),
            entries: BTreeMap::new(),
        };
        for env in &scan.environments {
            // A native peer uses its own install, even without local admission.
            let part = scan.parts[&env.runner.project] as usize;
            if !matches!(config.hosts[part], Spec::Js(..)) {
                continue;
            }
            let root = env
                .root
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|s| ledger.intern(s.as_bytes()))
                .transpose()?;
            next.install_roots.push((env.runner.project.clone(), root));
        }
        for c in &scan.closures {
            let f = &c.test_file;
            let n = slot(next.names.len())?;
            let project = *next.projects.entry(f.project.clone()).or_insert_with(|| {
                next.names.push(f.project.clone());
                n
            });
            let path = ledger.paths().lookup(f.path.as_bytes()).unwrap();
            let id = FileId {
                project,
                path: path.slot(),
            };
            next.entries.insert(
                id,
                Entry {
                    settled: (self.entries.get(&id))
                        .or_else(|| before?.entries.get(&id))
                        .map(|e| e.settled.clone())
                        .unwrap_or_default(),
                    gap: scan.incomplete.get(f).cloned(),
                    part: scan.parts[&f.project],
                    path,
                    owner: slot(
                        config
                            .facts
                            .owner_of(&f.project, &f.path.encode_utf16().collect::<Vec<_>>()),
                    )?,
                },
            );
        }
        Ok(next)
    }
    pub fn id(&self, ledger: &Ledger, file: &TestFileRef) -> Option<FileId> {
        let id = FileId {
            project: *self.projects.get(&file.project)?,
            path: ledger.paths().lookup(file.path.as_bytes())?.slot(),
        };
        self.entries.contains_key(&id).then_some(id)
    }
    pub fn listed(&self, (project, path): &(String, PathId)) -> Option<FileId> {
        let id = FileId {
            project: *self.projects.get(project)?,
            path: path.slot(),
        };
        self.entries.contains_key(&id).then_some(id)
    }
    pub fn contains(&self, id: FileId) -> bool {
        self.entries.contains_key(&id)
    }
    // A refreshed index can have a different traversal order. Borrow its identities
    // (also the outcome lookup keys), retaining the inventory's stable FileId order.
    pub fn rows(
        &self,
    ) -> impl Iterator<Item = (FileId, &(String, PathId), &crate::keying::FileKey)> {
        let rows = self.index.as_ref().map_or(&[][..], Index::rows);
        assert_eq!(rows.len(), self.entries.len());
        let mut ordered: Vec<_> = rows
            .iter()
            .map(|(name, key)| {
                let id = FileId {
                    project: self.projects[&name.0],
                    path: name.1.slot(),
                };
                (id, name, key)
            })
            .collect();
        ordered.sort_unstable_by_key(|row| row.0);
        ordered.into_iter()
    }
    /// What its walk leaves open. Whether a result can count is `saving`.
    pub fn gap(&self, id: FileId) -> Option<&host::Gap> {
        self.entries.get(&id)?.gap.as_ref()
    }
    pub fn owner(&self, id: FileId) -> usize {
        self.entries[&id].owner as usize
    }
    pub fn part(&self, id: FileId) -> usize {
        self.entries[&id].part as usize
    }
    pub fn file(&self, ledger: &Ledger, id: FileId) -> TestFileRef {
        let path = ledger.paths().resolve(self.entries[&id].path).unwrap();
        TestFileRef::new(
            &self.names[id.project as usize],
            str::from_utf8(path).unwrap(),
        )
    }
    pub fn files<'a>(
        &'a self,
        ledger: &'a Ledger,
    ) -> impl Iterator<Item = (FileId, TestFileRef)> + 'a {
        self.entries.keys().map(|&id| (id, self.file(ledger, id)))
    }
    pub fn key<'a>(&'a self, ledger: &Ledger, file: &TestFileRef) -> &'a str {
        &self.index.as_ref().unwrap().get(ledger, file).unwrap().key
    }
}

pub(in crate::assembly) use evidence::{Installs, Settled};
pub(super) use evidence::{duration, took};
impl WorktreeEngine {
    pub(super) fn work(&self, inventory: &Inventory, id: FileId, f: &TestFileRef) -> Work {
        let part = inventory.entries[&id].part;
        let (lane, slot) = Spec::lane(&self.config.hosts, part as usize);
        let mut w = Work::new(
            id,
            inventory.key(&self.ledger, f).into(),
            self.ledger.number() as u64,
            Lane(lane as u32),
        );
        w.part = part;
        w.bare = (inventory.index.as_ref())
            .and_then(|i| i.get(&self.ledger, f))
            .and_then(|key| key.bare.clone());
        w.placement = self.reg.background;
        w.promoted_placement = self.reg.promoted;
        w.slot = slot;
        let group = inventory.owner(id);
        let g = &self.config.facts.groups()[group];
        if g.index.is_some() || g.name != "tests" {
            w.group = Some(group as u32);
            if let Some(n) = self.config.limits(group)["maxWorkers"].as_i64() {
                w.max_workers = n as usize;
            }
        }
        // 032-371: a routed host plans from its local table as `Host::Js`
        // does. None before its local start (cold remote stays lazy).
        let routed;
        let table = match self.hosts.get(part as usize) {
            Some(Host::Js(host)) => Some(&host.values().widths),
            Some(Host::Routed(host)) => {
                routed = host.widths();
                routed.as_deref()
            }
            _ => None,
        };
        if let Some(width) = table.and_then(|t| host::width_limits(t, f.project.as_str())) {
            if let Some(max) = width.ceiling {
                w.max_workers = w.max_workers.min(max);
            }
            if let Some(min) = width.floor {
                // Work::width applies the floor last. A project pinned to one
                // worker (or a stricter group cap) wins even without isolation.
                w.min_workers = w.min_workers.max(min).min(w.max_workers);
            }
        }
        if w.promoted_placement == squeal_scheduler::Placement::Local
            && self.config.hosts[part as usize].at().separate_pass()
        {
            // Vitest's own default, where the project names no number.
            static CPUS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let cpus =
                *CPUS.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
            let ceiling = table
                .and_then(|t| host::width_limits(t, f.project.as_str()))
                .and_then(|l| l.ceiling);
            w.own_workers = Some(ceiling.unwrap_or(cpus - 1).max(w.min_workers).max(1));
        }
        let known = self.outcomes.known(&self.ledger, f);
        w.duration_ms = known.and_then(duration).or_else(|| self.times.get(id));
        w.priority = if known.is_some_and(|k| k.states.iter().any(|s| s.outcome == Outcome::Fail)) {
            Priority::Failing
        } else if self.changed.contains(&inventory.entries[&id].path) {
            Priority::Edited
        } else if self.affected.contains(&id) {
            Priority::Transitive
        } else {
            Priority::NeverRun
        };
        w
    }

    pub(super) fn publish(&mut self, mut next: Inventory) -> io::Result<()> {
        self.note_names();
        let peer_growth = std::mem::take(&mut self.peer_growth);
        for (f, k) in self.remote.lookup.inherited.drain() {
            next.record_taken(&self.ledger, &f);
            self.outcomes.take_over(&self.ledger, &f, k)?;
        }
        // The first complete inventory is also a replacement for the restart seed.
        // A failed runner's files keep their history until it lists again.
        // A first part says nothing of any other file.
        let (back, held) = if next.partial {
            (HashMap::new(), Withheld::all())
        } else {
            (self.close_gaps(), self.withheld())
        };
        let baseline = self.inventory.index.is_none()
            || (self.inventory.partial && self.first.before.is_none())
            || std::mem::take(&mut self.remote.lookup.baseline);
        // The whole inventory from before is what the next one is compared with.
        let ahead = next.partial && !baseline;
        self.scheduler
            .take_back(std::mem::take(&mut self.first.queue));
        let mut kept = Vec::new();
        for (project, path) in std::mem::take(&mut self.seeded) {
            let file = TestFileRef::new(
                project,
                str::from_utf8(self.ledger.paths().require(path)?).map_err(io::Error::other)?,
            );
            if next.id(&self.ledger, &file).is_none() {
                if held.covers(&file.project) {
                    kept.push((file.project, path));
                } else {
                    self.outcomes.forget(&self.ledger, &file)?;
                }
            }
        }
        self.keep_second_looks(|id| !ahead && !next.contains(id));
        let whole = self.first.before.as_ref();
        let known = whole.into_iter().chain([&self.inventory]);
        let known: BTreeMap<_, _> = known.flat_map(|i| i.files(&self.ledger)).collect();
        for (id, file) in known {
            if !next.entries.contains_key(&id) {
                let whole = self.first.before.as_ref().unwrap_or(&self.inventory);
                if ahead && whole.contains(id) {
                    continue;
                }
                if held.covers(&file.project) {
                    self.scheduler.unlist(id);
                    kept.push((file.project, self.ledger.intern(file.path.as_bytes())?));
                } else {
                    self.scheduler.forget(id);
                    self.edit_moves.files.remove(&id);
                    self.outcomes.forget(&self.ledger, &file)?;
                }
            }
        }
        self.seeded = kept;
        if ahead {
            self.part_from_cut_runs(&next);
            self.first.queue = self.scheduler.set_aside(|id| next.contains(id));
        }
        let warm = self.config.facts.baseline_on_start() == "lookup-then-run-missing";
        let moved_late = self.moves.late(next.index.as_ref().unwrap());
        let mut edits = Vec::new();
        self.read_times(&next);
        for (id, file) in next.files(&self.ledger) {
            // Nothing of a runner's first listing is news, also when it failed at start.
            let entry = &next.entries[&id];
            let returning = back.get(&entry.part);
            let back = returning.is_some();
            let changed = returning.unwrap_or(&self.changed);
            let baseline = baseline || (back && self.outcomes.known(&self.ledger, &file).is_none());
            let key = next
                .index
                .as_ref()
                .unwrap()
                .get(&self.ledger, &file)
                .unwrap();
            let changed_selection = self.first.selection(&self.inventory, &file.project)
                != next.selection(&file.project);
            let last = self.first.known(&self.inventory, &self.ledger, &file);
            // A previous first part may have run this file and the latest
            // one left it out. Then `last` is from the whole listing before
            // both. Compare with the work we just took back, even if settled.
            let scheduled = if self.inventory.partial {
                self.scheduler.state(id).map(|(w, _)| &w.key)
            } else {
                None
            };
            let moved = scheduled.or_else(|| last.map(|k| &k.key)) != Some(&key.key);
            let decided = scheduled.is_some() && !moved;
            let mut work = self.work(&next, id, &file);
            // Name a move here, before a settings change can send its miss
            // to the backlog. A partial listing can publish it first.
            let by_edit =
                !baseline && (moved || changed_selection) && (!changed.is_empty() || back);
            if by_edit && !self.tentative_inventory() {
                self.edit_moves.open(id, self.ledger.number());
            }
            if self.hit(&next, id, &file, key) {
                if self.scheduler.cached(work) {
                    self.edit_moves.settle(id, &self.scheduler);
                }
                continue;
            }
            // Handed over by a predecessor: a proven miss runs once (011 C4, 011-33).
            let owed = self.owed_miss(&next, id, &file, key);
            if !self.tentative_inventory()
                && ((baseline && !decided)
                    || moved
                    || changed_selection
                    || owed
                    || self.reschedule.contains_key(&id))
            {
                // The scheduler otherwise coalesces a miss at a settled key.
                if (changed_selection || self.reschedule.contains_key(&id))
                    && matches!(self.scheduler.state(id), Some((_, Phase::Settled)))
                {
                    self.scheduler.forget(id);
                }
                let ran = self.outcomes.known(&self.ledger, &file).map(|k| &k.run);
                let ran = ran.and_then(|r| (r.worktree == self.worktree).then_some(r.revision));
                let edits_of = (key.inputs.iter())
                    .filter(|p| changed.contains(p) && self.earlier.is_reason(p, owed, ran));
                let edits_of: Vec<PathId> = edits_of.copied().collect();
                let edited = !edits_of.is_empty();
                // Pending work handed over at startup might be an earlier
                // edit. Do not lose it, even if a peer owns the run.
                if !by_edit && (edited || owed || self.scheduler.waits_unlisted(id)) {
                    self.edit_moves.open(id, self.ledger.number());
                }
                let index = next.index.as_ref().unwrap();
                let is_code = |&p: &PathId| {
                    !self.first.told(&p) && self.keying.is_code(&self.ledger, &file, index, p)
                };
                work.edited = edits_of.iter().any(is_code);
                work.outside = !edited && self.linked.moved.contains(&id);
                // The first part queued it for an edit that is told by now, and
                // its own run moved the key. The entry must not keep the old one.
                let follows = self.inventory.partial && moved && self.scheduler.state(id).is_some();
                // Its runner failed, or the settings changed, before its result.
                let waited = self.scheduler.waits_unlisted(id);
                // An import can enlarge the inputs of a whole project. A miss at
                // the new key is still a baseline miss. Preserve outstanding work,
                // and never let this exception survive an edit or a new selection.
                let lookup = self.import_at == Some(self.ledger.number())
                    && self.changed.is_empty()
                    && last.is_some()
                    && !changed_selection
                    && !work.outside
                    && !self.reschedule.contains_key(&id)
                    && !matches!(
                        self.scheduler.state(id),
                        Some((_, Phase::Queued | Phase::Running(_)))
                    );
                // A peer extends the key, not the work (032-1186). Still take a
                // hit above. A lost result, an edit or a request still needs a
                // run. Never start a lookup-only miss just for another read.
                let peer = peer_growth.contains(&id)
                    && last.is_some()
                    && !changed_selection
                    && !work.outside
                    && !back
                    && !owed
                    && !waited
                    && !edited
                    && self.changed.is_empty()
                    && !self.reschedule.contains_key(&id);
                let untouched = peer
                    && self.scheduler.state(id).is_none()
                    && self.outcomes.known(&self.ledger, &file).is_none();
                if (baseline || lookup || untouched)
                    && !warm
                    && !edited
                    && !owed
                    && !follows
                    && !waited
                {
                    continue;
                }
                if back && changed.contains(&entry.path) {
                    work.priority = work.priority.min(Priority::Edited);
                }
                let nobody =
                    !baseline && !changed_selection && !back && !work.edited && !work.outside;
                work.by_run = nobody && self.moved_by_run(&next, id, &file, false);
                work.itself = nobody && !peer && self.moved_by_run(&next, id, &file, true);
                let confirms = owed && self.later.confirmed(&file);
                if owed {
                    owed::consume(&mut self.owed, &mut self.scheduler, id, &file, &key.key);
                }
                let alone = work.group.is_none();
                // As in the stable: a runner's settings and the installed
                // packages name no test, so all of them run in the background.
                if alone
                    && self
                        .keying
                        .by_settings(&self.ledger, &file, index, last, changed)
                {
                    self.scheduler.enqueue(self.now, work, Origin::Backlog);
                    continue;
                }
                if alone && (baseline && edited || !baseline && moved && !self.changed.is_empty()) {
                    work.older = baseline && !back && self.is_older(&key.inputs);
                    let late = moved_late.as_ref();
                    let earlier = edits_of.iter().filter(|p| self.earlier.contains(p));
                    let earlier: Vec<PathId> = earlier.copied().collect();
                    let only = |p| late.is_some_and(|late| self.moves.catches_up(late, p));
                    edits.push(edit::Miss {
                        late: only(&edits_of),
                        before: (!earlier.is_empty()).then(|| only(&earlier)),
                        file,
                        work,
                    });
                    continue;
                }
                // Without any change, the key moved by what a run read or wrote:
                // nobody waits for that (032-760). An edit made while its runner
                // had failed is seen only now that the file is listed again.
                let origin = if baseline && edited {
                    Origin::Edit
                } else if let Some(&before) = self.reschedule.get(&id) {
                    before
                } else if (baseline && !follows)
                    || (self.changed.is_empty() && !owed && !back)
                    || (confirms && !edited)
                {
                    Origin::Backlog
                } else {
                    Origin::Edit
                };
                if peer {
                    self.scheduler.enqueue_peer(self.now, work);
                } else {
                    self.scheduler.enqueue(self.now, work, origin);
                }
                if owed && !edited {
                    self.scheduler.left_waiting(id);
                }
            }
        }
        self.enqueue_edits(&mut next, edits);
        for (file, (key, run)) in self.later.rejected.drain() {
            if let Some(id) = next.id(&self.ledger, &file) {
                self.scheduler.rejected(id, &key, run);
            }
        }
        if !self.tentative_inventory() {
            self.settle_owed(&next);
            // A tentative list cannot schedule a miss. Keep the numbered
            // changes for the first real baseline, even across repeated lists.
            if next.partial {
                self.hold_first(&next);
            } else {
                self.import_at = None;
                self.first.listed();
                self.changed.clear();
                self.earlier.clear();
                self.moves.clear();
                self.linked.moved.clear();
            }
        }
        self.carried = !self.changed.is_empty();
        self.planner_wake = None;
        if !next.partial {
            self.reschedule.clear();
            self.affected.clear();
            self.first.before = None;
            self.flights.iter_mut().for_each(|f| f.aside = false);
        }
        let last = std::mem::replace(&mut self.inventory, next);
        if ahead {
            self.first.before.get_or_insert(last);
        }
        Ok(())
    }
}
