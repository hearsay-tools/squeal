//! Resolve names at this worktree's keys, not another checkout's last walk.
use super::*;
use squeal_states::{
    model::{KeyRow, Kind, KnownState, Outcome, Validity},
    states::{class_of, read_worktree_states},
    unsaved_run,
};
use squeal_store::{
    ReadOptions, Snapshot, StoreError, StoreKind,
    failed_runners::FailedRunners,
    layout::{self, StorePaths},
    repos::{latest_revision, test_file_keys},
};
use std::collections::{HashMap, HashSet};

pub(super) struct File {
    pub row: KeyRow,
    pub state: Validity,
    pub verdict: Option<&'static str>,
    /// What its last run saw, and at which revision, if that is not saved.
    pub seen: Option<(Outcome, i64)>,
    /// That run failed and nothing has changed since (032-1333). No key proves it,
    /// yet it is the verdict: the file is as good as current.
    pub told: bool,
    /// Why the last request at its key had no result of its machine.
    pub away: Option<records::Away>,
    /// Why its own runs gave no result. The status lists only the first files.
    pub why: Option<String>,
    pub named: bool,
    /// Selected by a named source path (a reader), as TS `promotedWaitFiles` counts it.
    pub source: bool,
    /// Under a named directory: a folder promotes nothing.
    pub folder: bool,
    /// The clone's live phase at this row's key and revision (`phases`).
    pub live: Option<phases::Phase>,
}
impl File {
    /// A named wait leaves this file for its group (019 D6). It stays
    /// pending in the selection, but cannot hold or decide the verdict.
    pub fn left(&self) -> bool {
        self.live == Some(phases::Phase::Awaits)
    }
}

/// The stored rows that put a worktree on hold (`squeal_states::read_holds`).
pub(super) type Holds = [Option<String>; 2];

pub(super) struct Selection {
    pub files: Vec<File>,
    pub focus: Option<Value>,
    pub paths: Vec<Value>,
    /// The files that each of `paths` selects, by index.
    pub hits: Vec<Vec<usize>>,
    /// Edits on disk not yet recorded (`Store::unseen`).
    pub unseen: Vec<unseen::Edit>,
    pub unmatched: Vec<String>,
    /// A source has only local evidence, never proof of its full reader set.
    pub readers_pending: bool,
    /// The sources that this is so for.
    pub unanswered: Vec<String>,
    /// Whether the daemon said in this look that its list of the tests holds.
    /// `None`: an edit came after the look, or this daemon has not compared the
    /// files since its start or gets no events, so there can be one.
    pub ready: Option<bool>,
    /// So many test files of the worktree have an import list that the daemon still
    /// confirms: any of them can turn out to read a named source (032-1425).
    pub unconfirmed: i64,
    /// Named tests no runner listed. Their readers' verdict is not theirs.
    pub not_run: Vec<String>,
    pub(super) marker: Option<String>,
    pub holds: Holds,
    /// What the verdicts of these files rest on, one row for each, if a wait names
    /// each file itself (`own_proof.rs`).
    pub rows: Vec<String>,
    /// What counts for more than these files.
    pub wide: wide::Wide,
    /// The named paths on disk when the look began.
    pub disk: Vec<disk::Stamp>,
    pub(super) listed: i64,
    /// A runner that failed may own a path that no listed file holds (003-52).
    pub failed: bool,
}

