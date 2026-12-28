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
}

/// The next look starts anew, and knows nothing of what came and went.
pub(super) fn failed(watch: &mut Watch, why: &io::Error) {
    crate::trace::note(format!("LOOK failed: {:?} {why}", why.kind()));
    watch.request_reconcile();
    watch.lose_entries();
}

impl Synced {
    pub(super) fn unlike(&self, listing: &Listing, ledger: &Ledger, excluded: &BTreeSet<PathBuf>, rules: &Rules) -> String {
        let new: Vec<_> = self.excluded.symmetric_difference(excluded).take(5).collect();
        format!("extras {} owner {} excluded {new:?} links {} folders {:?}", !Arc::ptr_eq(&self.registration, &listing.registration), !Arc::ptr_eq(&self.owner, ledger.owner()), self.links != rules.links, self.folders.symmetric_difference(&rules.folders).take(5).filter_map(|id| ledger.paths().require(*id).ok()).collect::<Vec<_>>())
    }
    pub(super) fn new(
        listing: &Listing,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        rules: &Rules,
    ) -> Self {
        Self {
            registration: listing.registration.clone(),
            owner: ledger.owner().clone(),
            excluded: excluded.clone(),
            links: rules.links.clone(),
            folders: rules.folders.clone(),
        }
    }
    pub(super) fn matches(
        &self,
        listing: &Listing,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        rules: &Rules,
    ) -> bool {
        // Changing extras always replaces registration, even on a revert.
        Arc::ptr_eq(&self.registration, &listing.registration)
            && Arc::ptr_eq(&self.owner, ledger.owner())
            && self.excluded == *excluded
            && self.links == rules.links
            && self.folders == rules.folders
    }
}

impl Listing {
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
        let mut synced = self.synced.take();
        self.names = None;
        let mut pass = self
            .observe(ledger, watch, hints, now, created_at, &mut synced)
            .inspect_err(|e| failed(watch, e))?;
        // Leave no proof on any error, including a failed update.
        self.synced = synced;
        self.names = Some(pass.names.clone());
        // No write rests on it, and a run is judged by the last look.
        if let Some(top) = pass.top.take() {
            self.top = top;
        }
        Ok(pass)
    }

    /// Initial registration. The first drain closes the gap after reading exclusions.
    pub fn watch_spec(&self, ledger: &Ledger) -> io::Result<WatchSpec> {
        let status = Status::read(&self.repo.tree()?)?;
        self.spec(ledger, &status.excluded, &self.rules)
    }

    pub(super) fn spec(
        &self,
        ledger: &Ledger,
        excluded: &BTreeSet<PathBuf>,
        rules: &Rules,
    ) -> io::Result<WatchSpec> {
        let mut spec = WatchSpec {
            excluded: excluded.clone(),
            ..WatchSpec::default()
        };
        for &id in self.extras.iter().flatten().chain(&rules.folders) {
            spec.extra_files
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
        fs::rename(&root, &moved)?;
        assert!(watch.drain(1).unwrap().lost.is_some());
        assert!(watch.needs_rearm());
        assert!(watch.update(WatchSpec::default()).is_err());
        assert!(watch.needs_rearm());
        fs::rename(&moved, &root)?;
        assert!(full.lost.is_none());
        let check = listing.stage_attached(&mut ledger, &mut watch, &full, 2, 2)?;
        assert!(!watch.needs_rearm());
        assert!(watch.drain(2).unwrap().reconcile);
        drop(check);
        // A dropped comparison changed the actual subscription. Restoring
        // the accepted policy must update it again before the next drain.
        fs::write(root.join(".gitignore"), "file\n")?;
        drop(listing.stage_attached(&mut ledger, &mut watch, &full, 3, 3)?);
        assert!(watch.drain(3).unwrap().reconcile);
        fs::remove_file(root.join(".gitignore"))?;
        drop(listing.stage_attached(&mut ledger, &mut watch, &full, 4, 4)?);
        assert!(watch.drain(4).unwrap().reconcile);
        fs::write(root.join("file"), b"fresh")?;
        let _ = watch.drain(5);
        assert!(
            watch
                .drain(110)
                .unwrap()
                .paths
                .contains(&PathBuf::from("file"))
        );
        fs::remove_dir_all(tmp)
    }
}
