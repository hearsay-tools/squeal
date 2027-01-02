use super::{standing::Standing, *};

/// Last observation for an owner loop. No per-file walk, history copy or I/O.
#[derive(Clone, Copy, Debug)]
pub struct Control<'a> {
    pub edit_seq: i64,
    /// Also advances for a HEAD change without a numbered revision.
    pub withdrawals: u64,
    pub revision: i64,
    /// A named request can use this inventory. Not a currentness claim.
    pub ready: bool,
    pub awaiting_install: bool,
    /// A hook can still compare the publication a finished run settles beside.
    pub standing: Standing,
    /// No edit is known since the last publication.
    pub no_edit: bool,
    /// The same of a first part, for a hook that names its files.
    pub first: Standing,
    pub problem: Option<&'a str>,
    pub last_loss: Option<&'a str>,
    pub running: bool,
    pub executing: bool,
    /// A run has ended and waits for its proof or its write. An inventory
    /// published before that is not the one that judges it.
    pub settling: bool,
    /// The same without the runs that only wait for others (`gather.rs`):
    /// they count as running, so what is published holds beside them.
    pub judging: bool,
    pub pending: bool,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    pub files: usize,
    pub hosts: usize,
    pub events: u64,
    pub idle_due: bool,
    pub quiet: bool,
    /// At rest, and a result that it lacks was stored since (`later.rs`).
    pub missed: bool,
    /// Runners with no listing because they failed. `ready` covers the others.
    pub failed_runners: usize,
    /// The last comparison with the files failed (032-1267). Not one that is
    /// only due, and no matter how the runners stand.
    pub look_failed: bool,
    /// One of them is being tried again now.
    pub retrying: bool,
    /// Test files whose walk was taken over, and not made here yet (032-1425).
    pub unconfirmed: usize,
    pub walks_taken: u64,
}
impl Control<'_> {
    /// For a hook that names its files. At most one of the two is not `No`.
    pub fn named(&self) -> Standing {
        if self.standing == Standing::No {
            self.first
        } else {
            self.standing
        }
    }
}
#[derive(Debug)]
pub struct Status {
    pub revision: i64,
    pub ready: bool,
    pub problem: Option<String>,
    pub last_loss: Option<String>,
    /// Includes a terminal report still awaiting verification or acknowledgement.
    pub running: bool,
    pub executing: bool,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    pub files: Vec<FileStatus>,
    pub hosts: Vec<i64>,
    pub events: u64,
    pub idle_due: bool,
}
#[derive(Debug)]
pub struct FileStatus {
    pub file: TestFileRef,
    pub key: String,
    /// Evidence at this key, not necessarily passing evidence.
    pub current: bool,
    pub known: Option<Known>,
    pub phase: Option<Phase>,
    /// As in `FileView`.
    pub looks_again: bool,
}

impl WorktreeEngine {
    /// The current input hints belong to a whole index, never a partial pass.
    pub fn unmatched_inputs(&self) -> Option<&[String]> {
        if !self.control().ready || self.tentative_inventory() {
            return None;
        }
        Some(&self.inventory.index.as_ref()?.unmatched)
    }

    /// What the repository said when the keys were made, if one of them has it.
    pub fn keyed_git(&self) -> Option<crate::keying::KeyedGit> {
        self.inventory.index.as_ref()?.keyed_git()
    }

