//! Watch updates take effect at stage, not writer ack. A discarded comparison
//! can change the subscription, so never infer it from accepted listing rules.
use super::*;
use std::path::PathBuf;

pub(super) struct Synced {
    registration: Arc<()>,
    owner: Arc<()>,
    excluded: BTreeSet<PathBuf>,
    links: BTreeMap<PathId, u64>,
    folders: BTreeSet<PathId>,
    listed: BTreeSet<PathId>,
}

/// What a look leaves behind, also one that failed.
#[derive(Default)]
pub(super) struct Around {
    pub synced: Option<Synced>,
    /// What the watch told it of the worktree itself.
    pub top: Option<Entries>,
}

/// The next look starts anew, and knows nothing of what came and went.
pub(super) fn failed(watch: &mut Watch) {
    watch.request_reconcile();
    watch.lose_entries();
}

/// 032-1385. Somebody wrote while a look read the few names of its hints. It has
/// changed neither the ledger nor the rules of the watch, so a look for the same
/// hints and the newer ones finds all that a whole one would find because of
/// them. Whoever asked for it has to keep the hints.
pub(crate) fn repeats(hints: &Hints, e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock && !hints.reconcile && hints.lost.is_none()
}

/// So many ignored folders may come in hidden ones before the watch is told.
const MORE: usize = 64;

impl Synced {
    /// 032-1394. Ignored folders come and go in a folder that moves all the time.
    /// To tell the watch of each would end it each time. It may tell too much
    /// without that, and never too little: git lists nothing in what it leaves out.
    fn excludes(
        &self,
        listing: &Listing,
        ledger: &Ledger,
        now: &BTreeSet<PathBuf>,
        members: &[PathId],
    ) -> bool {
        let hidden = |dir: &&PathBuf| listing.is_hidden_in(ledger, dir);
        let listed = |dirs: &[&PathBuf]| {
            let mut names = members.iter().filter_map(|&id| ledger.paths().resolve(id));
            !dirs.is_empty() && names.any(|name| dirs.iter().any(|dir| path(name).starts_with(dir)))
        };
        let left: Vec<_> = self.excluded.difference(now).collect();
        self.excluded == *now
            || now.difference(&self.excluded).take(MORE + 1).count() <= MORE
                && now.difference(&self.excluded).all(|dir| hidden(&dir))
                && left.iter().all(hidden)
                && !listed(&left)
    }
    pub(super) fn new(
        listing: &Listing,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        rules: &Rules,
        listed: BTreeSet<PathId>,
    ) -> Self {
        Self {
            registration: listing.registration.clone(),
            owner: ledger.owner().clone(),
            excluded: excluded.clone(),
            links: rules.links.clone(),
            folders: rules.folders.clone(),
            listed,
        }
    }
    pub(super) fn matches(
        &self,
        listing: &Listing,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        members: &[PathId],
        rules: &Rules,
        listed: &BTreeSet<PathId>,
    ) -> bool {
        // Changing extras always replaces registration, even on a revert.
        Arc::ptr_eq(&self.registration, &listing.registration)
            && Arc::ptr_eq(&self.owner, ledger.owner())
            && self.excludes(listing, ledger, excluded, members)
            && self.links == rules.links
            && self.folders == rules.folders
            && self.listed == *listed
    }
}

impl Listing {
    /// Install new exact names *before* the full keying pass. It then
    /// closes the watch gap too. This is not a prediction of the rules:
    /// observe still checks the actual exclusions, folders, links and loss
    /// and requests another full pass on a replacement during the look.
    pub(crate) fn watch_extras(&mut self, ledger: &Ledger, watch: &mut Watch) -> io::Result<()> {
        let Some(old) = &self.synced else {
            return Ok(());
        };
        if !self.full
            || watch.needs_rearm()
            || Arc::ptr_eq(&old.registration, &self.registration)
            || !Arc::ptr_eq(&old.owner, ledger.owner())
            // Reopening an old hard link needs the inode from the new pass.
            || !old.links.is_empty()
            || !self.rules.links.is_empty()
            || old.folders != self.rules.folders
        {
            return Ok(());
        }
        let listed = self.listed(&self.views);
        let spec = self.spec(ledger, &old.excluded, &self.rules, &listed)?;
        let mut synced = self.synced.take().unwrap();
        let done = watch.update_for_run(spec);
        done.inspect_err(|_| failed(watch))?;
        synced.registration = self.registration.clone();
        synced.listed = listed;
        self.synced = Some(synced);
        Ok(())
    }

