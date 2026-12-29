use super::*;
use crate::{
    install::lockfile,
    keying::{Impact, Lazy},
    revision::FileStat,
};
use squeal_watch::Batch;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

pub(super) struct PendingPass {
    pass: Pass,
    impact: Option<Impact>,
    /// What it reaches of the runs aside. None: nobody can tell.
    reached_aside: Option<Vec<TestFileRef>>,
    lost: bool,
    revealed: bool,
    /// Some listings were looked at for the first time, and nothing else.
    first: bool,
    preserve_index: bool,
    pub(super) environment_confirmed: bool,
    pub(super) force_withdrawal: bool,
}

impl PendingPass {
    fn changed(&self) -> bool {
        let rev = self.pass.revision();
        rev.number().is_some()
            || !rev.touched().is_empty()
            || (!self.pass.moved().is_empty() && !self.first)
            || self.lost
            || self.revealed
    }

    pub(super) fn withdraws(&self, ledger: &Ledger) -> bool {
        let rev = self.pass.revision();
        self.changed()
            || !self.pass.moved().is_empty()
            || self.force_withdrawal
            || ledger.head() != Some(rev.head())
            || rev
                .updates()
                .iter()
                .any(|u| u.record.is_none() || u.record.as_ref() != ledger.record(u.path))
    }
}
impl WorktreeEngine {
    /// A retry reads the same token and data until the exact submission is acknowledged.
    pub fn pending(&self) -> Option<(u64, Write<'_>)> {
        let write = if let Some(batch) = &self.pass {
            Write::Revision(batch.pass.revision())
        } else if let Some(next) = &self.publishing {
            Write::Inventory(next.index.as_ref().unwrap())
        } else {
            Write::Results(self.outcomes.pending()?)
        };
        Some((self.token, write))
    }
    /// Listing movement, watch loss, quiet wake and environment drift can
    /// invalidate published keys without a durable ledger update.
    pub fn pending_pass_changed(&self) -> bool {
        self.pass
            .as_ref()
            .is_some_and(|p| p.changed() || p.force_withdrawal)
    }

    /// After a start git does not list an ignored input, and the first pass
    /// leaves what the ledger knows of it unverified (032-1051). Whether each
    /// such file is as it was recorded, by its stat alone. An error is no yes.
    /// The listing never finds the lockfile of a linked install, so there the
    /// packages are compared with those that the keys were made with.
    pub fn unlisted_stand(&self) -> bool {
        let Some(batch) = &self.pass else {
            return false;
        };
        let mut linked = batch.pass.unseen().iter().any(|&id| self.is_lockfile(id));
        let seen: HashSet<_> = (batch.pass.revision().updates().iter())
            .map(|u| u.path)
            .collect();
        let root = self.reg.env.root();
        let mut rest = self.ledger.unverified().filter(|id| !seen.contains(id));
        let stand = rest.all(|id| {
            let Ok(name) = self.ledger.paths().require(id) else {
                return false;
            };
            let Ok(now) = FileStat::on_disk(&root.join(OsStr::from_bytes(name))) else {
                return false;
            };
            let last = self.ledger.record(id).map(|r| r.stat);
            // There, but known as absent, since the listing does not find it.
            let hidden = last.is_none() && now.is_some() && self.is_lockfile(id);
            linked |= hidden;
            hidden || now == last
        });
        stand && (!linked || self.installs_stand())
    }

    fn is_lockfile(&self, id: PathId) -> bool {
        let name = self.ledger.paths().resolve(id);
        name.is_some_and(|n| str::from_utf8(n).is_ok_and(lockfile))
    }