    /// What the runners said for the user since the last call.
    pub fn take_remarks(&mut self) -> Vec<String> {
        std::mem::take(&mut self.remarks)
    }
    /// Pause admission and preemption, not observation, control or runner deadlines.
    pub fn hold_until(&mut self, until: Option<u64>) {
        if self.hold != until {
            self.planner_wake = None;
        }
        self.hold = until;
        self.scheduler.hold_until(until);
    }
    /// A caller measurement, never process state read from inside this registration.
    pub fn set_load_per_cpu(&mut self, load: f64) -> io::Result<()> {
        if !load.is_finite() || load < 0. {
            return Err(io::Error::other("invalid load per CPU"));
        }
        let previous = self.load_per_cpu;
        self.load_per_cpu = load;
        for (id, g) in self.config.facts.groups().iter().enumerate() {
            let limits = self.config.limits(id);
            let guard = if g.name == "slow" {
                Some(limits)
            } else {
                limits.get("deferUnderLoad")
            };
            if let Some(guard) = guard {
                let bound = match guard["maxLoadPerCpu"] {
                    Value::Int(n) => n as f64,
                    Value::Real(n) => n,
                    _ => 1.,
                };
                if (previous > bound) != (load > bound) {
                    self.planner_wake = None;
                }
                self.scheduler.set_overloaded(slot(id)?, load > bound);
            }
        }
        Ok(())
    }
    /// Every tier from its start to its exact ack, for capacity
    /// reconciliation. The first owns any pending result write.
    pub fn active_tiers(&self) -> impl Iterator<Item = &squeal_scheduler::Tier> {
        self.flights.iter().map(|f| &f.tier)
    }
    /// Those that hold a place in the pool: not a slot whose run has ended,
    /// which is active up to its save (032-602), and none that was set aside.
    pub fn charged_tiers(&self) -> impl Iterator<Item = &squeal_scheduler::Tier> {
        let charged = self.flights.iter().filter(|f| !f.left_place);
        charged.map(|f| &f.tier)
    }
    /// Those with fewer files that still run than workers they started with,
    /// and how many (011 C10, row 011-97). One sent away can run here again. A
    /// slow tier's workers are not counted in files.
    pub fn tails(&self) -> impl Iterator<Item = (squeal_scheduler::RunId, usize)> {
        use squeal_scheduler::{Allocation, Kind};
        self.charged_tiers().filter_map(|tier| {
            let workers = match tier.allocation {
                Allocation::Local(workers) => workers,
                Allocation::Remote(_) => tier.files.len(),
                Allocation::Unleased => return None,
            };
            let left = self.scheduler.left_of(tier.id);
            (tier.kind != Kind::Slow && left < workers).then_some((tier.id, left))
        })
    }
    /// The tier of a lone run, else the first that is not beside another.
    pub fn active_tier(&self) -> Option<&squeal_scheduler::Tier> {
        self.flights
            .iter()
            .min_by_key(|f| f.beside)
            .map(|f| &f.tier)
    }
    /// The group and the runner that name an ask's lane in status.
    pub fn lane_of(
        &self,
        lane: squeal_scheduler::Lane,
        group: Option<u32>,
    ) -> Option<(String, &'static str)> {
        let facts = &self.config.facts;
        let project = self.config.hosts.get(lane.0 as usize)?.required_project();
        let runner = project.map_or(squeal_policy::Kind::Vitest, |p| facts.runner_kind(p));
        let group = group.and_then(|g| facts.groups().get(g as usize));
        let name = group.map_or("tests".into(), |g| g.name.to_string());
        Some((name, runner.id()))
    }
    /// The published inventory can be used, by the engine itself also when it
    /// is a first part.
    pub(super) fn published(&self) -> bool {
        self.problem.is_none()
            && self.pending().is_none()
            && self.deferred.is_none()
            && !self.reconciling
            && !self.restart
            && matches!(self.state, State::Ready | State::Quiet)
            && !self.held()
            && self.hosts.iter().all(|h| h.healthy())
    }
    /// Why an edit can wait for a full pass, when the system refuses watches.
    pub fn watch_limit(&self) -> Option<WatchLimit> {
        self.watch.limit()
    }
    /// A tool may have changed a file. Only at such a limit is that news.
    pub fn look_soon(&mut self) {
        self.watch.look_soon();
    }
    /// A comparison has committed a nonempty index conflict set. This can
    /// answer a request for status, never confirm the withdrawn listing.
    pub fn merge_observed(&self) -> bool {
        !self.reconciling
            && self.deferred.is_none()
            && self.pending().is_none()
            && self
                .ledger
                .head()
                .and_then(|h| h.unmerged.as_ref())
                .is_some_and(|p| !p.is_empty())
    }
    pub fn control(&self) -> Control<'_> {
        let pending = self.pending().is_some();
        let (failed_runners, retrying) = self.gap_counts();
        Control {
            edit_seq: self.edit_moves.seq,
            withdrawals: self.withdrawals,
            revision: self.ledger.number(),
            awaiting_install: self.missing_install().is_some(),
            ready: self.published() && !self.inventory.partial && !self.asks_a_machine(),
            standing: self.standing(),
            no_edit: self.no_edit(),
            first: self.first_standing(),
            problem: self.problem.as_deref(),
            last_loss: self.last_loss.as_deref(),
            running: !self.flights.is_empty(),
            executing: self.flights.iter().any(Flight::active),
            settling: !self.flights.iter().all(Flight::active),
            judging: self.judges(),
            hold_until: self.hold.filter(|&t| t > self.now),
            conflict: self.ledger.head().is_some() && self.held(),
            quiet: self.state == State::Quiet,
            missed: self.state == State::Quiet && self.later.missed,
            pending,
            failed_runners,
            look_failed: self.look_failed,
            retrying,
            unconfirmed: self.unconfirmed(),
            walks_taken: self.walks_taken(),
            files: self.inventory.len(),
            hosts: self.hosts.len(),
            events: self.events,
            idle_due: self.idle_deadline().is_some_and(|d| d <= self.now)
                && self.flights.is_empty()
                && !pending,
        }
    }
    /// The key and phase of each file queued or running, a group's that waits
    /// for its moment too. Not a visit of the inventory.
    pub fn unfinished(&self) -> impl Iterator<Item = (&str, Phase)> {
        self.queue_status().map(|(key, phase, _)| (key, phase))
    }
    /// The peer each queued file waits for, only for a status request.
    pub fn queue_status(&self) -> impl Iterator<Item = (&str, Phase, Option<&str>)> {
        self.scheduler
            .shown_unfinished()
            .filter(|(w, _)| !self.scheduler.looks_again(w.id))
            .map(|(w, phase)| {
                (
                    w.key.as_str(),
                    phase,
                    self.scheduler.waiting_for(w.id, self.now),
                )
            })
    }
    /// Count of held files and one claimant, for ps.
    pub fn peer_wait(&mut self, now: u64) -> Option<(usize, String)> {
        self.scheduler.peer_wait(now)
    }
    /// Sample readiness once. Inspect counts before asking for ordered row views.
    pub fn status_view(&self) -> StatusView<'_> {
        StatusView::new(self, false)
    }
    pub fn status(&self) -> Status {
        let view = self.status_view();
        let control = view.control();
        let files = view
            .files()
            .map(|row| FileStatus {
                file: TestFileRef::new(row.project, row.path),
                key: row.key.to_owned(),
                current: row.current,
                known: row.known.cloned(),
                phase: row.phase,
                looks_again: row.looks_again,
            })
            .collect();
        Status {
            revision: control.revision,
            ready: control.ready,
            problem: control.problem.map(str::to_owned),
            last_loss: control.last_loss.map(str::to_owned),
            running: control.running,
            executing: control.executing,
            hold_until: control.hold_until,
            conflict: control.conflict,
            files,
            hosts: view.hosts().collect(),
            events: control.events,
            idle_due: control.idle_due,
        }
    }
}

