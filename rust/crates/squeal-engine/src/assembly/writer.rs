use super::*;
use crate::{
    install::lockfile,
    keying::{Head, Impact, Lazy},
    revision::FileStat,
};
use squeal_watch::Batch;
use std::time::Instant;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
mod first;

pub(super) struct PendingPass {
    pass: Pass,
    impact: Option<Impact>,
    /// What it reaches of the runs aside. None: nobody can tell.
    reached_aside: Option<Vec<TestFileRef>>,
    lost: bool,
    revealed: bool,
    /// Another branch is checked out, or what else a key has of `.git` moved.
    switched: Option<Head>,
    /// Some listings were looked at for the first time, and nothing else.
    first: bool,
    preserve_index: bool,
    pub(super) environment_confirmed: bool,
    pub(super) force_withdrawal: bool,
}

impl PendingPass {
    /// A commit or a checkout. No key holds it, but it makes the pass compare
    /// the content of every file.
    fn head_moved(&self, ledger: &Ledger) -> bool {
        ledger.head().map(|h| &h.head) != Some(&self.pass.revision().head().head)
    }

    fn changed(&self) -> bool {
        let rev = self.pass.revision();
        rev.number().is_some()
            || !rev.touched().is_empty()
            || (!self.pass.moved().is_empty() && !self.first)
            || self.lost
            || self.revealed
            || self.switched.is_some()
    }

