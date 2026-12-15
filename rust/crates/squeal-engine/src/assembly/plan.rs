mod evidence;
use super::*;
use crate::outcomes::Check;
use squeal_scheduler::{Lane, Origin, Priority, Work};
use squeal_wire::HostRunner;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Inventory {
    pub index: Option<Index>,
    pub admissions: HashMap<String, std::sync::Arc<host::Admission>>,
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
    incomplete: Option<String>,
    settled: Option<std::sync::Arc<str>>,
}
impl Inventory {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn replace(
        &self,
        scan: &Scan,
        index: Index,
        ledger: &mut Ledger,
        config: &Config,
    ) -> io::Result<Self> {
        let mut next = Self {
            index: Some(index),
            admissions: scan.admissions.clone(),
            install_roots: vec![],
            projects: self.projects.clone(),
            names: self.names.clone(),
            entries: BTreeMap::new(),
        };
        for env in &scan.environments {
            // Native install fingerprints come from their admission, not JS locks.
            if next.admissions.contains_key(&env.runner.project)
                || env.runner.runner_name == "process"
            {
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
                    settled: self.entries.get(&id).and_then(|e| e.settled.clone()),
                    incomplete: scan.incomplete.get(f).cloned(),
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
    pub fn incomplete(&self, id: FileId) -> Option<&str> {
        self.entries.get(&id)?.incomplete.as_deref()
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

// Like durationOf in scheduler/files.ts: older file checks held only overhead.
fn duration(known: &Known) -> Option<u64> {
    let mut file = 0_f64;
    let mut cases = 0_f64;
    let mut measured = false;
    for state in &known.states {
        if let Some(ms) = state.duration_ms {
            measured = true;
            match state.check {
                Check::File => file = file.max(ms),
                Check::Test(_) => cases += ms,
            }
        }
    }
    measured.then(|| file.max(cases).ceil() as u64)
}

impl WorktreeEngine {
    /// Promote a named request, including an unseen baseline miss. No remote fallback.
    pub fn request(&mut self, files: &[TestFileRef], until: u64) -> io::Result<()> {
        if self.remote().is_some_and(|r| r.dormant()) || !self.remote.owed.is_empty() {
            let answer = self.wake_remote(true);
            if answer.is_ok() || self.remote().is_some_and(|r| r.waits_for_lease()) {
                self.remote.owed.push((files.to_vec(), until));
            }
            return answer.map_err(io::Error::other);
        }
        if let Some(remote) = self.remote() {
            remote.reach_now();
        }
        if !self.control().ready {
            return Err(io::Error::other("not ready to request tests"));
        }
        let mut ids = vec![];
        for f in files {
            let id = self
                .inventory
                .id(&self.ledger, f)
                .ok_or_else(|| io::Error::other(format!("not listed: {f:?}")))?;
            ids.push(id);
        }
        for (&id, file) in ids.iter().zip(files) {
            if self
                .scheduler
                .state(id)
                .is_none_or(|(_, phase)| phase == Phase::Unknown)
            {
                let work = self.work(&self.inventory, id, file);
                self.scheduler.enqueue(self.now, work, Origin::Backlog);
            }
            self.scheduler
                .request(id, self.inventory.key(&self.ledger, file));
        }
        self.scheduler.promote(self.now, &ids, until);
        self.planner_wake = None;
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(())
    }

    pub(super) fn work(&self, inventory: &Inventory, id: FileId, f: &TestFileRef) -> Work {
        let part = inventory.entries[&id].part;
        let mut w = Work::new(
            id,
            inventory.key(&self.ledger, f).into(),
            self.ledger.number() as u64,
            Lane(part),
        );
        w.part = part;
        w.placement = self.reg.background;
        w.promoted_placement = self.reg.promoted;
        if matches!(
            &self.config.hosts[part as usize],
            Spec::Js(HostRunner::NodeTest, _)
        ) {
            w.slot = Some(1);
        }
        let group = inventory.owner(id);
        let g = &self.config.facts.groups()[group];
        if g.index.is_some() || g.name != "tests" {
            w.group = Some(group as u32);
            if let Some(n) = self.config.limits(group)["maxWorkers"].as_i64() {
                w.max_workers = n as usize;
            }
        }
        let known = self.outcomes.known(&self.ledger, f);
        w.duration_ms = known.and_then(duration);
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

    pub(super) fn publish(&mut self, next: Inventory) -> io::Result<()> {
        // The first complete inventory is also a replacement for the restart seed.
        for (project, path) in self.seeded.drain(..) {
            let file = TestFileRef::new(
                project,
                str::from_utf8(self.ledger.paths().require(path)?).map_err(io::Error::other)?,
            );
            if next.id(&self.ledger, &file).is_none() {
                self.outcomes.forget(&self.ledger, &file)?;
            }
        }
        for (id, file) in self.inventory.files(&self.ledger) {
            if !next.entries.contains_key(&id) {
                self.scheduler.forget(id);
                self.outcomes.forget(&self.ledger, &file)?;
            }
        }
        let baseline = self.inventory.index.is_none();
        let warm = self.config.facts.baseline_on_start() == "lookup-then-run-missing";
        for (id, file) in next.files(&self.ledger) {
            let key = next
                .index
                .as_ref()
                .unwrap()
                .get(&self.ledger, &file)
                .unwrap();
            let changed_selection =
                self.inventory.selection(&file.project) != next.selection(&file.project);
            let moved = self
                .inventory
                .index
                .as_ref()
                .and_then(|i| i.get(&self.ledger, &file))
                .is_none_or(|before| before.key != key.key);
            let work = self.work(&next, id, &file);
            let known = self.outcomes.known(&self.ledger, &file);
            if next.incomplete(id).is_none()
                && (key.unmade.is_empty() || known.is_some_and(|k| k.remote.is_some()))
                && known.is_some_and(|k| next.trusted(id, k, &key.key))
            {
                self.scheduler.cached(work);
            } else if moved || changed_selection || self.reschedule.contains(&id) {
                // The scheduler otherwise coalesces a miss at a settled key.
                if changed_selection
                    && matches!(self.scheduler.state(id), Some((_, Phase::Settled)))
                {
                    self.scheduler.forget(id);
                }
                let edited = key.inputs.iter().any(|p| self.changed.contains(p));
                if baseline && !warm && !edited {
                    continue;
                }
                let origin = if baseline && !edited {
                    Origin::Backlog
                } else {
                    Origin::Edit
                };
                self.scheduler.enqueue(self.now, work, origin);
            }
        }
        self.planner_wake = None;
        self.inventory = next;
        self.reschedule.clear();
        self.changed.clear();
        self.affected.clear();
        Ok(())
    }
}