/// Borrows the last observation, without constructing selections or cloning states.
pub struct StatusView<'a> {
    engine: &'a WorktreeEngine,
    control: Control<'a>,
    /// Shows a publication that stands while the engine lists (`standing`).
    stands: bool,
}

pub struct FileView<'a> {
    pub edit: Option<(EditMove, &'a squeal_policy::ResolvedGroup)>,
    pub project: &'a str,
    pub path: &'a str,
    pub key: &'a str,
    pub current: bool,
    pub known: Option<&'a Known>,
    pub phase: Option<Phase>,
    /// It waits for a run at this key, also while `phase` shows an older one that
    /// goes on (`Scheduler::shown`). Whoever asks for a run joins that next one.
    pub queued: bool,
    /// Waiting for a group's moment that no request opened. Phase pages
    /// include files not yet queued, not just `scheduler.awaits_moment`.
    pub awaits_moment: bool,
    /// A named wait must still wait for the group, without requesting it.
    pub moment_pending: bool,
    /// Its runs were refused again and again, so it waits for its next one
    /// (032-585). `known` says why.
    pub rests: bool,
    /// Its new failure stands, and the file runs or waits to run once more to
    /// confirm it (032-904). `phase` does not say so.
    pub looks_again: bool,
    /// It has no result while somebody writes in this folder, which its test lists
    /// (032-1394). A request waits for it.
    pub awaits_folder: Option<&'a str>,
    /// Its key is of a walk that another worktree made, and this one not yet.
    pub unconfirmed: bool,
}