    /// No listing, no lost event and nothing that only a new look explains.
    pub(super) fn only_files(&self) -> bool {
        self.pass.moved().is_empty() && !self.lost && !self.revealed && !self.force_withdrawal
    }
    pub(super) fn is_or_was_link(&self, listing: &Listing, id: PathId) -> bool {
        listing.is_or_was_link(&self.pass, id)
    }
    /// The tree is as the last look left it. A name that a run has read since,
    /// and that is not there, needs new keys but is no news of the tree.
    pub(super) fn found_nothing(&self, ledger: &Ledger) -> bool {
        let rev = self.pass.revision();
        !self.changed()
            && self.pass.moved().is_empty()
            && !self.force_withdrawal
            && ledger.head() == Some(rev.head())
            && (rev.updates().iter()).all(|u| {
                // A folder or a pipe has no record either, but it is there.
                u.record.as_ref() == ledger.record(u.path) && !self.pass.occupied(u.path)
            })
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
        } else if let Some(kept) = &self.kept {
            Write::Kept(self.inventory.index.as_ref().unwrap(), &kept.files)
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
    /// packages are compared with those that the keys were made with. The pass
    /// has compared the folders whose names the keys have, if they are known.
    pub fn unlisted_stand(&self) -> bool {
        let Some(batch) = &self.pass else {
            return false;
        };
        let mut linked = batch.pass.unseen().iter().any(|&id| self.is_lockfile(id));
        let seen: HashSet<_> = (batch.pass.revision().updates().iter())
            .map(|u| u.path)
            .collect();
        let mut rest = self.ledger.unverified().filter(|id| !seen.contains(id));
        let stand = rest.all(|id| {
            self.as_recorded(id).is_some_and(|hidden| {
                linked |= hidden;
                true
            })
        });
        let stand = stand && self.listed_before.is_some() && (!linked || self.installs_stand());
        self.stood.set(stand);
        stand
    }

    /// None: it is not as it was recorded, by its stat. True: it is there, but
    /// known as absent, since the listing does not find it.
    fn as_recorded(&self, id: PathId) -> Option<bool> {
        let name = self.ledger.paths().require(id).ok()?;
        let now = FileStat::on_disk(&self.reg.env.root().join(OsStr::from_bytes(name))).ok()?;
        let last = self.ledger.record(id).map(|r| r.stat);
        let hidden = last.is_none() && now.is_some() && self.is_lockfile(id);
        (hidden || now == last).then_some(hidden)
    }

    /// The same for each later look, until a listing verifies these files: a
    /// build can write one meanwhile, and the store still calls the results of
    /// its readers current (032-1442). `compare_installs` looks at the packages.
    fn unlisted_moved(&self, pass: &Pass) -> bool {
        if !self.stood.get() {
            return false; // Nothing in the store counts yet, or no longer.
        }
        let seen: HashSet<_> = (pass.revision().updates().iter()).map(|u| u.path).collect();
        let mut rest = self.ledger.unverified().filter(|id| !seen.contains(id));
        rest.any(|id| self.as_recorded(id).is_none())
    }

    fn is_lockfile(&self, id: PathId) -> bool {
        let name = self.ledger.paths().resolve(id);
        name.is_some_and(|n| str::from_utf8(n).is_ok_and(lockfile))
    }

    /// A subset is valid only for this exact revision, and only if the
    /// writer still sees the same shared-input stamp and verified lineage.
    pub fn pending_withdrawal(&self) -> Option<Vec<TestFileRef>> {
        self.pending_revocation().map(|(files, _)| files)
    }

    /// The writer must repeat any absence checks inside the transaction,
    /// also on a retry. The captured files belong only to this revision.
    pub fn pending_revocation(&self) -> Option<(Vec<TestFileRef>, impl Fn() -> bool + use<>)> {
        let mut missing = vec![];
        let files = self.subset(&mut missing)?;
        let root = self.listing.root().to_owned();
        let format = self.listing.format();
        Some((files, move || {
            missing.is_empty()
                || crate::revision::Disk::new(&root, format, || 0)
                    .is_ok_and(|d| missing.iter().all(|p| d.missing(p)))
        }))
    }

    /// `impact` includes the readers of each touch. Do not treat a seed,
    /// a directory in place of a file, or a replacement as an in-place write.
    fn same_bytes(&self, batch: &PendingPass, index: &Index) -> bool {
        let pass = &batch.pass;
        let stage = pass.revision();
        self.no_edit()
            && (batch.head_moved(&self.ledger)
                || batch.switched.is_some()
                || !stage.touched().is_empty() && self.listing.same_scope(pass))
            && stage.touched().iter().all(|id| !index.shared.contains(id))
            && stage.updates().iter().all(|u| {
                self.ledger
                    .record(u.path)
                    .zip(u.record.as_ref())
                    .is_some_and(|(old, new)| {
                        old.stat.inode != 0
                            && old.stat.inode == new.stat.inode
                            && old.hash == new.hash
                    })
            })
    }

    fn subset(&self, missing: &mut Vec<String>) -> Option<Vec<TestFileRef>> {
        let batch = self.pass.as_ref()?;
        let stage = batch.pass.revision();
        let index = self.inventory.index.as_ref()?;
        let impact = batch.impact.as_ref()?;
        if batch.first {
            return self.first_withdrawal(batch, index, impact, missing);
        }
        if !batch.environment_confirmed
            || !self.can_name_readers()
            || !self.hosts.iter().all(Host::healthy)
            || !index.fresh(&self.ledger)
            || self.tentative_inventory()
            || self.inventory.partial
            || self.restart
            || self.held()
            || batch.lost
            || batch.force_withdrawal
            || self.withdraw_next
            || self.ledger.head().is_none()
            // Then the same files must be there, each as what it was.
            || batch.head_moved(&self.ledger)
                && (!self.listing.same_members(&batch.pass)
                    || stage.changes().iter().any(|c| batch.pass.relinked(c.path)))
            || !stage.head().unmerged.as_ref().is_some_and(Vec::is_empty)
            || !batch.pass.moved().is_empty()
            || if stage.changes().is_empty() {
                !self.same_bytes(batch, index)
            } else {
                !stage.touched().is_empty()
            }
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
            if key.unproven_globs
                || (stage.number().is_none() && (!key.loose.is_empty() || key.outside.is_some()))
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
        if !matches!(index.installs_match(self.reg.env.root()), Ok(true))
            || !matches!(
                self.shared_stands(index, &batch.pass, |_, _| false),
                Ok(true)
            )
        {
            return None;
        }
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_unstable_by(|a, b| (&a.project, &a.path).cmp(&(&b.project, &b.path)));
        Some(files)
    }

    /// Copy alongside the pending inventory. Only use after committing that
    /// inventory, with the corresponding complete set of file_hashes rows.
    /// Kept keys rest on more names than the last inventory did.
    pub fn inventory_inputs(&self) -> io::Result<ExactInputs> {
        if self.publishing.is_none() && self.kept.is_none() {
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
            self.switched = None;
            self.publish(next)?;
            if !self.inventory.partial {
                self.before = None;
                self.listed_before = None;
                self.stood.set(false);
                self.compared.set(None);
                self.later.published(self.now);
            } else {
                self.later.gave_way();
            }
            self.listed.publish();
            self.note_results_that_stand();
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
        if self.kept.take().is_some() {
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
        // A comparison for a hook or a wait asks git at any time, and so does
        // the look before a result is saved.
        self.listing.set_known(self.may_know_files(at));
        let pass = self.observe_change(&batch, at);
        self.listing.set_known(false);
        let mut pass = match pass {
            Err(e) if self.looks_again(&e) => {
                // Its hints go into the next look. That is a whole one, unless
                // somebody wrote while this one read a few names: it changed
                // nothing, so the next one sees all that it would have.
                let few = crate::listing::repeats(&batch, &e);
                self.deferred = Some(Batch {
                    reconcile: !few,
                    ..batch
                });
                return Ok(());
            }
            pass => pass?,
        };
        self.check_install(full)?;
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
                || pass.switched.is_some()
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
    /// The look that judges a run.
    pub(super) fn full_pass(&mut self, at: i64) -> io::Result<PendingPass> {
        let (pause, seen) = (self.seldom.pause, self.seen());
        let batch = Batch {
            paths: vec![],
            lost: None,
            reconcile: true,
        };
        let pass = self.observe_change(&batch, at)?;
        if !pass.withdraws(&self.ledger) {
            self.seldom = Seldom::after(pause, (self.now, at), seen);
        }
        Ok(pass)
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
    // so only a complete JS inventory is eligible for this shortcut.
    fn observe_change(&mut self, batch: &Batch, at: i64) -> io::Result<PendingPass> {
        let mut check = self.observe(batch, at)?;
        if (check.pass.revision().number().is_some()
            || !check.pass.revision().touched().is_empty()
            || check.switched.is_some()
            || check.head_moved(&self.ledger))
            && self.can_name_readers()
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
        let seen = self.observe_files(batch, at);
        match &seen {
            // It is only due again. Git can be silent for longer (032-1321).
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && self.looks_again(e) => (),
            Err(e) if self.overdue(e) => (),
            Err(_) => self.look_failed = true,
            // One with news counts when it is taken in.
            Ok(pass) => self.look_failed &= self.pass_moved(pass),
        }
        seen
    }
    fn observe_files(&mut self, batch: &Batch, at: i64) -> io::Result<PendingPass> {
        self.seldom = Default::default();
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
        self.free_folders();
        let start = Instant::now();
        let pass =
            self.listing
                .stage_attached(&mut self.ledger, &mut self.watch, batch, self.now, at);
        self.looks.took = start.elapsed();
        if pass.is_err() {
            self.rustles.lost_ms += self.looks.took.as_millis() as u64;
        }
        let mut pass = self.looked(pass)?;
        self.note_moves(&mut pass);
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
        // Its folder is not watched, and its commit can be the same. The keys
        // that follow say this one, so a pass until then has no news.
        let index = self.inventory.index.as_ref();
        let switched = index.and_then(|i| i.switched(self.reg.env.root()));
        let switched = switched.filter(|head| self.switched.as_ref() != Some(head));
        if let (Some(now), Some(impact), Some(index)) = (&switched, &mut impact, index) {
            let readers = index.head_readers(&self.ledger, now)?;
            let new = readers.into_iter().filter(|f| !impact.affected.contains(f));
            let new: Vec<_> = new.collect();
            impact.affected.extend(new);
        }
        // A prepared guest need not have an opaque member. When an exact
        // input first reaches it, even a seed (no revision) needs a new tree.
        let revealed = self.remote.handle.is_some() && self.listing.revealed(&pass);
        if revealed {
            impact = None;
        }
        // The list and the walks of this scan hold: it goes on to its keys.
        // So does the look that closes it, for names that it foresaw.
        let first = matches!(self.state, State::Fence | State::Key)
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
        let appeared = self.absent_input_appeared(&pass)?;
        let force_withdrawal = pass.unseen().iter().any(unproven)
            || appeared
            || self.listed_moved()
            || self.unlisted_moved(&pass);
        Ok(PendingPass {
            reached_aside: self.reaches_aside(&pass),
            first: first && !appeared,
            pass,
            impact,
            lost: batch.lost.is_some(),
            revealed,
            switched,
            preserve_index: false,
            environment_confirmed: false,
            force_withdrawal,
        })
    }
    /// An edit during the first listing: no key names a reader yet, but the
    /// hosts can be told. Anything else than new bytes starts them again, but
    /// not the first look at a directory or at a file as the store has it. A
    /// file that was written as it was does so once: the configuration can
    /// write it at each load, and that had no end (032-1366).
    fn first_edit(&mut self, pass: &Pass, look: bool) -> Option<Impact> {
        let rev = pass.revision();
        let touched = if look { &[][..] } else { rev.touched() };
        let known = self.looks.rewritten.len();
        self.looks.rewritten.extend(touched);
        if self.looks.rewritten.len() > known {
            return None;
        }
        if !look && (!pass.moved().is_empty() || rev.changes().is_empty() && touched.is_empty()) {
            return None;
        }
        let edited = |c: &crate::revision::Change| {
            (c.old_hash.is_some() && c.new_hash.is_some()).then_some(c.path)
        };
        let invalidations = (rev.changes().iter().map(edited))
            .chain(touched.iter().copied().map(Some))
            .map(|id| {
                let name = self.ledger.paths().require(id?).ok()?;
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
        self.gate.changed = false;
        if batch.preserve_index {
            return Ok(());
        }
        let rev = batch.pass.revision();
        let changed = batch.changed();
        if changed || batch.force_withdrawal {
            self.note_news();
        }
        if batch.switched.is_some() {
            self.switched.clone_from(&batch.switched);
        }
        if batch.withdraws(&self.ledger) {
            self.regrown = false;
            self.note_withdrawal()?;
        }
        if batch.force_withdrawal {
            self.listed_before = None; // No stored key is left to compare.
            self.stood.set(false);
        }
        // A first look can leave keys behind. Keep checking published absences.
        self.bare |= batch.force_withdrawal && !batch.first;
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
        let named = !batch.lost
            && !batch.force_withdrawal
            && !env.is_empty()
            && batch.pass.redeclared().is_empty();
        // A byte-only rewrite can share the batch of a created output. A
        // presence change is safe to defer only for createdByRun itself.
        let redeclared = !batch.pass.redeclared().is_empty();
        let mut came = HashSet::new();
        if !self.flights.is_empty() {
            for change in rev.changes() {
                if change.old_hash.is_none() || change.new_hash.is_none() {
                    came.insert(change.path);
                }
            }
        }
        let presence = if named { came.clone() } else { HashSet::new() };
        let settings = named && index.is_some_and(|i| env.iter().all(|&p| i.starts_with(p)));
        let numbered = rev.number().is_some();
        if numbered {
            self.note_edit(rev);
            let (after, repaired) = (!self.of_setup(rev), self.repaired(rev));
            self.scheduler.note_changes(self.now, after, repaired);
            self.note_gap_edit();
            self.note_remote_edit(rev);
            let changes = || rev.changes().iter().map(|c| c.path);
            self.changed.extend(changes());
            self.first.note_edit(changes());
            for path in changes() {
                self.first.note_readers(&self.scheduler, path);
            }
            let first = self.ledger.head().is_none();
            self.earlier.note(first, changes());
            self.moves.note(changes());
        }
        self.bar_aside(batch.reached_aside);
        let folders = batch.pass.moved().to_vec();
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
        self.name_shut_folders();
        self.look_failed = false;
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
            let mut affected: HashSet<_> = impact
                .affected
                .iter()
                .filter_map(|file| self.inventory.id(&self.ledger, file))
                .collect();
            let moves = (!anew && !impact.patches && !batch.lost && !batch.force_withdrawal)
                .then(|| Moves::of(&self.ledger, &self.listing, &env, &came, &folders))
                .flatten()
                .filter(|_| !redeclared);
            let mut by_run = HashSet::new();
            for f in &mut self.flights {
                for (&id, file) in f.tier.files.iter().zip(&f.files) {
                    if !affected.contains(&id) {
                        continue;
                    }
                    let files_only = !impact.patches && !impact.listing_readers.contains(file);
                    // A declared output is checked when the run ends. Its own
                    // creation or replacement must not cut or bar the run first.
                    if named
                        && !anew
                        && files_only
                        && self
                            .inventory
                            .index
                            .as_ref()
                            .and_then(|i| i.get(&self.ledger, file))
                            .is_some_and(|k| {
                                env.iter().any(|p| k.created.contains(p))
                                    && env.iter().all(|p| {
                                        k.created.contains(p)
                                            || (k.excluded.contains(p) && !presence.contains(p))
                                    })
                            })
                    {
                        affected.remove(&id);
                        continue;
                    }
                    if settings
                        && !f.routed
                        && files_only
                        && self.inventory.index.as_ref().is_some_and(|i| {
                            i.projects
                                .get(&file.project)
                                .is_some_and(|k| env.iter().all(|p| k.optional.contains(p)))
                        })
                    {
                        f.env.entry(id).or_default().extend(&env);
                    } else if f.unsent.is_none()
                        && let (Some(moves), Some(index)) = (&moves, &self.inventory.index)
                        && moves.by_run(&self.ledger, &self.listing, &self.keying, index, file)
                    {
                        f.by_run.insert(id);
                        by_run.insert(id);
                    } else {
                        f.barred.insert(id);
                    }
                }
            }
            let barred = |id: &FileId| self.flights.iter().any(|f| f.barred.contains(id));
            affected.retain(|id| !by_run.contains(id) || barred(id));
            self.affected.extend(affected);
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
