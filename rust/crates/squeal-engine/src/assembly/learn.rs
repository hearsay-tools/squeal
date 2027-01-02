//! Validate local ownership before merging observations into the next selection.
mod beyond;
use super::*;
use crate::{keying::Growth, listing::Scratch};
use squeal_keys::files::{GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_ENTRY_PATH, GIT_HEAD_PATH};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// A file whose published key stands.
pub struct Stands {
    pub file: TestFileRef,
    /// Its new inputs. Each is a file that is nowhere here.
    pub names: Vec<PathId>,
}

/// `Write::Kept`, and what it rests on.
pub(super) struct Kept {
    pub files: Vec<Stands>,
    names: BTreeSet<Vec<u8>>,
    /// The watch told of an edit since.
    pub edited: Arc<AtomicBool>,
}

/// The row as evidence of inputs: without the paths that are the run's own,
/// but with what must stay absent for them (`Own::input`).
fn without(row: &Value, scratch: &Scratch) -> Value {
    let own = TestFileRef::from_json(&row["testFile"]).and_then(|f| scratch.files.get(&f));
    let (Some(own), Some(fields)) = (own, row.as_object()) else {
        return row.clone();
    };
    let kept = |v: &&Value| !v.as_str().is_some_and(|p| own.contains_key(p));
    let inputs: BTreeSet<_> = own
        .values()
        .filter_map(|own| own.input.as_deref())
        .collect();
    let fields = fields.iter().map(|(name, v)| {
        let v = match v.as_array() {
            Some(paths) => {
                let mut paths: Vec<_> = paths.iter().filter(kept).cloned().collect();
                if name == "paths" {
                    paths.extend(inputs.iter().map(|&p| Value::from(p)));
                }
                Value::from(paths)
            }
            None => v.clone(),
        };
        (name, v)
    });
    Value::Object(fields.collect())
}

/// Whoever looked into `.git` has what `HEAD` says as an input, and what else of
/// it was read and a key can hold. No list has the names in there.
fn with_head(row: &mut Value) {
    let Some(mut fields) = row
        .as_object()
        .filter(|_| row.get("gitLook").is_some())
        .cloned()
    else {
        return;
    };
    let mut set = |field: &str, change: &dyn Fn(&mut Vec<Value>)| {
        if let Some(mut paths) = row[field].as_array().cloned() {
            change(&mut paths);
            fields.insert(field, paths);
        }
    };
    set("paths", &|paths| {
        paths.push(GIT_HEAD_PATH.into());
        for (field, path) in [("configs", GIT_CONFIG_PATH), ("commits", GIT_COMMIT_PATH)] {
            if row["gitLook"].get(field).is_some() {
                paths.push(path.into());
            }
        }
    });
    set("directories", &|dirs| {
        dirs.retain(|dir| *dir != GIT_ENTRY_PATH)
    });
    *row = Value::Object(fields);
}

/// The files that the run of this one read, and if it loaded them. Nothing else:
/// no directory.
fn files_read(row: &Value) -> Option<Vec<(&str, bool)>> {
    let list = |field: &str| match row.get(field) {
        None => Some(&[][..]),
        Some(v) => v.as_array().map(Vec::as_slice),
    };
    let others = ["directories", "recursive"];
    if !others.iter().all(|f| list(f).is_some_and(<[_]>::is_empty)) {
        return None;
    }
    let mut paths = vec![];
    for field in ["paths", "modules", "direct", "rewritten"] {
        for path in list(field)? {
            paths.push((path.as_str()?, matches!(field, "modules" | "direct")));
        }
    }
    Some(paths)
}

/// Do links of the project lead to one of these modules from outside it? As the
/// links are now: one that comes later is an edit, and its keys ask again.
fn led(listing: &Listing) -> impl Fn(&Ledger, &[String]) -> bool + '_ {
    let leads = std::cell::OnceCell::new();
    move |ledger, loaded| {
        let leads = leads.get_or_init(|| listing.leads(ledger));
        leads.why(loaded).is_some()
    }
}