    /// WorktreeEngine owns the same private Watch throughout this registration.
    /// Public stage callers may supply a different watch, so always update there.
    pub(crate) fn stage_attached(
        &mut self,
        ledger: &mut Ledger,
        watch: &mut Watch,
        hints: &Hints,
        now: u64,
        created_at: i64,
    ) -> io::Result<Pass> {
        let synced = self.synced.take();
        let told = !hints.paths.is_empty() && !self.ignores_all(hints);
        self.doubts_files |= told || hints.lost.is_some();
        self.names = None;
        self.knows_files &= !self.doubts_files && watch.is_quiet();
        // Also if this look asks git: it counts from now on.
        self.doubts_files |= watch.take_unnamed();
        let asked = self.git_looks.get();
        let mut around = Around { synced, top: None };
        let pass = self.observe(ledger, watch, hints, now, created_at, &mut around);
        let Around { synced, top: told } = around;
        self.knows_files = false;
        let mut pass = match pass {
            Ok(pass) => pass,
            Err(e) => {
                self.doubts_files = true;
                if !repeats(hints, &e) {
                    watch.request_reconcile();
                }
                // Somebody wrote, and nothing was taken over: what came and went in
                // the worktree itself is news for the next look. Else each look that
                // failed would end the runs that list it, and the lists (032-1385).
                let still = e.kind() == io::ErrorKind::WouldBlock && !watch.needs_rearm();
                match told.filter(|_| still) {
                    Some(told) => watch.return_entries(told),
                    None if still => (),
                    None => watch.lose_entries(),
                }
                return Err(e);
            }
        };
        if self.git_looks.get() != asked {
            self.asked = Some((now, created_at));
            // Git said something else, and that may never be accepted.
            let same = |(a, b): (&Arc<_>, &Arc<_>)| Arc::ptr_eq(a, b);
            self.doubts_files |= !self.membership.iter().zip(&pass.membership).any(same);
        }
        // Leave no proof on any error, including a failed update.
        self.synced = synced;
        self.names = Some(pass.names.clone());
        // No write rests on it, and a run is judged by the last look.
        if let Some(top) = pass.top.take() {
            self.top = top;
        }
        Ok(pass)
    }

    /// Git would say no more of these names than it did for the last look: they are
    /// in folders that it ignores (032-1401). It calls no folder so in which it
    /// tracks a file. One that came back as a file can be one that it lists.
    pub(crate) fn ignores_all(&self, hints: &Hints) -> bool {
        let Some(names) = &self.names else {
            return false;
        };
        let ignored = |name: &PathBuf| {
            let rules = (name.file_name()).is_some_and(|n| n == ".git" || n == ".gitignore");
            let dir = names.ignored_as(name).filter(|_| !rules);
            let now = dir.map(|dir| self.repo.root.join(dir).symlink_metadata());
            now.is_some_and(|now| now.is_ok_and(|now| now.is_dir()))
        };
        hints.paths.iter().all(ignored)
    }

    /// Initial registration. The first drain closes the gap after reading exclusions.
    pub fn watch_spec(&self, ledger: &Ledger) -> io::Result<WatchSpec> {
        let status = Status::read(&self.repo.tree()?)?;
        let listed = self.listed(&self.views);
        self.spec(ledger, &status.excluded, &self.rules, &listed)
    }

    /// The exact inputs that are a listed folder in `views`, by their name or in a
    /// followed tree. Of the others only that they are there is an input: a test that
    /// saw a folder before it was made (032-1385).
    pub(super) fn listed(&self, views: &views::Views) -> BTreeSet<PathId> {
        let extras = self.extras.iter().flatten().copied();
        extras.filter(|id| views.contains_key(&Some(*id))).collect()
    }