    /// A subset is valid only for this exact revision, and only if the
    /// writer still sees the same shared-input stamp and verified lineage.
    pub fn pending_withdrawal(&self) -> Option<Vec<TestFileRef>> {
        self.probe_withdrawal();
        self.actual_withdrawal()
    }
    fn probe_withdrawal(&self) {
        use std::io::Write as _;
        let Some(batch) = self.pass.as_ref() else { return };
        let stage = batch.pass.revision();
        if !self.pending_pass_changed() && stage.changes().is_empty() { return; }
        let index = self.inventory.index.as_ref();
        let impact = batch.impact.as_ref();
        let mut v = std::collections::BTreeMap::new();
        macro_rules! count { ($k:ident, $x:expr) => {v.insert(stringify!($k), ($x) as usize)}; }
        count!(changes, stage.changes().len());
        count!(no_number, stage.number().is_none());
        count!(no_index, index.is_none());
        count!(no_impact, impact.is_none());
        count!(environment, !batch.environment_confirmed);
        count!(refresh, !self.can_confirm_refresh());
        count!(host_count, self.hosts.len() != self.config.hosts.len());
        count!(cache, self.cache.len() != self.hosts.iter().filter(|h| !matches!(h, Host::Failed)).count());
        count!(not_js, self.hosts.iter().filter(|h| !matches!(h,Host::Js(_) | Host::Failed)).count());
        count!(no_omitted, self.hosts.iter().filter(|h| matches!(h,Host::Js(_)) && h.omitted().is_none()).count());
        count!(unhealthy, self.hosts.iter().filter(|h| !h.healthy()).count());
        count!(stale, index.is_some_and(|i| !i.fresh(&self.ledger)));
        count!(tentative,self.tentative_inventory());
        count!(partial,self.inventory.partial);
        count!(restart,self.restart);
        count!(held,self.held());
        count!(lost,batch.lost);
        count!(force,batch.force_withdrawal);
        count!(withdraw_next,self.withdraw_next);
        count!(head,self.ledger.head().is_none_or(|h| h.head != stage.head().head));
        count!(unmerged,!stage.head().unmerged.as_ref().is_some_and(Vec::is_empty));
        count!(moved,batch.pass.moved().len());
        count!(touched,stage.touched().len());
        count!(no_changes,stage.changes().is_empty());
        count!(missing_hash,stage.changes().iter().filter(|c| c.old_hash.is_none() || c.new_hash.is_none()).count());
        count!(patches,impact.is_some_and(|i| i.patches));
        count!(listing_readers,impact.map_or(0, |i| i.listing_readers.len()));
        count!(not_incremental,impact.map_or(0,|i| i.invalidations.iter().filter(|p| !scan::incremental(p)).count()));
        count!(inventory,self.inventory.len());
        count!(limit,self.inventory.len()/4);
        if let Some(index) = index {
            let mut lazy=Lazy::default();
            let mut files: HashSet<_> = impact.into_iter().flat_map(|i| i.affected.iter().cloned()).collect();
            count!(affected,files.len());
            let mut counts=[0usize;8];
            for (id, _, key) in self.inventory.rows() {
                let a=key.globs;
                let b=!key.unmade.is_empty();
                let c=self.inventory.gap(id).is_some();
                let d=!lazy.all_inputs(key);
                for (n,item) in [a,b,c,d,key.imports.is_none(),d && key.imports.is_some(),a||b||c||d,b||c||d].into_iter().enumerate(){counts[n]+=item as usize;}
                if a||b||c||d {files.insert(self.inventory.file(&self.ledger,id));}
            }
            count!(globs,counts[0]); count!(unmade,counts[1]); count!(gap,counts[2]); count!(lazy,counts[3]); count!(no_imports,counts[4]); count!(dynamic,counts[5]); count!(uncertain,counts[6]); count!(except_globs,counts[7]);
            count!(union,files.len());count!(over_limit,files.len()>self.inventory.len()/4);
            count!(installs,!matches!(index.installs_match(self.reg.env.root()), Ok(true)));
        }
        let mut f=std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_LOG")).unwrap();
        let _=f.write_all(format!("engine {:?}\n",v).as_bytes());
    }
    fn actual_withdrawal(&self) -> Option<Vec<TestFileRef>> {
        let batch = self.pass.as_ref()?;
        let stage = batch.pass.revision();
        let index = self.inventory.index.as_ref()?;
        let impact = batch.impact.as_ref()?;
        if !batch.environment_confirmed
            || !self.can_confirm_refresh()
            || !self.hosts.iter().all(Host::healthy)
            || !index.fresh(&self.ledger)
            || self.tentative_inventory()
            || self.inventory.partial
            || self.restart
            || self.held()
            || batch.lost
            || batch.force_withdrawal
            || self.withdraw_next
            || self.ledger.head()?.head != stage.head().head
            || !stage.head().unmerged.as_ref().is_some_and(Vec::is_empty)
            || !batch.pass.moved().is_empty()
            || !stage.touched().is_empty()
            || stage.changes().is_empty()
            || stage
                .changes()
                .iter()
                .any(|c| c.old_hash.is_none() || c.new_hash.is_none())
            || impact.patches
            || !impact.listing_readers.is_empty()
            || !impact.invalidations.iter().all(scan::incremental)
        {
            return None;
        }
        let limit = self.inventory.len() / 4;
        let mut lazy = Lazy::default();
        let mut files: HashSet<_> = impact.affected.iter().cloned().collect();
        for (id, _, key) in self.inventory.rows() {
            if key.globs
                || !key.unmade.is_empty()
                || self.inventory.gap(id).is_some()
                || !lazy.all_inputs(key)
            {
                files.insert(self.inventory.file(&self.ledger, id));
            }
            if files.len() > limit {
                return None;
            }
        }
        // This is the last comparison before journal capture, outside SQL.
        // On any uncertainty the Revision still commits, withdrawing all.
        if !matches!(index.installs_match(self.reg.env.root()), Ok(true)) {
            return None;
        }
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_unstable_by(|a, b| (&a.project, &a.path).cmp(&(&b.project, &b.path)));
        Some(files)
    }