impl WorktreeEngine {
    /// The published keys have all that these runs read: their walks name it, or
    /// it was recorded before. A new listing would make the same keys (032-602).
    /// The record can still grow, by names that only the walk had: the stable
    /// release leaves those out (032-1031). Ask before the merge.
    fn walked(&self, part: usize, learned: &Value) -> bool {
        let led = led(&self.listing);
        let walked = |row: &Value| {
            let file = TestFileRef::from_json(&row["testFile"])?;
            let walk = self.cache.get(&part)?.walk(&file)?;
            // Without its graph the walk is not complete: the run can add to it.
            walk.imports.as_ref()?;
            let read = files_read(row)?;
            // One from outside the worktree can cost it its result (032-880).
            let outside = row["outside"].as_array().into_iter().flatten();
            let outside: Option<Vec<_>> = outside.map(|p| Some(p.as_str()?.into())).collect();
            if outside.is_none_or(|new| !new.is_empty() && led(&self.ledger, &new)) {
                return None;
            }
            (read.iter())
                .all(|&(p, loaded)| {
                    crate::keying::walks(walk, p)
                        || self.keying.recorded(&self.ledger, &file, p, loaded)
                })
                .then_some(())
        };
        self.settled_inventory()
            && learned.get("environmentObserved").is_none()
            && (learned["observed"].as_array())
                .is_some_and(|rows| rows.iter().all(|row| walked(row).is_some()))
    }

    /// Capture additions to `observed.<project>` even when no run report is pending.
    pub fn inventory_expansions(&self) -> io::Result<Vec<(TestFileRef, Vec<String>)>> {
        if self.publishing.is_none() {
            return Err(io::Error::other("no pending inventory"));
        }
        self.keying.listing_delta(&self.ledger)
    }

    /// The store knows no other worktree. Before the first step.
    pub fn alone(&mut self) {
        self.keying.alone(&self.ledger);
    }

    /// Merge a committed observation snapshot between writes, including during a run.
    /// Retry WouldBlock after ack. Returns true when growth fences admission and
    /// requires new keys. Other projects are retained for future selections.
    pub fn merge_shared(
        &mut self,
        observed: Option<&Value>,
        globs: &[GlobListings],
    ) -> io::Result<bool> {
        let growth = self.merge(observed, globs)?;
        self.grow(growth)
    }

    /// All of `news` came to the store since the last call, one report after the
    /// other, and it took the keys of `withdrawn` from this worktree. True if
    /// there is more to do. `listed`: a listing may follow in any case.
    pub fn take_news(
        &mut self,
        news: &[(Option<&Value>, &[GlobListings])],
        withdrawn: Option<&[TestFileRef]>,
        listed: bool,
    ) -> io::Result<bool> {
        let mut changed = false;
        // Keys were taken, but not which: `restore_keys` then lists.
        let named = withdrawn.is_none_or(|files| !files.is_empty());
        if !listed && named && self.keeps_keys() {
            // The index stays the published one meanwhile, so each report is
            // merged as it would be after the one before.
            let grown = news.iter().map(|(o, g)| self.merge(*o, g));
            let grown = grown.collect::<io::Result<Vec<_>>>()?;
            if self.keep_keys(&grown, withdrawn.unwrap_or_default())? {
                return Ok(self.kept.is_some());
            }
            for growth in grown {
                changed |= self.grow(growth)?;
            }
        } else {
            for (observed, globs) in news {
                changed |= self.merge_shared(*observed, globs)?;
            }
        }
        // Both roots can independently learn the same paths. An unchanged
        // in-memory union does not restore withdrawn durable keys.
        if let Some(files) = withdrawn {
            self.restore_keys(files, changed)?;
        }
        Ok(changed)
    }