    pub(super) fn spec(
        &self,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        rules: &Rules,
        listed: &BTreeSet<PathId>,
    ) -> io::Result<WatchSpec> {
        let mut spec = WatchSpec {
            excluded: excluded.clone(),
            ..WatchSpec::default()
        };
        for &id in self.extras.iter().flatten().chain(&rules.folders) {
            spec.extra_files
                .insert(path(ledger.paths().require(id)?).to_owned());
        }
        for &id in listed.iter().chain(&rules.folders) {
            spec.listed
                .insert(path(ledger.paths().require(id)?).to_owned());
        }
        for (&id, &inode) in &rules.links {
            spec.hard_links
                .insert(path(ledger.paths().require(id)?).to_owned(), inode);
        }
        Ok(spec)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod rounds;
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    #[test]
    fn rearm_even_when_the_loss_was_drained_before_comparison() -> io::Result<()> {
        let tmp = std::env::temp_dir().join(format!("squeal-rearm-{}", std::process::id()));
        fs::create_dir(&tmp)?;
        let root = tmp.join("root");
        let moved = tmp.join("moved");
        assert!(
            Command::new("/usr/bin/git")
                .args(["init", "-q"])
                .arg(&root)
                .status()?
                .success()
        );
        fs::write(root.join("file"), b"initial")?;
        let env = WorktreeEnv::new(
            root.clone(),
            tmp.clone(),
            tmp.clone(),
            "/usr/bin/git".into(),
            None,
            [("GIT_NO_REPLACE_OBJECTS".into(), "1".into())].into(),
        )?;
        let mut ledger = Ledger::default();
        let mut listing = Listing::new(&env, Duration::from_secs(5))?;
        let mut watch = Watch::start(&root, listing.watch_spec(&ledger)?, 0)?;
        let full = watch.drain(0).unwrap();
        let initial = listing.stage_attached(&mut ledger, &mut watch, &full, 0, 0)?;
        listing.accept(&mut ledger, initial)?;
        let added = ledger.intern(b"new")?;
        listing.set_extras(&[added]);
        listing.watch_extras(&ledger, &mut watch)?;
        let first = watch.drain(0).unwrap();
        assert!(first.reconcile);
        fs::write(root.join("new"), "before")?;
        let pass = listing.stage_attached(&mut ledger, &mut watch, &first, 0, 0)?;
        // A subsequent edit before ack still has a watch. It neither needs
        // nor gets another full look just for the subscription change.
        fs::write(root.join("new"), "after")?;
        listing.accept(&mut ledger, pass)?;
        assert!(ledger.record(added).is_some());
        assert!(watch.drain(0).is_none());
        let edits = watch.drain(100).unwrap();
        assert!(!edits.reconcile && edits.paths.contains(&PathBuf::from("new")));
        let edit = listing.stage_attached(&mut ledger, &mut watch, &edits, 100, 1)?;
        assert_eq!(edit.revision().changes().len(), 1);
        listing.accept(&mut ledger, edit)?;
        // A new exclusion discovered during the look still replaces the watch.
        listing.set_extras(&[added, ledger.intern(b"extra")?]);
        listing.watch_extras(&ledger, &mut watch)?;
        assert!(watch.drain(100).unwrap().reconcile);
        fs::write(root.join(".gitignore"), "file\n")?;
        drop(listing.stage_attached(&mut ledger, &mut watch, &full, 100, 1)?);
        assert!(watch.drain(100).unwrap().reconcile);
        fs::remove_file(root.join(".gitignore"))?;
        fs::rename(&root, &moved)?;
        assert!(watch.drain(101).unwrap().lost.is_some());
        assert!(watch.needs_rearm());
        let other = ledger.intern(b"other")?;
        listing.set_extras(&[added, other]);
        listing.watch_extras(&ledger, &mut watch)?;
        assert!(watch.needs_rearm());
        assert!(watch.update(WatchSpec::default()).is_err());
        assert!(watch.needs_rearm());
        fs::rename(&moved, &root)?;
        assert!(full.lost.is_none());
        let check = listing.stage_attached(&mut ledger, &mut watch, &full, 102, 2)?;
        assert!(!watch.needs_rearm());
        assert!(watch.drain(102).unwrap().reconcile);
        drop(check);
        // A dropped comparison changed the actual subscription. Restoring
        // the accepted policy must update it again before the next drain.
        fs::write(root.join(".gitignore"), "file\n")?;
        drop(listing.stage_attached(&mut ledger, &mut watch, &full, 103, 3)?);
        assert!(watch.drain(103).unwrap().reconcile);
        fs::remove_file(root.join(".gitignore"))?;
        drop(listing.stage_attached(&mut ledger, &mut watch, &full, 104, 4)?);
        assert!(watch.drain(104).unwrap().reconcile);
        fs::write(root.join("file"), b"fresh")?;
        let _ = watch.drain(105);
        assert!(
            watch
                .drain(210)
                .unwrap()
                .paths
                .contains(&PathBuf::from("file"))
        );
        fs::remove_dir_all(tmp)
    }
}