    /// Copy alongside the pending inventory. Only use after committing that
    /// inventory, with the corresponding complete set of file_hashes rows.
    pub fn inventory_inputs(&self) -> io::Result<ExactInputs> {
        if self.publishing.is_none() {
            return Err(io::Error::other("no pending inventory"));
        }
        let names = self
            .keying
            .exact_inputs()
            .map(|id| self.ledger.paths().require(id).map(<[u8]>::to_vec))
            .collect::<io::Result<_>>()?;
        Ok(ExactInputs {
            worktree: self.worktree.clone(),
            revision: self.ledger.number(),
            names,
        })
    }

    /// Merge with shared globListings in the inventory transaction, never replace.
    pub fn inventory_globs(&self) -> io::Result<Vec<GlobListings>> {
        if self.publishing.is_none() {
            return Err(io::Error::other("no pending inventory"));
        }
        self.keying.glob_delta(&self.ledger)
    }

    /// Resolve file ids while serializing the pending inventory; no table-local ids on disk.
    pub fn inventory_files(&self) -> impl Iterator<Item = TestFileRef> + '_ {
        self.publishing
            .as_ref()
            .unwrap_or(&self.inventory)
            .files(&self.ledger)
            .map(|(_, f)| f)
    }
    pub fn learned(&self) -> Option<&Value> {
        self.flights.first()?.learned.as_ref()
    }
    /// Only for independently verified inherited history of this root, before
    /// the first step. Like own restart seeds, these still need a fresh key.
    pub fn restore_inherited(&mut self, rows: Vec<(TestFileRef, Known)>) -> io::Result<()> {
        if self.token != 0 {
            return Err(io::Error::other("late inherited history"));
        }
        for (f, k) in rows {
            let path = self.ledger.intern(f.path.as_bytes())?;
            self.outcomes.seed(&self.ledger, &f, k)?;
            self.restored.insert((f.project.clone(), path));
            self.seeded.push((f.project, path));
        }
        Ok(())
    }
    pub fn ack(&mut self, token: u64) -> io::Result<()> {
        self.ack_with_retained(token, Vec::new())
    }
    /// A target row may have appeared after peer lookup. Publish the evidence
    /// the writer actually retained (or a miss), never the rejected candidate.
    pub fn ack_with_retained(
        &mut self,
        token: u64,
        retained: Vec<(TestFileRef, Option<Known>)>,
    ) -> io::Result<()> {
        if token != self.token || self.pending().is_none() {
            return Err(io::Error::other("no matching writer submission"));
        }
        self.check_project_nodes();
        if let Some(batch) = self.pass.take() {
            return self.accept_pass(batch);
        }
        if let Some(mut next) = self.publishing.take() {
            for (file, kept) in retained {
                if self.remote.lookup.inherited.remove(&file).is_none() {
                    return Err(io::Error::other("no matching inherited candidate"));
                }
                if let Some(k) = kept {
                    self.outcomes.take_over(&self.ledger, &file, k)?;
                }
            }
            next.index.as_mut().unwrap().release_closures();
            self.publish(next)?;
            if !self.inventory.partial {
                self.before = None;
                self.compared.set(None);
                self.later.published(self.now);
            } else {
                self.later.gave_way();
            }
            self.listed.publish();
            self.stands = Some(self.withdrawals);
            self.bare = false;
            self.grown.clear();
            self.keying.ack_globs();
            // The host can be lost while this inventory was on the writer queue.
            if self.restart || self.state == State::Dirty {
                self.state = State::Dirty;
            } else {
                self.state = State::Ready;
                self.problem = None;
                self.failures = 0;
            }
            return Ok(());
        }
        // Completion rechecks can install a fresh index without another publication.
        if let Some(index) = &mut self.inventory.index {
            index.release_closures();
        }
        self.accept_results()
    }
    pub(super) fn submit(&mut self) -> io::Result<()> {
        self.token = self
            .token
            .checked_add(1)
            .ok_or_else(|| io::Error::other("writer tokens exhausted"))?;
        Ok(())
    }
    pub(super) fn stage(&mut self, batch: Batch, at: i64) -> io::Result<()> {
        // A named hint can affect JS discovery even when git sees no file
        // delta. Only a hint-free periodic pass can leave hosts asleep.
        let hinted = !batch.paths.is_empty();
        let full = batch.reconcile;
        let mut pass = match self.observe_change(&batch, at) {
            Err(e) if self.looks_again(&e) => {
                // Its hints go into the next look, which is a whole one.
                self.deferred = Some(Batch {
                    reconcile: true,
                    ..batch
                });
                return Ok(());
            }
            pass => pass?,
        };
        let quiet = self.state == State::Quiet;
        let moved = quiet && (full || hinted || pass.changed()) && self.environment_moved()?;
        if moved {
            // Other packages can hide behind the walks of a closed host.
            self.cache.clear();
        }
        if quiet
            && (moved
                || hinted
                || self.ledger.head() != Some(pass.pass.revision().head())
                || pass.force_withdrawal)
        {
            pass.force_withdrawal = true;
            self.state = State::Dirty;
        }
        // Preserve the journal's FIFO cursor check and peer refresh even for
        // a no-op. Native admission was checked on a hint-free periodic drain.
        if self.state == State::Ready
            && !self.held()
            && !self.restart
            && !self.withdraw_next
            && self.invalidations.is_empty()
            && (self.inventory.admissions.is_empty() || (full && !hinted))
            && !pass.withdraws(&self.ledger)
        {
            if self.environment_moved()? || !self.check_project_nodes() {
                self.withdraw_producers();
            } else {
                pass.preserve_index = true;
            }
        }
        pass.force_withdrawal |= std::mem::take(&mut self.withdraw_next);
        self.pass = Some(pass);
        self.submit()
    }
    pub(super) fn full_pass(&mut self, at: i64) -> io::Result<PendingPass> {
        self.observe_change(
            &Batch {
                paths: vec![],
                lost: None,
                reconcile: true,
            },
            at,
        )
    }
    /// Also true when the look must be repeated: a run is not saved without it.
    pub(super) fn completion_moved(&mut self, at: i64) -> io::Result<bool> {
        let check = match self.full_pass(at) {
            Err(e) if self.looks_again(&e) => return Ok(true),
            check => check?,
        };
        if !self.pass_moved(&check) {
            // Comparison only. No stat, epoch or listing publication without ack.
            return Ok(false);
        }
        self.pass = Some(check);
        self.submit()?;
        Ok(true)
    }
    pub(super) fn pass_moved(&self, check: &PendingPass) -> bool {
        check.changed() || self.ledger.head() != Some(check.pass.revision().head())
    }
    // Unlike confirm, watch, forced reconcile and completion can find an
    // edit before checking producers. Git cannot see ignored install inputs.
    // Never block the Revision on a failed comparison: withdraw everything
    // and let discovery report the problem. Native probes are asynchronous,
    // so only a complete local JS inventory is eligible for this shortcut.
    fn observe_change(&mut self, batch: &Batch, at: i64) -> io::Result<PendingPass> {
        let mut check = self.observe(batch, at)?;
        if check.pass.revision().number().is_some()
            && self.can_confirm_refresh()
            && self
                .inventory
                .index
                .as_ref()
                .is_some_and(|i| i.fresh(&self.ledger))
        {
            // `pending_withdrawal` compares the packages, later than here and
            // for each file.
            check.environment_confirmed = !self.settings_moved() && self.check_project_nodes();
        }
        Ok(check)
    }
    pub(super) fn observe(&mut self, batch: &Batch, at: i64) -> io::Result<PendingPass> {
        self.cut_on_hint(batch)?;
        if let Some(loss) = &batch.lost {
            self.loss(format!("watch: {loss:?}"));
        }
        self.listing.set_moving(self.folders_move());
        let ended = self.flights.iter().filter(|f| !f.active());
        let ended = ended.map(|f| match f.tier.allocation {
            squeal_scheduler::Allocation::Local(workers) => workers,
            squeal_scheduler::Allocation::Unleased => f.files.len(),
            squeal_scheduler::Allocation::Remote(_) => 0,
        });
        self.listing.set_threads((self.reg.threads)(ended.sum()));
        let pass =
            self.listing
                .stage_attached(&mut self.ledger, &mut self.watch, batch, self.now, at);
        let pass = self.looked(pass)?;
        let impact = match &self.inventory.index {
            Some(i) => i.impact(&self.ledger, &pass).map(Some),
            None => {
                let news = !pass.moved().is_empty() || !pass.revision().touched().is_empty();
                let look = news && self.first_look(&pass).unwrap_or(false);
                Ok(self.first_edit(&pass, look))
            }
        };
        let mut impact = match impact {
            // Do not lose the byte-named revision or keep a partially invalidated
            // JS graph. A whole-host barrier subsumes every individual reader.
            Err(e)
                if e.get_ref()
                    .is_some_and(|err| err.is::<std::str::Utf8Error>()) =>
            {
                self.loss(format!("JS invalidation requires a host restart: {e}"));
                None
            }
            other => other?,
        };
        // A runner expands a glob when it transforms the module and never again
        // by itself. For an added file it looks at every glob. Another entry,
        // such as an ignored file, is no file edit, so name the modules.
        let added = |c: &crate::revision::Change| c.old_hash.is_none();
        if let Some(impact) = &mut impact
            && !pass.revision().changes().iter().any(added)
        {
            let (_, whole) = pass.tops();
            let moved = pass.moved().iter().filter(|name| whole || *name != "./");
            let modules = self
                .keying
                .globbing(&self.ledger, &moved.cloned().collect::<Vec<_>>())?;
            let edited = modules.into_iter().map(|path| InvalidatedPath {
                path,
                kind: squeal_wire::runner::Change::Change,
            });
            impact.invalidations.extend(edited);
        }
        if let Some(told) = &mut impact {
            let led = self.led_configs(&told.invalidations)?;
            // Like the edit of a tsconfig itself, before there is a listing.
            let restart = self.inventory.index.is_none() && !led.is_empty();
            told.invalidations.extend(led);
            if restart {
                impact = None;
            }
        }
        // A prepared guest need not have an opaque member. When an exact
        // input first reaches it, even a seed (no revision) needs a new tree.
        let revealed = self.remote.handle.is_some() && self.listing.revealed(&pass);
        if revealed {
            impact = None;
        }
        // The list and the walks of this scan hold: it goes on to its keys.
        let first = self.state == State::Key
            && pass.first_seen()
            && self.keying.awaits_own_look(&self.ledger)
            && impact
                .as_ref()
                .is_some_and(|i| !i.patches && i.invalidations.is_empty());
        // A path recorded as absent for its place alone can be there. No key
        // names it before the next publication, so no later look would tell.
        // A lockfile behind a link is no such path: the fingerprint of the
        // install that each key has tells of it (032-603, 032-1051).
        let unproven = |id: &PathId| {
            self.ledger.hash(*id) == crate::revision::Content::Unknown && !self.is_lockfile(*id)
        };
        let force_withdrawal =
            pass.unseen().iter().any(unproven) || self.absent_input_appeared(&pass)?;
        Ok(PendingPass {
            reached_aside: self.reaches_aside(&pass),
            first,
            pass,
            impact,
            lost: batch.lost.is_some(),
            revealed,
            preserve_index: false,
            environment_confirmed: false,
            force_withdrawal,
        })
    }
    /// An edit during the first listing: no key names a reader yet, but the
    /// hosts can be told. Anything else than new bytes starts them again, but
    /// not the first look at a directory or at a file as the store has it.
    fn first_edit(&self, pass: &Pass, look: bool) -> Option<Impact> {
        let rev = pass.revision();
        let moved = !pass.moved().is_empty() || !rev.touched().is_empty();
        if moved != look || !look && rev.changes().is_empty() {
            return None;
        }
        let invalidations = rev
            .changes()
            .iter()
            .map(|c| {
                (c.old_hash.is_some() && c.new_hash.is_some()).then_some(())?;
                let name = self.ledger.paths().require(c.path).ok()?;
                Some(InvalidatedPath {
                    path: str::from_utf8(name).ok()?.into(),
                    kind: squeal_wire::runner::Change::Change,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        invalidations
            .iter()
            .all(scan::incremental)
            .then_some(Impact {
                patches: false,
                affected: vec![],
                listing_readers: vec![],
                invalidations,
            })
    }
    // A withdrawn key can be republished unchanged, even without a numbered revision.
    pub(super) fn note_withdrawal(&mut self) -> io::Result<()> {
        self.withdrawals = self
            .withdrawals
            .checked_add(1)
            .ok_or_else(|| io::Error::other("withdrawal counter exhausted"))?;
        Ok(())
    }
    fn accept_pass(&mut self, batch: PendingPass) -> io::Result<()> {
        // Accepting even an empty revision advances ledger.epoch(), expiring
        // the published index. Keep the existing epoch and any intervening
        // withdrawal or reconcile request instead.
        if batch.preserve_index {
            return Ok(());
        }
        let rev = batch.pass.revision();
        let changed = batch.changed();
        if batch.withdraws(&self.ledger) {
            self.regrown = false;
            self.note_withdrawal()?;
        }
        self.bare |= batch.force_withdrawal;
        let index = self.inventory.index.as_ref();
        // Delay the decision on a writer until the report tells what the
        // executing process loaded. A listing, patch or other input still bars.
        let env: Vec<_> = rev
            .changes()
            .iter()
            .map(|c| c.path)
            .chain(rev.touched().iter().copied())
            .collect();
        // Even a touch may have crossed a package import. Wait for the
        // current run as for a byte change, then replace the entire host.
        let anew = index.is_some_and(|i| env.iter().any(|&p| i.starts_with(p)));
        let settings = !batch.lost
            && !batch.force_withdrawal
            && !env.is_empty()
            && batch.pass.redeclared().is_empty()
            && index.is_some_and(|i| env.iter().all(|&p| i.starts_with(p)));
        let numbered = rev.number().is_some();
        if numbered {
            self.note_edit(rev);
            self.scheduler.note_revision(self.now);
            self.note_gap_edit();
            self.note_remote_edit(rev);
            let changes = || rev.changes().iter().map(|c| c.path);
            self.changed.extend(changes());
            self.first.note_edit(changes());
            let first = self.ledger.head().is_none();
            self.earlier.note(first, changes());
            self.moves.note(changes());
        }
        self.bar_aside(batch.reached_aside);
        // A new reader isn't in impact. Remember even a move that a later
        // pass undoes, before or after learning handed the launch to outcomes.
        if !batch.pass.moved().is_empty() {
            for launch in self
                .flights
                .iter_mut()
                .filter_map(|f| f.launch.as_mut())
                .chain(self.outcomes.launches())
            {
                launch.moved(&self.ledger, batch.pass.moved());
            }
        }
        self.listing.accept(&mut self.ledger, batch.pass)?;
        if batch.revealed && !self.hosts.is_empty() {
            self.invalidate_hosts();
        }
        if numbered {
            // A previous listing refusal is not evidence about the new revision.
            self.remote.listing = None;
        }
        if self.held() {
            for f in self.flights.iter_mut() {
                f.bar_all = true;
            }
            self.state = State::Dirty;
            self.restart = true;
        }
        if let Some(impact) = batch.impact {
            let affected: HashSet<_> = impact
                .affected
                .iter()
                .filter_map(|file| self.inventory.id(&self.ledger, file))
                .collect();
            self.affected.extend(&affected);
            for f in &mut self.flights {
                for (&id, file) in f.tier.files.iter().zip(&f.files) {
                    if !affected.contains(&id) {
                        continue;
                    }
                    if settings
                        && !f.routed
                        && !impact.patches
                        && !impact.listing_readers.contains(file)
                        && self.inventory.index.as_ref().is_some_and(|i| {
                            i.projects
                                .get(&file.project)
                                .is_some_and(|k| env.iter().all(|p| k.optional.contains(p)))
                        })
                    {
                        f.env.entry(id).or_default().extend(&env);
                    } else {
                        f.barred.insert(id);
                    }
                }
            }
            if !impact.invalidations.is_empty() {
                // The next scan tells the hosts every edit since the last
                // complete one again, the newest kind of each path last.
                // Hearing one twice costs a host nothing; starting it again
                // costs a large repository a minute (032-548).
                self.invalidations.retain(|old| {
                    !impact
                        .invalidations
                        .iter()
                        .any(|new| new.path == old.path && new.kind == old.kind)
                });
                self.invalidations.extend(impact.invalidations);
            }
        } else if changed && !self.hosts.is_empty() {
            self.restart = true;
        }
        self.restart |= anew && !self.hosts.is_empty();
        if changed || self.held() {
            // A published dormant inventory is re-keyed on non-code changes.
            // The wake gate discards this scan before any real discovery.
            if !self.tentative_inventory() {
                self.interrupt_scan();
            }
            self.state = State::Dirty;
        } else if self.state == State::Fence {
            self.state = State::Key;
        } else if self.state == State::Ready {
            self.state = State::Dirty;
        }
        Ok(())
    }
}