    /// The published keys are those of now, and nothing is under way for new ones.
    /// After a checkout that nobody has seen yet they are not (032-1021).
    fn keeps_keys(&self) -> bool {
        self.pending().is_none()
            && self.settled_inventory()
            && self.can_grow_files()
            && self.grown.is_empty()
            && !self.inventory.partial
            && self.missing_install().is_none()
            && (self.inventory.index.as_ref())
                .is_some_and(|i| i.switched(self.listing.root()).is_none())
            && (self.config.loaded.policy.get("observe"))
                .is_some_and(|o| o["runtimeInputs"] == Value::Bool(true))
    }

    /// Without a listing, a plan or a key step, if every new name is a file that
    /// is nowhere here (032-1220). The store then only has to hold the keys again.
    fn keep_keys(&mut self, news: &[Growth], withdrawn: &[TestFileRef]) -> io::Result<bool> {
        if news.iter().any(|g| g.shared || g.other) {
            return Ok(false);
        }
        let index = self.inventory.index.as_mut().unwrap();
        let names = news.iter().flat_map(|g| g.names.iter().cloned()).collect();
        let (ledger, listing, watch) = (&mut self.ledger, &mut self.listing, &mut self.watch);
        let Some(found) = (self.keying).nowhere(ledger, listing, watch, index, &names)? else {
            return Ok(false);
        };
        (self.keying).hold(ledger, listing, watch, index, &found)?;
        let names = found.iter().flat_map(|(_, names)| names);
        let names = names.map(|&id| self.ledger.paths().require(id).map(<[u8]>::to_vec));
        let names = names.collect::<io::Result<_>>()?;
        let mut files = BTreeMap::<_, Vec<_>>::new();
        for (id, new) in found {
            if let Some(id) = self.inventory.listed(&id) {
                files.entry(id).or_default().extend(new);
            }
        }
        for file in withdrawn {
            if let Some(id) = self.inventory.id(&self.ledger, file) {
                files.entry(id).or_default();
            }
        }
        // One that the store never had a key of was not taken now, but its list
        // grows as well.
        let index = self.inventory.index.as_ref().unwrap();
        let files = files.into_iter().map(|(id, names)| Stands {
            file: self.inventory.file(&self.ledger, id),
            names,
        });
        let mut files: Vec<_> = files
            .filter(|s| {
                let key = index.get(&self.ledger, &s.file);
                key.is_some_and(|key| !s.names.is_empty() || self.keyed(&s.file, key))
            })
            .collect();
        files.sort_unstable_by(|Stands { file: a, .. }, Stands { file: b, .. }| {
            (&a.project, &a.path).cmp(&(&b.project, &b.path))
        });
        if !files.is_empty() {
            self.kept = Some(Kept {
                files,
                names,
                edited: Arc::default(),
            });
            self.submit()?;
        }
        Ok(true)
    }

    /// For the writer to ask inside the transaction, also on a retry: are the
    /// names of `Write::Kept` still nowhere, and does no edit wait for the end
    /// of this write? It would take the keys again at once. And does `.git` say
    /// what it said when the keys were made? No event tells of a checkout
    /// (032-1021).
    pub fn kept_stands(&self) -> impl Fn() -> bool + use<> {
        let kept = self.kept.as_ref();
        let kept = kept.map(|k| (k.names.clone(), k.edited.clone()));
        let (root, format) = (self.listing.root().to_owned(), self.listing.format());
        let index = self.inventory.index.as_ref();
        let same_git = index.map(|i| i.same_git(&root));
        move || {
            let edited = (kept.iter()).any(|(_, edited)| edited.load(Ordering::Acquire));
            if edited || same_git.as_ref().is_some_and(|same| !same()) {
                return false;
            }
            let disk = crate::revision::Disk::new(&root, format, || 0);
            disk.is_ok_and(|d| {
                let mut names = kept.iter().flat_map(|(names, _)| names);
                names.all(|n| str::from_utf8(n).is_ok_and(|n| d.missing(n)))
            })
        }
    }

