//! Observe git scope and reconcile one native batch. Publish only after ack.
mod git;
mod inspect;
mod views;

use crate::{
    paths::PathId,
    revision::{Batch, Candidate, Content, Disk, Ledger, Staged, Trigger},
};
use git::{Repository, Status};
use inspect::{Entry, Root};
use squeal_watch::{Batch as Hints, Watch, WatchSpec};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    io,
    os::unix::ffi::OsStrExt,
    path::Path,
    sync::Arc,
    time::Duration,
};

fn path(bytes: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(bytes))
}

#[derive(Clone, Default)]
struct Rules {
    links: BTreeMap<PathId, u64>,
    held: BTreeSet<PathId>,
}

pub struct Listing {
    registration: Arc<()>,
    membership: Option<Arc<git::Membership>>,
    repo: Repository,
    extras: Option<BTreeSet<PathId>>,
    rules: Rules,
    full: bool,
    views: views::Views,
}

#[must_use = "acknowledge the pass after writing, or request reconciliation"]
pub struct Pass {
    registration: Arc<()>,
    membership: Option<Arc<git::Membership>>,
    revision: Staged,
    moved: Vec<String>,
    views: views::Views,
    rules: Rules,
}

impl Pass {
    pub fn revision(&self) -> &Staged {
        &self.revision
    }
}