impl Selection {
    #[cfg(test)]
    pub fn of(files: Vec<File>) -> Self {
        Self {
            files,
            focus: None,
            paths: vec![],
            hits: vec![],
            unseen: vec![],
            unmatched: vec![],
            readers_pending: false,
            unanswered: vec![],
            ready: None,
            unconfirmed: 0,
            not_run: vec![],
            marker: None,
            wide: Default::default(),
            holds: [None, None],
            rows: vec![],
            disk: vec![],
            listed: 0,
            failed: false,
        }
    }
    /// While lists are open, a path that none of them holds is no path that no test
    /// file reads.
    pub fn still_confirms(&mut self, files: i64) {
        self.unconfirmed = files;
        if files == 0 {
            return;
        }
        for p in self.paths.iter_mut().filter(|p| p["kind"] == "unmatched") {
            let path = s(&p["path"]).to_owned();
            self.unmatched.retain(|u| *u != path);
            insert(p, "kind", "pending-discovery");
            self.unanswered.push(path);
            self.readers_pending = true;
        }
    }
    /// Whether another test file can read one of the named sources.
    pub fn may_lack_readers(&self) -> bool {
        self.unconfirmed > 0 && self.paths.iter().any(|p| p["kind"] == "source")
    }
    /// The paths that select nothing, but for those that `not_run` explains.
    pub fn unexplained(&self) -> Vec<&str> {
        let paths = self.unmatched.iter().map(String::as_str);
        paths
            .filter(|p| !self.not_run.iter().any(|n| n == p))
            .collect()
    }
    /// Whether the runners have listed their files. The header reads that from
    /// a listed file or a full checkpoint, so for it an empty list is no list.
    /// The daemon stores `refinedRevision` in the transaction of each list. It
    /// decides here only for a file that the setting leaves out (032-587).
    pub fn listed(&self, status: &Value) -> bool {
        yes(&status["testFilesListed"])
            || (!self.not_run.is_empty()
                && !self.failed
                && !status["refinedRevision"].is_null()
                && !yes(&status["awaitingInstall"])
                && status["remoteState"] != "dormant")
    }
    /// What a failed runner can still have a part in: it may list a test file
    /// that reads a named source or lies in a named folder (032-1416).
    pub fn partial(&self) -> Vec<&Value> {
        let named = self.paths.iter().filter(|p| p["kind"] != "test-file");
        named.filter(|_| self.failed).collect()
    }
    /// Only a failed runner's retry can still answer for these paths. What fails
    /// already needs no other answer.
    pub fn awaits_runner(&self, obs: &Value) -> bool {
        let fails = |f: &File| f.state == Validity::Current && f.verdict == Some("fail");
        yes(&obs["failedRetrying"])
            && (!self.unexplained().is_empty()
                || self.files.iter().any(|f| f.row.key.is_none())
                || !self.partial().is_empty() && !self.files.iter().any(fails))
    }
    /// A stored queue does not say whether its group is open. Only a
    /// current file or a running one needs no live phase.
    pub fn needs_phases(&self) -> bool {
        self.files.iter().any(|f| {
            f.state != Validity::Current
                && f.row.pending != Some(squeal_store::repos::PendingPhase::Running)
        })
    }
    /// Hold a queued or running file. A current file keeps its verdict, except
    /// one whose import list is not confirmed yet: it is pending, without one
    /// (032-1425). Only a wait names files it leaves for their group's moment.
    pub fn overlay(&mut self, phases: &phases::Phases, wait: bool) {
        for f in &mut self.files {
            let live = phases.of(&f.row);
            if f.state == Validity::Current && !f.told && phases.confirms(&f.row) {
                f.live = Some(phases::Phase::Confirms);
                f.state = Validity::Pending;
                f.verdict = None;
                continue;
            }
            if f.state == Validity::Current {
                // A told failure stays the verdict while the file runs again.
                f.live = live.filter(|p| f.told && *p == phases::Phase::Running);
                continue;
            }
            f.live = live;
            if !wait && f.left() {
                f.live = None;
            }
            if f.live.is_some() {
                f.state = Validity::Pending;
                f.verdict = None;
            }
        }
    }
    /// After `overlay`, for a wait only: what it waits for beside the queue.
    pub fn hold_for_folders(&mut self, phases: &phases::Phases) {
        for f in &mut self.files {
            if f.state != Validity::Current
                && f.live.is_none()
                && let Some(folder) = phases.awaits_folder(&f.row)
            {
                f.live = Some(folder);
                (f.state, f.verdict) = (Validity::Pending, None);
            }
        }
    }
    // While inventory is tentative a checkpoint can report every file as
    // unknown at the old revision. That is not proof of an old stored pass.
    pub fn agrees(&self, p: &Value) -> bool {
        // The daemon counts a told failure to the files without a result.
        let current = (self.files.iter()).filter(|f| f.state == Validity::Current && !f.told);
        let failed = current
            .clone()
            .filter(|f| f.verdict == Some("fail"))
            .count() as i64;
        let passed = current.count() as i64 - failed;
        n(&p["total"]) == self.listed && n(&p["failed"]) >= failed && n(&p["passed"]) >= passed
    }
}