    fn merge(&mut self, observed: Option<&Value>, globs: &[GlobListings]) -> io::Result<Growth> {
        if self.pending().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "pending engine write",
            ));
        }
        // The published index owns the selection, even while a replacement
        // config is loading. Its successor reads the full union before publish.
        let published = self.inventory.index.as_ref();
        let cold = match self.state {
            State::Discover | State::Fence | State::Key if published.is_none() => {
                self.scan.projects(&self.config)
            }
            _ => None,
        };
        let selected = |name: &str| match published {
            Some(index) => index.projects.contains_key(name),
            None => cold.as_ref().is_none_or(|projects| projects.contains(name)),
        };
        self.keying.merge_shared(
            &mut self.ledger,
            selected,
            led(&self.listing),
            observed,
            globs,
        )
    }

    /// New keys for all that grew.
    fn grow(&mut self, growth: Growth) -> io::Result<bool> {
        if !growth.any() {
            return Ok(false);
        }
        if growth.shared || !self.can_grow_files() {
            self.keying.invalidate();
            self.note_withdrawal()?;
            if self.state == State::Quiet && !growth.shared {
                // The peer withdrew these keys in the write that added the reads
                // (journal::shared::publish). The withdrawal bars comparison asleep;
                // list on the next use, not in every resting worktree (032-1092).
                // Keep the reason for the new keys across the full listing on
                // wake. There is still no local demand for an idle miss.
                let ids = growth.files.iter().filter_map(|f| self.inventory.listed(f));
                self.peer_growth.extend(ids);
                self.later.missed = true;
            } else {
                self.reconcile();
            }
            return Ok(true);
        }
        let ids = growth.files.iter();
        let ids: Vec<_> = ids.filter_map(|id| self.inventory.listed(id)).collect();
        if ids.is_empty() {
            return Ok(false); // This worktree does not list them.
        }
        self.peer_growth.extend(&ids);
        self.grow_files(ids)?;
        Ok(true)
    }

    /// The store holds no key for these files of this worktree. `merged` says
    /// that the same snapshot also grew the inputs, so new keys are due.
    pub fn restore_keys(&mut self, files: &[TestFileRef], merged: bool) -> io::Result<()> {
        let ids = files.iter();
        let ids: Vec<_> = ids
            .filter_map(|f| self.inventory.id(&self.ledger, f))
            .collect();
        if merged {
            self.grown.extend(ids);
        } else if ids.is_empty() || !self.can_grow_files() {
            self.reconcile();
        } else {
            self.grow_files(ids)?;
        }
        Ok(())
    }

    /// The runs that the results here are of, each once.
    pub fn result_runs(&self) -> HashSet<&str> {
        let known = |(_, name, _)| self.outcomes.known_by_id(name);
        (self.inventory.rows().filter_map(known))
            .filter(|known| known.key.is_some())
            .map(|known| known.run.run_id.as_str())
            .collect()
    }

    /// The store no longer has these runs, so nothing there proves their
    /// results: stable's clean-up took them (032-764). Those of the present
    /// keys are owed a run, also where a start looks up only. True if any is.
    pub fn lost_runs(&mut self, runs: &HashSet<String>) -> io::Result<bool> {
        let (mut lost, mut files) = (vec![], vec![]);
        for (id, name, key) in self.inventory.rows() {
            let Some(known) = self.outcomes.known_by_id(name) else {
                continue;
            };
            if runs.contains(&known.run.run_id) {
                lost.push(name.clone());
                if known.key.as_ref() == Some(&key.key) {
                    files.push(self.inventory.file(&self.ledger, id));
                }
            }
        }
        for name in &lost {
            self.outcomes.unproved(name);
        }
        if files.is_empty() {
            return Ok(false);
        }
        // Not `owe`: a debt that was paid stays until the next publication, and
        // an earlier loss at this key has left one (a second clean-up).
        let owed = files.iter().cloned().map(|f| (f, owed::Debt::Inherited));
        self.owed.extend(owed);
        self.restore_keys(&files, false)?;
        Ok(true)
    }

    /// The store got results that no run here gave: an import (032-719). Files
    /// without a result at their key are listed once more, with a look at the
    /// store. `merged` as in `restore_keys`. True if there are any.
    pub fn look_again(&mut self, merged: bool) -> io::Result<bool> {
        if merged {
            self.import_at = Some(self.ledger.number());
        }
        let without = |(id, name, key): (FileId, &_, &crate::keying::FileKey)| {
            let known = self.outcomes.known_by_id(name);
            let has = known.is_some_and(|k| k.key.as_ref() == Some(&key.key));
            (!has).then(|| self.inventory.file(&self.ledger, id))
        };
        let files: Vec<_> = self.inventory.rows().filter_map(without).collect();
        if files.is_empty() {
            return Ok(false);
        }
        self.look.extend(files.iter().cloned());
        self.restore_keys(&files, merged)?;
        Ok(true)
    }

    /// Reads that another worktree reported key only the files they name. No
    /// walk of this worktree depends on them, so a listing under way goes on,
    /// and one that is due keeps the walks of the last (032-525). A native
    /// graph, a dormant lane or a doubted inventory starts over instead.
    pub(super) fn can_grow_files(&self) -> bool {
        self.inventory.index.is_some()
            && !matches!(self.state, State::Quiet | State::Publish)
            && !self.tentative_inventory()
            && !self.restart
            && !self.withdraw_next
            && !self.held()
            && self.hosts.len() == self.config.hosts.len()
            && self.hosts.iter().all(Host::comparable)
    }

    /// The keys of these files are not the right ones, whatever they read.
    pub(super) fn list_again(&mut self, ids: Vec<FileId>) -> io::Result<()> {
        if self.can_grow_files() {
            return self.grow_files(ids);
        }
        self.keying.invalidate();
        self.note_withdrawal()?;
        self.reconcile();
        Ok(())
    }

    fn grow_files(&mut self, ids: Vec<FileId>) -> io::Result<()> {
        // Refuse every read begun before this. Later ones may still compare
        // the publication, which shows no key for the files that grew.
        self.keying.invalidate();
        let stood = self.stands == Some(self.withdrawals);
        self.note_withdrawal()?;
        if stood {
            self.stands = Some(self.withdrawals);
        }
        self.grown.extend(ids);
        if self.state == State::Ready {
            self.regrow();
        }
        Ok(())
    }

    /// The look that closes this listing also takes in what runs have read
    /// since the last one, so one look and one plan do (032-1220). Only where
    /// a published inventory is keyed again: a first one has all to look at.
    /// True if there are new names. The watch then asks for that look, as it
    /// does after a plan that found some: a look of its own would be one more.
    pub(super) fn foresee(&mut self) -> io::Result<bool> {
        let read = self.config.loaded.policy.get("observe");
        let new = self.inventory.index.is_some()
            && !self.scan.left_out
            && !self.tentative_inventory()
            && read.is_some_and(|o| o["runtimeInputs"] == Value::Bool(true))
            && self.keying.foresee(
                &mut self.ledger,
                &mut self.listing,
                &self.scan.environments,
                &self.scan.closures,
            )?;
        if new {
            self.listing.watch_extras(&self.ledger, &mut self.watch)?;
            self.watch.look_after_run();
        }
        Ok(new)
    }

    /// Every run that has ended, so that one listing can answer for all.
    pub(super) fn learn(&mut self) -> io::Result<()> {
        for n in 0..self.flights.len() {
            self.learn_from(n)?;
        }
        Ok(())
    }

    fn learn_from(&mut self, n: usize) -> io::Result<()> {
        let (before, rest) = self.flights.split_at_mut(n);
        let (f, after) = rest.split_first_mut().unwrap();
        if f.active() {
            return Ok(());
        }
        let Some(v) = &f.report else { return Ok(()) };
        if f.learned.is_some()
            || v.get("observed").is_none() && v.get("environmentObserved").is_none()
        {
            return Ok(());
        }
        let route = match &f.remote {
            Some(remote) => v["remote"] == remote.as_str(),
            None => v.get("remote").is_none(),
        };
        if !f.routed
            && (!route
                || [
                    "fileRemotes",
                    "executedCore",
                    "fileCores",
                    "remoteRuntimeUnmade",
                ]
                .iter()
                .any(|field| v.get(field).is_some()))
        {
            return Ok(());
        }
        // Not learned as an input, and no question to the key if it is gone when
        // the run is judged. A git or disk error proves nothing, so every path
        // stays an input and refuses the run.
        let index = self.inventory.index.as_ref();
        let project = |file: &TestFileRef| {
            let Some(p) = index.and_then(|i| i.projects.get(&file.project)) else {
                return (false, None);
            };
            let runner = p.environment.descriptor.runner_name.as_str();
            (
                matches!(runner, "node-test" | "pytest"),
                p.vitest_root.as_deref(),
            )
        };
        // The run has read all it will, and nothing of it is saved yet.
        if let (Some(launch), Some(rows)) = (&mut f.launch, v["observed"].as_array()) {
            launch.watched(&self.ledger, rows, &mut self.watch);
        }
        // The root mount of a container says nothing about a nested mount.
        let local = f.remote.is_none() && !f.routed && self.config.hosts[f.part].remote().is_none();
        let scratch = match (&f.launch, v["observed"].as_array()) {
            (Some(launch), Some(rows)) => self
                .listing
                .scratch(&self.ledger, launch, rows, local, project)
                .unwrap_or_default(),
            _ => Scratch::default(),
        };
        if let Some(launch) = &mut f.launch {
            launch.judged();
        }
        let others = before.iter_mut().chain(after);
        for launch in others.filter_map(|f| f.launch.as_mut()) {
            launch.share(&scratch);
        }
        let mut evidence = squeal_json::Object::new();
        let mut read = None;
        for field in ["observed", "environmentObserved"] {
            if let Some(rows) = v.get(field) {
                let selected = &f.files;
                let mut kept = vec![];
                for row in rows
                    .as_array()
                    .ok_or_else(|| io::Error::other("bad runtime observations"))?
                {
                    let valid = if field == "observed" {
                        TestFileRef::from_json(&row["testFile"])
                            .is_some_and(|file| selected.contains(&file))
                    } else {
                        selected
                            .iter()
                            .any(|file| Some(file.project.as_str()) == row["project"].as_str())
                    };
                    if !valid {
                        return Err(io::Error::other("runtime observation outside selection"));
                    }
                    let mut row = without(row, &scratch);
                    if field == "observed" {
                        with_head(&mut row);
                        let inputs = self.outcomes.inputs(f.sequence, &row["testFile"]);
                        let ledger = &mut self.ledger;
                        self.keying.bound(ledger, &mut row, &f.run, inputs)?;
                    }
                    kept.push(row);
                }
                match field {
                    "observed" => read = Some(kept),
                    _ => evidence.insert(field, kept),
                };
            }
        }
        let (part, sequence) = (f.part, f.sequence);
        if let Some(mut rows) = read {
            self.beyond_walks(n, &mut rows);
            evidence.insert("observed", rows);
        }
        let learned = Value::Object(evidence);
        let known = self.walked(part, &learned);
        // Merge with the same monotone sets as a peer update. Unlike loading
        // a seed, a repeated observation must not expire the published index.
        let growth = self.keying.merge_shared(
            &mut self.ledger,
            |_| true,
            led(&self.listing),
            Some(&learned),
            &[],
        )?;
        let shared = growth.shared;
        let growth = growth.any() && !known;
        if growth {
            self.keying.invalidate();
        }
        if shared {
            self.stands = None; // an input of every file, not only of this run's
        }
        self.flights[n].learned = Some(learned);
        let launch = self.flights[n].launch.take();
        let marks = self
            .flights
            .iter()
            .filter_map(|f| f.launch.as_ref()?.mark());
        let oldest = marks.min().unwrap_or(self.watch.mark());
        self.watch.forget(oldest);
        self.outcomes.own_scratch(sequence, scratch, launch);
        if growth && self.state == State::Ready {
            self.regrow();
        }
        Ok(())
    }
}