/// Borrowed scheduling and key details. Ownership is unavailable during reload.
pub struct FileDetailView<'a> {
    pub file: FileView<'a>,
    pub owner: Option<&'a squeal_policy::ResolvedGroup>,
    pub tier: Option<squeal_scheduler::Kind>,
    pub keyed: bool,
    /// Another worktree's run extended its inputs since this publication.
    pub grown: bool,
    /// Its run has ended, and the result is not saved yet.
    pub ended: bool,
    pub dependencies: &'a str,
    pub runtime: &'a str,
    pub view: Option<&'a str>,
    pub unmade: usize,
    /// Why the file can keep no result: nothing answers for some of its inputs.
    pub saving: Saving<'a>,
    /// The source does not name every import, with source lines. What the runs
    /// import is in the key, so this is a note and no reason to lack a result.
    pub learned: Option<&'a str>,
}

impl<'a> StatusView<'a> {
    pub(super) fn new(engine: &'a WorktreeEngine, stands: bool) -> Self {
        let mut control = engine.control();
        control.ready |= stands;
        control.quiet &= !stands;
        Self {
            engine,
            control,
            stands,
        }
    }
    pub fn control(&self) -> Control<'a> {
        self.control
    }
    pub fn hosts(&self) -> impl Iterator<Item = i64> {
        self.engine
            .hosts
            .iter()
            .filter(|h| !matches!(h, Host::Failed))
            .map(|h| h.pid())
    }
    /// Allocates one ordered list of borrowed rows. No file visits until this call.
    pub fn files(&self) -> impl Iterator<Item = FileView<'a>> {
        self.rows().map(|(_, _, _, file)| file)
    }
    /// Only the bounded phase pages need edit provenance. Plain snapshots,
    /// hooks and checkpoints need no second lookup per file.
    pub fn edit_files(
        &self,
        selecting: bool,
        mut paused: impl FnMut() -> bool,
    ) -> impl Iterator<Item = FileView<'a>> {
        let e = self.engine;
        self.rows().map(move |(id, _, _, mut file)| {
            // The first listing may leave a file off the queue altogether.
            // Its group still owns its moment: a named wait cannot convert
            // that baseline miss (or a resting non-edit file) into a retry.
            if !file.current && matches!(file.phase, None | Some(Phase::Unknown)) {
                file.awaits_moment = e.config.facts.groups()[e.inventory.owner(id)].at != "edit";
            }
            if file.awaits_moment {
                file.moment_pending =
                    match e.config.facts.groups()[e.inventory.owner(id)].at.as_str() {
                        Some("commit") => selecting,
                        Some("pause" | "stop") => file.phase == Some(Phase::Queued) && paused(),
                        _ => false,
                    };
            }
            file.edit = e
                .edit_moves
                .files
                .get(&id)
                .map(|m| (m.clone(), &e.config.facts.groups()[e.inventory.owner(id)]));
            file
        })
    }
    pub fn worktree(&self) -> &'a str {
        self.engine.worktree()
    }
    pub fn incarnation(&self) -> &'a str {
        &self.engine.reg.incarnation
    }
    /// Share the settled configuration of this view, never reread the workspace.
    pub fn policy(&self) -> std::sync::Arc<squeal_policy::LoadedPolicy> {
        self.engine.config.loaded.clone()
    }
    pub fn withdrawals(&self) -> u64 {
        self.engine.withdrawals
    }
    pub fn refining(&self) -> bool {
        let e = self.engine;
        !self.stands
            && (e.reconciling
                || e.deferred.is_some()
                || e.restart
                || e.inventory.partial
                || !matches!(e.state, State::Ready | State::Quiet))
    }
    /// At least so many tests that edits reach are not listed since, so nothing
    /// says how they stand. 0 also if no whole listing came before.
    pub fn reached(&self) -> usize {
        self.engine.reached()
    }
    /// How many files the listing leaves out on purpose. None without a whole listing.
    pub fn omitted(&self) -> Option<usize> {
        let e = self.engine;
        if self.control.ready && e.tentative_inventory() {
            return e.remote.lookup.omitted;
        }
        if self.stands && e.state == State::Quiet {
            return e.inventory.quiet_omitted;
        }
        if !self.control.ready || self.control.quiet || e.hosts.len() != e.config.hosts.len() {
            return None;
        }
        e.hosts
            .iter()
            .try_fold(0usize, |n, h| n.checked_add(h.omitted()?))
    }
    /// Whether the runner of this project reads the file as it starts, so that
    /// it is an input of all its tests: an env file, there or not (032-1096).
    pub fn starts_with(&self, project: &str, path: &str) -> bool {
        let e = self.engine;
        let id = e.ledger.paths().lookup(path.as_bytes());
        let index = e.inventory.index.as_ref();
        let project = index.and_then(|index| index.projects.get(project));
        id.zip(project)
            .is_some_and(|(id, p)| p.optional.contains(&id))
    }
    /// Of each project that says so, the folder from which its runner matches
    /// the filters of a typed command (032-899). By name.
    pub fn filters_from(&self) -> Vec<(String, String)> {
        let projects = self.engine.inventory.index.iter().flat_map(|i| &i.projects);
        let mut from: Vec<_> = projects
            .filter_map(|(name, key)| Some((name.clone(), key.filters_from.clone()?)))
            .collect();
        from.sort_unstable();
        from
    }
    pub fn groups(&self) -> &'a [squeal_policy::ResolvedGroup] {
        self.engine.config.facts.groups()
    }
    pub fn file_details(&self) -> impl Iterator<Item = FileDetailView<'a>> {
        let e = self.engine;
        self.rows().map(move |(id, key, keyed, file)| {
            let group = self
                .control
                .ready
                .then(|| &e.config.facts.groups()[e.inventory.owner(id)]);
            let mut flights = e.flights.iter();
            let flight = flights.find(|f| file.phase == Some(Phase::Running(f.tier.id)));
            FileDetailView {
                file,
                owner: group,
                tier: flight.map(|f| f.tier.kind),
                keyed,
                grown: self.stands && e.grown.contains(&id),
                ended: flight.is_some_and(|f| !f.active()),
                dependencies: &key.dependencies,
                runtime: &key.runtime,
                view: key.view.as_deref(),
                unmade: key.unmade.len(),
                saving: e.inventory.saving(id, key, e.tentative_inventory()),
                learned: match e.inventory.gap(id) {
                    Some(host::Gap::Learned(reason)) => Some(reason),
                    _ => None,
                },
            }
        })
    }
    fn rows(
        &self,
    ) -> impl Iterator<Item = (FileId, &'a crate::keying::FileKey, bool, FileView<'a>)> {
        let e = self.engine;
        let (control, stands) = (self.control, self.stands);
        e.inventory.rows().map(move |(id, name, key)| {
            let known = e.outcomes.known_by_id(name);
            let path = str::from_utf8(e.ledger.paths().resolve(name.1).unwrap()).unwrap();
            // A second look leaves the result as it is, up to its own (032-904).
            let looking = e.scheduler.looks_again(id);
            let looks_again = looking || e.owes_second_look(&name.0, path, &key.key);
            let raw = e.scheduler.state(id).map(|(_, phase)| phase);
            let phase = raw.map(|phase| match looking {
                true => Phase::Settled,
                false => e.scheduler.shown(id, phase),
            });
            let keyed = control.ready
                && !control.quiet
                && !(stands && e.grown.contains(&id))
                && (stands || e.inventory.index.as_ref().unwrap().fresh(&e.ledger))
                && (e.inventory).keyed(id, key, e.tentative_inventory(), known);
            let current = keyed
                && phase == Some(Phase::Settled)
                && known.is_some_and(|k| e.inventory.trusted(id, k, &key.key));
            (
                id,
                key,
                keyed,
                FileView {
                    edit: None,
                    project: &name.0,
                    path,
                    key: &key.key,
                    current,
                    known,
                    phase,
                    queued: !looking && raw == Some(Phase::Queued),
                    awaits_moment: !matches!(phase, Some(Phase::Running(_)))
                        && e.scheduler.awaits_moment(id),
                    moment_pending: false,
                    rests: e.scheduler.rests(id),
                    looks_again,
                    awaits_folder: (!current)
                        .then(|| {
                            e.listing
                                .hidden_of(&e.ledger, Some(e.now), |dir| key.lists(dir))
                        })
                        .flatten(),
                    unconfirmed: !e.walks.unconfirmed.is_empty()
                        && e.has_unconfirmed(&TestFileRef::new(&name.0, path)),
                },
            )
        })
    }
}