impl Listing {
    pub(crate) fn set_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.repo.deadline = deadline;
    }
    pub(crate) fn root(&self) -> &Path {
        &self.repo.root
    }

    /// Declared input membership uses the registration, not any runner's PATH.
    pub(crate) fn raw_paths(&self) -> io::Result<Vec<u8>> {
        self.repo.tree()?.raw_paths()
    }

    pub(crate) fn format(&self) -> squeal_keys::files::ObjectFormat {
        self.repo.format
    }

    pub fn new(env: &WorktreeEnv, timeout: Duration) -> io::Result<Self> {
        Ok(Self {
            registration: Arc::new(()),
            membership: None,
            repo: Repository::new(env, timeout)?,
            extras: None,
            rules: Rules::default(),
            full: true,
            views: views::Views::new(),
        })
    }

    /// Replace the exact declared/observed inputs, including currently missing files.
    /// The first call (even with no inputs) resolves membership for restored ignored rows.
    pub fn set_extras(&mut self, extras: &[PathId]) {
        let next = Some(extras.iter().copied().collect());
        if self.extras != next {
            self.full = true;
            self.registration = Arc::new(());
            self.extras = next;
        }
    }

    /// Initial registration. The first drain closes the gap after reading exclusions.
    pub fn watch_spec(&self, ledger: &Ledger) -> io::Result<WatchSpec> {
        let status = Status::read(&self.repo.tree()?)?;
        self.spec(ledger, &status, &self.rules)
    }

    fn spec(&self, ledger: &Ledger, status: &Status, rules: &Rules) -> io::Result<WatchSpec> {
        let mut spec = WatchSpec {
            excluded: status.excluded.clone(),
            ..WatchSpec::default()
        };
        for &id in self.extras.iter().flatten() {
            spec.extra_files
                .insert(path(ledger.paths().require(id)?).to_owned());
        }
        for (&id, &inode) in &rules.links {
            spec.hard_links
                .insert(path(ledger.paths().require(id)?).to_owned(), inode);
        }
        Ok(spec)
    }

    /// Process one drain before the next. `now` is the watch clock; `created_at`
    /// is epoch ms. On error the next drain requires a new full observation.
    pub fn stage(
        &self,
        ledger: &mut Ledger,
        watch: &mut Watch,
        hints: &Hints,
        now: u64,
        created_at: i64,
    ) -> io::Result<Pass> {
        self.observe(ledger, watch, hints, now, created_at)
            .inspect_err(|_| watch.request_reconcile())
    }

    fn observe(
        &self,
        ledger: &mut Ledger,
        watch: &mut Watch,
        hints: &Hints,
        now: u64,
        created_at: i64,
    ) -> io::Result<Pass> {
        let (status, membership) = self.membership(ledger)?;
        let full = self.full
            || hints.reconcile
            || hints.lost.is_some()
            || ledger.head().is_none_or(|h| h.head != status.head)
            || hints.paths.iter().any(|p| {
                p.file_name()
                    .is_some_and(|n| n == ".git" || n == ".gitignore")
            });
        let trigger = if ledger.head().is_none() {
            Trigger::Start
        } else if hints.lost.is_some() {
            Trigger::DroppedEvents
        } else if hints.reconcile {
            Trigger::Interval
        } else {
            Trigger::Watch
        };
        let seed =
            ledger.head().is_none() && ledger.number() == 0 && ledger.present().next().is_none();
        let selection = self.select(ledger, hints, full, &membership.ids)?;
        let mut rules = self.rules.clone();
        let mut candidates = Vec::new();
        let mut check_ignore = Vec::new();
        let root = Root::open(&self.repo.root)?;
        let mut walk = inspect::Walk::default();
        let mut inspected = HashMap::with_capacity(selection.len());
        for (id, listed) in selection {
            let rel = path(ledger.paths().require(id)?);
            let tracked = ledger.record(id).is_some();
            let entry = walk.inspect(&root, rel)?;
            let exists = matches!(entry, Entry::File(..) | Entry::Link(_));
            if watch.hold_temp(now, rel, exists, tracked) {
                rules.held.insert(id);
                continue;
            }
            rules.held.remove(&id);
            rules.links.remove(&id);
            let excluded = !listed && rel.ancestors().any(|p| status.excluded.contains(p));
            // Git exclusion alone cannot retire a restored input before
            // discovery. Leave it unverified through the host scan fence.
            if excluded && self.extras.is_none() && exists && ledger.hash(id) == Content::Unknown {
                continue;
            }
            // A removal hint is not proof: let the ledger stat the path again.
            // Only a scope boundary proves absence without touching the file.
            if matches!(entry, Entry::Outside)
                || (excluded && self.extras.as_ref().is_none_or(|ids| !ids.contains(&id)))
            {
                if tracked {
                    candidates.push(Candidate::absent(id).ignored(excluded));
                }
                continue;
            }
            if let Entry::File(stat, true) = entry {
                rules.links.insert(id, stat.inode);
            }
            if let Entry::File(stat, _) | Entry::Link(stat) = entry {
                inspected.insert(id, stat);
            }
            // Excluded paths reaching here are exact inputs. Seed first
            // discovery only: the ledger still diffs every known value,
            // including an acknowledged absence or an unverified restart row.
            let candidate = if seed || excluded {
                Candidate::seed(id)
            } else {
                Candidate::file(id)
            };
            if !listed && !excluded {
                // Status omits ignored paths after deletion. Prefix ./ to
                // prevent leading colons from becoming pathspec magic.
                check_ignore.extend_from_slice(b"./");
                check_ignore.extend_from_slice(rel.as_os_str().as_bytes());
                check_ignore.push(0);
            }
            candidates.push(candidate.ignored(excluded));
        }
        git::mark_ignored(&self.repo.tree()?, ledger, &check_ignore, &mut candidates)?;
        let spec = self.spec(ledger, &status, &rules)?;
        let batch = Batch {
            trigger,
            created_at,
            head: status.into_head(ledger)?,
            candidates,
        };
        let mut source = Disk::new(&self.repo.root, self.repo.format, || created_at)?.listed();
        let revision = ledger.stage_inspected(&mut source, batch, &inspected)?;
        let (views, moved) = self.observe_views(&root, ledger, &revision)?;
        walk.verify(&root)?;
        root.verify(&self.repo.root)?;
        // Also rearm after backend loss when the rule set is unchanged.
        watch.update(spec)?;
        Ok(Pass {
            registration: self.registration.clone(),
            membership: membership.cacheable().then_some(membership),
            revision,
            rules,
            views,
            moved,
        })
    }

    /// Recompute the non-git tail even on a cache hit: the ledger, held
    /// temporaries and exact inputs can change without a membership change.
    fn select(
        &self,
        ledger: &Ledger,
        hints: &Hints,
        full: bool,
        members: &[PathId],
    ) -> io::Result<Vec<(PathId, bool)>> {
        let roots: HashSet<_> = hints.paths.iter().map(|p| p.as_path()).collect();
        let selected = |id| -> io::Result<bool> {
            Ok(full
                || path(ledger.paths().require(id)?)
                    .ancestors()
                    .any(|p| roots.contains(p)))
        };
        let mut ids = Vec::with_capacity(members.len());
        for &id in members {
            if selected(id)? {
                ids.push((id, true));
            }
        }
        for id in ledger
            .present()
            .chain(self.extras.iter().flatten().copied())
            .chain(self.rules.held.iter().copied())
        {
            if members.binary_search(&id).is_err() && selected(id)? {
                ids.push((id, false));
            }
        }
        // Keep hold_temp and ignore checks in the original PathId order.
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    pub fn accept(&mut self, ledger: &mut Ledger, pass: Pass) -> io::Result<()> {
        if !Arc::ptr_eq(&self.registration, &pass.registration) {
            return Err(io::Error::other("foreign or stale listing batch"));
        }
        ledger.accept(pass.revision)?;
        self.membership = pass.membership;
        self.rules = pass.rules;
        self.views = pass.views;
        self.full = false;
        Ok(())
    }
}