pub(super) struct Store {
    pub(super) root: std::path::PathBuf,
    pub paths: StorePaths,
    pub id: String,
    pub names: Vec<(String, bool)>,
    checks: Vec<String>,
    /// It waits for whole files, so their own results can be proved alone.
    own: bool,
}
impl Store {
    pub fn new(root: &Path, cwd: &Path, opts: &Options) -> Option<Self> {
        let paths = StorePaths::of(&layout::resolve_common_dir(root).ok()??);
        let id = layout::worktree_id_for(root).ok()?;
        let names = opts
            .paths
            .iter()
            .map(|path| {
                let abs = layout::normalize(&cwd.join(path));
                match abs.strip_prefix(root) {
                    Ok(rel) if rel.as_os_str().is_empty() => (".".into(), true),
                    Ok(rel) => (rel.to_string_lossy().into_owned(), abs.is_dir()),
                    Err(_) => (path.clone(), false),
                }
            })
            .collect();
        Some(Self {
            root: root.into(),
            paths,
            id,
            names,
            checks: opts.checks.clone(),
            own: opts.wait.is_some() && opts.checks.is_empty(),
        })
    }
    pub(super) fn marker(&self, db: &Snapshot<'_>) -> Result<Option<String>, StoreError> {
        db.meta(&format!("states-marker.{}", self.id))
    }
    fn held(&self, db: &Snapshot<'_>) -> Result<Holds, StoreError> {
        let row = |kind| db.meta(&format!("{kind}:{}", self.id));
        Ok([row("merge-hold")?, row("command-hold")?])
    }
    pub fn holds(&self) -> Option<Holds> {
        squeal_store::read(&self.paths.store, StoreKind::Main, |db| self.held(db)).ok()
    }
    pub fn newest_run(&self) -> Option<i64> {
        self.now(squeal_states::newest_run).ok()
    }
    /// No proof can wait here for a locked store: it would be from before.
    pub fn unchanged(&self, selection: &Selection) -> bool {
        self.now(|db| self.marker(db))
            .is_ok_and(|m| m == selection.marker)
    }
    pub(super) fn now<T>(
        &self,
        f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let once = ReadOptions {
            retry: std::time::Duration::ZERO,
            busy_timeout: std::time::Duration::ZERO,
        };
        squeal_store::read_with(&self.paths.store, StoreKind::Main, once, f)
    }
    pub fn stamps(&self) -> Vec<disk::Stamp> {
        let names = self.names.iter();
        names
            .map(|(path, dir)| disk::Stamp::of(&self.root, path, *dir))
            .collect()
    }
    /// What the disk and the store tell against a cut since it was read, with
    /// no question to the daemon: an edit, another revision than `status` has, another hold, or
    /// another failure that counts for the whole project.
    /// `None`: nothing, but a named path is one that they cannot compare.
    pub fn moved_on(&self, cut: &Selection, status: &Value) -> Option<bool> {
        let told = self.now(|db| {
            let now = latest_revision(db, &self.id)?.map_or(0, |r| r.number);
            Ok(now != n(&status["revision"])
                || self.held(db)? != cut.holds
                || self.wide(db, &cut.files)? != cut.wide
                || !self.unseen(db, cut)?.is_empty())
        });
        if told.unwrap_or(true) {
            return Some(true);
        }
        disk::moved(&cut.disk, &self.stamps())
    }
    pub fn read(
        &self,
        live: &HashMap<String, Value>,
        compare: bool,
        asks: &mut ask::Wait,
    ) -> Result<Selection, StoreError> {
        squeal_store::read(&self.paths.store, StoreKind::Main, |db| {
            asks.observe(db)?;
            let mut selected = self.select(db, live)?;
            if self.own {
                selected.rows = self.rows(db, &selected.files)?;
            }
            // From this same cut: a daemon that starts now may record the edit next.
            if compare {
                selected.unseen = self.unseen(db, &selected)?;
                if !selected.unseen.is_empty() {
                    selected.focus = None;
                }
            }
            Ok(selected)
        })
    }
    fn select(
        &self,
        db: &Snapshot<'_>,
        live: &HashMap<String, Value>,
    ) -> Result<Selection, StoreError> {
        let rows = test_file_keys(db, &self.id)?;
        let states = read_worktree_states(db, &self.id)?;
        let unknown = |st: &&KnownState| st.validity == Validity::Unknown;
        let whys = states.notable.iter().filter(unknown);
        let whys: HashMap<_, _> = whys
            .filter_map(|st| Some((st.check.test_file().id(), st.summary.as_deref()?)))
            .collect();
        let fails = |st: &&KnownState| st.outcome == Outcome::Fail && st.check.kind != Kind::Setup;
        let fails = states.notable.iter().filter(fails);
        let fails: HashMap<_, _> = fails
            .map(|st| (st.check.test_file().id(), st.validity))
            .collect();
        let failed = FailedRunners::read(db, &self.id)?;
        let listed = rows
            .iter()
            .map(|k| k.test_file.path.as_str())
            .collect::<HashSet<_>>();
        // The socket names paths, not project/path pairs. When a path
        // belongs to several projects, consult the stored walks to disambiguate.
        // Otherwise avoid inflating the entire import graph on every poll.
        let unique = listed.len() == rows.len();
        let sources = self
            .names
            .iter()
            .filter(|(p, d)| {
                !*d && !listed.contains(p.as_str()) && (!unique || !live.contains_key(p))
            })
            .map(|(p, _)| p.as_str())
            .collect();
        let reads = walks::readers(db, &self.id, &rows, &sources)?;
        let mut files = vec![];
        let mut away_at = None;
        let mut paths = vec![];
        let mut hits = vec![];
        let mut unmatched = vec![];
        let mut not_run = vec![];
        let mut unanswered = vec![];
        let policy = std::cell::LazyCell::new(|| {
            squeal_policy::load_bounded_policy(&self.root)
                .map(|p| Value::Object(p.policy))
                .unwrap_or(Value::Null)
        });
        let names =
            std::cell::LazyCell::new(|| crate::test_names::TestNames::new(&self.root, &policy));
        let mut seen = HashMap::new();
        for (path, dir) in &self.names {
            let own = listed.contains(path.as_str());
            let pending = !*dir && !own && !live.contains_key(path);
            if pending {
                unanswered.push(path.clone());
            }
            let file = (!*dir
                && !own
                && !Path::new(path).is_absolute()
                && !path.split('/').any(|part| part == ".."))
            .then(|| self.root.join(path).metadata().ok())
            .flatten()
            .filter(|m| m.is_file());
            let test = file.is_some() && names.test(path);
            // Until the listing catches up, a new test selects no reader (011-443).
            if pending
                && test
                && names.may_list(path)
                && let Some(m) = &file
                && crate::retry::unlisted(db.connection(), &self.id, m)
                    .map_err(|e| db.error(e))?
                    .is_some()
            {
                paths.push(object! {"path"=>path,"kind"=>"pending-discovery","selects"=>0i64});
                hits.push(vec![]);
                continue;
            }
            let declared =
                (pending && file.is_some()).then(|| readers::declared(&policy["inputs"], path));
            let mut selects = vec![];
            for (i, row) in rows.iter().enumerate() {
                let p = &row.test_file.path;
                let hit = if *dir {
                    path == "." || p.strip_prefix(path).is_some_and(|s| s.starts_with('/'))
                } else if own {
                    p == path
                } else {
                    reads.names(path, i)
                        || declared.as_ref().is_some_and(|tests| tests(p))
                        || live.get(path).is_some_and(|reply| {
                            list(&reply["tests"]).iter().any(|v| *v == p.as_str())
                                && !reads.another_reads(path, i, &rows)
                        })
                };
                if !hit {
                    continue;
                }
                let source = !*dir && !own;
                if let Some(&at) = seen.get(&i) {
                    selects.push(at);
                    let f: &mut File = &mut files[at];
                    f.source |= source;
                    f.folder |= *dir;
                    continue;
                }
                selects.push(files.len());
                seen.insert(i, files.len());
                let checks = states.file(&row.id()).map(|s| &s.checks);
                let state = class_of(Some(row), checks);
                // As `squeal_states::known_failures` says of the same failure.
                // `--check` asks for stored results alone.
                let open = state != Validity::Current && self.checks.is_empty();
                let told = match fails.get(&row.id()).filter(|_| open) {
                    Some(&stored) => unsaved_run(db, &self.id, &row.test_file)?
                        .map(|run| {
                            let now = run.validity(db, &self.id, &row.test_file, stored)?;
                            Ok::<_, StoreError>((now == Validity::Current).then_some(run.revision))
                        })
                        .transpose()?
                        .flatten(),
                    None => None,
                };
                let state = if told.is_some() {
                    Validity::Current
                } else {
                    state
                };
                let verdict = checks
                    .filter(|_| matches!(state, Validity::Current | Validity::Stale))
                    .and_then(|c| {
                        [Outcome::Fail, Outcome::Pass, Outcome::Skip]
                            .into_iter()
                            .find(|o| c.outcome[o.index()] > 0)
                    })
                    .map(Outcome::as_str);
                let verdict = told.map(|_| Outcome::Fail.as_str()).or(verdict);
                let seen_outcome = checks
                    .filter(|_| {
                        row.key.is_none() || matches!(state, Validity::Stale | Validity::Unknown)
                    })
                    // Of a run in doubt the failures alone are known (032-1318).
                    .filter(|c| {
                        c.outcome[Outcome::Unknown.index()] == 0
                            || c.outcome[Outcome::Fail.index()] > 0
                    })
                    .and_then(|c| {
                        [Outcome::Fail, Outcome::Pass]
                            .into_iter()
                            .find(|o| c.outcome[o.index()] > 0)
                    });
                let last = match (told, seen_outcome) {
                    (Some(at), _) => Some((Outcome::Fail, at)),
                    (None, Some(o)) => {
                        unsaved_run(db, &self.id, &row.test_file)?.map(|run| (o, run.revision))
                    }
                    (None, None) => None,
                };
                let open = matches!(state, Validity::Stale | Validity::Unknown);
                let away = match row.key.as_ref().filter(|_| open) {
                    Some(key) => {
                        if away_at.is_none() {
                            let rows = records::read(db.connection(), "retries");
                            away_at = Some(records::away(&rows.map_err(|e| db.error(e))?));
                        }
                        let at = (row.test_file.clone(), key.clone());
                        away_at.as_ref().and_then(|all| all.get(&at).cloned())
                    }
                    None => None,
                };
                files.push(File {
                    row: row.clone(),
                    state,
                    verdict,
                    seen: last,
                    told: told.is_some(),
                    away,
                    why: whys.get(&row.id()).map(|why| why.to_string()),
                    named: self.names.iter().any(|(n, d)| !*d && n == p),
                    source,
                    folder: *dir,
                    live: None,
                });
            }
            let count = selects.len();
            hits.push(selects);
            if count == 0 && !pending {
                unmatched.push(path.clone());
            }
            // With no readers, prefer the existing failed-runner explanation
            // if a failed listing could have held this file (003-52).
            let kind = if *dir {
                "directory"
            } else if own {
                "test-file"
            } else if test && (count > 0 || failed.is_empty() || !names.may_list(path)) {
                not_run.push(path.clone());
                "not-run"
            } else if count > 0 {
                "source"
            } else if pending {
                "pending-discovery"
            } else {
                "unmatched"
            };
            paths.push(object! {"path"=>path,"kind"=>kind,"selects"=>count as i64});
        }
        Ok(Selection {
            focus: focus::project(db, &self.id, &files, &self.checks)?,
            wide: self.wide(db, &files)?,
            files,
            paths,
            hits,
            unseen: vec![],
            unmatched,
            readers_pending: !unanswered.is_empty(),
            unanswered,
            ready: None,
            unconfirmed: 0,
            not_run,
            // The daemon's listing does not hold a failed runner's files.
            listed: rows.len() as i64 - failed.files,
            failed: !failed.is_empty(),
            marker: self.marker(db)?,
            holds: self.held(db)?,
            rows: vec![],
            disk: vec![],
        })
    }
}
