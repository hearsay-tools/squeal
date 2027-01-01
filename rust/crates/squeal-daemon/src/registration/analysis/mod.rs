//! The engine is the sole watcher. Copy closure membership before inventory
//! acknowledgement, but never start a pass from an unacknowledged publication.
mod checkpoint;
mod code;
mod commit;
mod lane;
mod lint;
mod pace;
mod permits;
mod sources;
mod walks;
use super::{CoverageStats, Owner, epoch, turns};
pub use crate::surfaces::Progress;
use crate::{scratch::Scratch, writer};
use lane::{Backend, Consumer, Lane};
use permits::Permits;
use squeal_engine::{
    assembly::{WorktreeEngine, Write},
    outcomes::Outcome,
    revision::Content,
};
use squeal_keys::files::ObjectFormat;
use squeal_policy::{Kind, LoadedPolicy};
use squeal_store::{StoreKind, repos::TestFileRef};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{HashMap, HashSet},
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
pub(super) use walks::ListsView;

#[derive(Clone, PartialEq, Eq)]
struct Test {
    project: String,
    path: String,
    runner: Kind,
    key: String,
    current: bool,
    skipped: bool,
    keyed: bool,
    recorded_at: Option<i64>,
    imports: Option<Arc<walks::List>>,
}
#[derive(Clone)]
struct Input {
    policy: Arc<LoadedPolicy>,
    env: Arc<WorktreeEnv>,
    format: ObjectFormat,
    revision: i64,
    head: Option<String>,
    files: Arc<HashMap<String, sources::File>>,
    scope: Arc<sources::Scope>,
    tests: Vec<Test>,
    names: Arc<squeal_code_pass::crap::Names>,
    listed: bool,
    at: i64,
    releases: Arc<Mutex<commit::Releases>>,
    groups: HashSet<String>,
    promoted: HashSet<String>,
    named: HashMap<String, HashSet<String>>,
}

pub(super) struct Analysis {
    reports: commit::Reports,
    releases: Arc<Mutex<commit::Releases>>,
    code: Lane,
    coverage: code::Coverage,
    lint: Lane,
    token: Option<u64>,
    /// The last revision that the lint lane was told of.
    noted: i64,
    walks: walks::Walks,
    last: Option<Arc<Input>>,
    dirty: bool,
    rejudge: bool,
    refresh: bool,
    held: bool,
    pace: pace::Pace,
    passes: u64,
}
impl Drop for Analysis {
    fn drop(&mut self) {
        // Interrupt both before joining either, also on owner unwind.
        self.code.stop();
        self.lint.stop();
    }
}
impl Analysis {
    /// `analysis` is the registration's own handle: lint asks the host for
    /// this root, never through the rootless pool (032-381).
    pub fn start(
        owner: &Owner,
        bundle: PathBuf,
        analysis: squeal_scheduler::capacity::Analysis,
    ) -> io::Result<Self> {
        let code = Lane::start(
            owner,
            StoreKind::Code,
            owner.pool.code.clone(),
            None,
            || Box::<code::Code>::default(),
        )?;
        let lint = Lane::start(
            owner,
            StoreKind::Lint,
            owner.pool.lint.clone(),
            Some(analysis),
            move || Box::new(lint::Lint::new(bundle)),
        )?;
        Ok(Self {
            reports: commit::Reports::load(owner)?,
            releases: Default::default(),
            code,
            coverage: code::Coverage::new(owner.pool.saved_records.clone()),
            lint,
            token: None,
            noted: 0,
            walks: Default::default(),
            last: None,
            dirty: true,
            rejudge: false,
            refresh: false,
            held: false,
            pace: Default::default(),
            passes: 0,
        })
    }
    fn withdraw(&mut self) {
        if !self.dirty {
            self.code.replace(None);
            self.lint.follow(None);
            self.dirty = true;
        }
    }
    /// The two lanes tell the owner what they did. The rest of the work here
    /// follows a commit of the engine, and what a quiet worktree leaves undone
    /// waits for that worktree to wake.
    pub fn still(&self, quiet: bool) -> bool {
        self.token.is_none()
            && !self.held
            && !self.preparing()
            && !self.pace.waits
            && (quiet || !(self.dirty || self.refresh || self.rejudge))
    }
    pub fn before_poll(&mut self, e: &WorktreeEngine) -> io::Result<()> {
        let held = e.control().hold_until.is_some()
            || e.control().conflict
            || e.control().problem.is_some();
        if (held && !self.held)
            || self
                .last
                .as_ref()
                .is_some_and(|snapshot| !Arc::ptr_eq(&snapshot.policy, &e.status_view().policy()))
        {
            self.lint.moved(None);
            self.withdraw();
        }
        self.held = held;
        let Some((token, publication)) = e.pending() else {
            return Ok(());
        };
        if self.token == Some(token) {
            return Ok(());
        }
        self.token = Some(token);
        match publication {
            Write::Revision(r) => {
                self.reports.seed(r.head().head.clone());
                if r.trigger() != squeal_engine::revision::Trigger::Watch {
                    let (env, _) = e.analysis_environment();
                    self.reports.stage(env.root(), r.head().head.as_deref());
                }
                let next = r.number().is_none_or(|n| n == self.noted + 1);
                self.noted = r.number().unwrap_or(self.noted);
                if e.pending_pass_changed() || e.ledger().head() != Some(r.head()) {
                    // A finished lint call survives some edits (032-1225).
                    self.lint.moved(e.pending_writes().filter(|_| next));
                    self.withdraw();
                }
            }
            Write::Inventory(index) => {
                let files = (e.inventory_files())
                    .filter_map(|f| index.get(e.ledger(), &f).map(|key| (f, key)));
                let before = (index.projects.iter())
                    .filter(|(name, _)| e.analysis_runner(name).environment_in_process())
                    .map(|(name, key)| Ok((name.as_str(), key.walk_list()?)))
                    .collect::<io::Result<HashMap<_, _>>>()?;
                if self.walks.stage(e.ledger(), files, &before)? {
                    self.code.replace(None);
                    self.rejudge = true;
                }
            }
            Write::Kept(_, files) => self.walks.grow(e.ledger(), files)?,
            Write::Results(_) => self.pace.result(e.pending_haste()),
        }
        Ok(())
    }
    pub(super) fn lists(&self) -> ListsView {
        self.walks.view()
    }
    pub fn committed(&mut self) {
        self.reports.acknowledge();
        self.token = None;
        let grown = self.walks.acknowledge();
        if !grown.is_empty()
            && let Some(last) = &mut self.last
        {
            // A name without a file is no code: no new pass for it alone. An
            // edit that makes the file is a pass with these lists.
            let last = Arc::make_mut(last);
            last.names = self.walks.names();
            for test in &mut last.tests {
                let row = (test.project.as_str(), test.path.as_str());
                let grown = grown
                    .iter()
                    .find(|(f, _)| (f.project.as_str(), f.path.as_str()) == row);
                if let (Some(old), Some((_, new))) = (&mut test.imports, grown) {
                    *old = new.clone();
                }
            }
        }
        self.refresh = true;
    }
    /// Acknowledged paths of this exact key, for a kept narrow request.
    pub(super) fn walks(
        &self,
        file: &TestFileRef,
        key: &str,
    ) -> Option<impl Iterator<Item = &str>> {
        self.walks.paths(file, key)
    }
    /// How often the code lane was given an input.
    pub fn passes(&self) -> u64 {
        self.passes
    }
    pub fn nudge(&self) {
        self.lint.nudge();
    }
    // A group request is authority for observed blobs only. Never transfer it
    // to the next revision or a policy reloaded under the same name.
    pub fn release_lint(
        &mut self,
        e: &WorktreeEngine,
        group: &str,
        paths: &[String],
    ) -> io::Result<()> {
        if group != "lint"
            && !e
                .status_view()
                .groups()
                .iter()
                .any(|g| g.name == group && g.select_kind() == "lint")
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if paths.is_empty() {
            return self.release(e, &[group.to_owned()]);
        }
        let last = self.release_input(e)?;
        Arc::make_mut(last)
            .named
            .entry(group.into())
            .or_default()
            .extend(paths.iter().cloned());
        let input = last.clone();
        self.lint.replace(Some(input));
        Ok(())
    }
    fn release_input(&mut self, e: &WorktreeEngine) -> io::Result<&mut Arc<Input>> {
        let Some(last) = self.last.as_mut().filter(|input| {
            !self.dirty
                && !self.held
                && input.revision == e.ledger().number()
                && Arc::ptr_eq(&input.policy, &e.status_view().policy())
        }) else {
            return Err(io::ErrorKind::WouldBlock.into());
        };
        Ok(last)
    }
    pub fn release(&mut self, e: &WorktreeEngine, names: &[String]) -> io::Result<()> {
        let last = self.release_input(e)?;
        Arc::make_mut(last).groups.extend(names.iter().cloned());
        let input = last.clone();
        self.lint.replace(Some(input));
        Ok(())
    }
    /// Only results or records are new to the code lane.
    fn same_files(&self, e: &WorktreeEngine) -> bool {
        !self.dirty
            && !self.rejudge
            && self.last.as_ref().is_some_and(|o| {
                o.revision == e.ledger().number()
                    && o.head == e.ledger().head().and_then(|h| h.head.clone())
                    && Arc::ptr_eq(&o.policy, &e.status_view().policy())
            })
    }
    pub fn publish(
        &mut self,
        e: &WorktreeEngine,
        coverage: CoverageStats,
    ) -> io::Result<[Progress; 2]> {
        let view = e.status_view();
        self.lint.busy(view.control().running);
        // Records of earlier runs are still being made.
        self.code.busy(coverage.pending);
        self.pace.records([coverage.soon, coverage.hurried]);
        let coverage_dbg = (coverage.soon, coverage.hurried, coverage.commits);
        let paused = self.same_files(e) && self.pace.pauses(e, self.code.past());
        self.code.quiet(view.control().quiet);
        if !self.held
            && view.control().ready
            && !view.control().quiet
            && self.token.is_none()
            && !paused
            && (self.refresh || self.dirty || self.rejudge)
        {
eprintln!("PASS {} {:?} same={} dirty={} rejudge={} held={} asked={} goes_on={} now={:?} {}", "publish", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(), self.same_files(e), self.dirty, self.rejudge, self.held, e.asked(), e.goes_on(), coverage_dbg, self.pace.why(self.code.past()));
            self.refresh = false;
            self.pace.passes();
            let (env, format) = e.analysis_environment();
            let policy = view.policy();
            let revision = e.ledger().number();
            let head = e.ledger().head().and_then(|h| h.head.clone());
            let old = self.last.as_deref();
            let changed = self.dirty
                || old.is_none_or(|o| {
                    o.revision != revision || o.head != head || !Arc::ptr_eq(&o.policy, &policy)
                });
            let coverage =
                policy.policy.get("coverage").unwrap()["enabled"].as_bool() == Some(true);
            let tests = if coverage {
                view.file_details()
                    .map(|f| {
                        let row = f.file;
                        let file = TestFileRef::new(row.project, row.path);
                        let imports = self.walks.of(&file, row.key);
                        let runner = e.analysis_runner(row.project);
                        // Without records, no result changes a score. So what
                        // the runs say is left out, and none is judged again.
                        let counts = runner.records_coverage();
                        let known = row.known.filter(|_| counts);
                        Test {
                            project: row.project.into(),
                            path: row.path.into(),
                            key: if counts {
                                row.key.into()
                            } else {
                                String::new()
                            },
                            runner,
                            current: counts && row.current,
                            keyed: f.keyed,
                            recorded_at: known.map(|k| k.recorded_at),
                            skipped: known.is_some_and(|k| {
                                k.states.iter().any(|s| s.outcome == Outcome::Skip)
                            }),
                            imports,
                        }
                    })
                    .collect()
            } else {
                vec![]
            };
            let listed = view.omitted().is_some();
            let code = changed
                || self.rejudge
                || old.is_none_or(|o| o.tests != tests || o.listed != listed);
            if code {
                let files = if changed {
                    let mut files = HashMap::new();
                    let ledger = e.ledger();
                    for id in ledger.present() {
                        let Content::Present(blob) = ledger.hash(id) else {
                            continue;
                        };
                        let Ok(name) = str::from_utf8(ledger.paths().require(id)?) else {
                            continue;
                        };
                        let size = ledger.record(id).unwrap().stat.size;
                        files.insert(
                            name.to_owned(),
                            sources::File {
                                blob: blob.to_owned(),
                                size: size as i64,
                                moved_at: ledger.moved_at(id),
                            },
                        );
                    }
                    Arc::new(files)
                } else {
                    old.unwrap().files.clone()
                };
                let input = Arc::new(Input {
                    env,
                    policy,
                    revision,
                    head,
                    files,
                    scope: Default::default(),
                    tests,
                    names: self.walks.names(),
                    listed,
                    format,
                    at: epoch()?,
                    releases: self.releases.clone(),
                    groups: HashSet::new(),
                    promoted: HashSet::new(),
                    named: HashMap::new(),
                });
                self.coverage.take();
                self.passes += 1;
                self.code.replace(Some(input.clone()));
                if changed {
                    self.releases.lock().unwrap().revalidate(&input)?;
                    // What no revision told of can reach any answer.
                    let told = self.noted == revision
                        && old.is_some_and(|o| {
                            o.head == input.head
                                && o.format == format
                                && Arc::ptr_eq(&o.env, &input.env)
                                && Arc::ptr_eq(&o.policy, &input.policy)
                        });
                    if !told {
                        self.lint.moved(None);
                    }
                    self.noted = revision;
                    self.lint.follow(Some(input.clone()));
                }
                self.last = Some(input);
            }
            self.dirty = false;
            self.rejudge = false;
        }
        // The Code writer rings for a peer's commit. If it has a record of a
        // test of this worktree (032-1305), wake only the Code lane, using the
        // last acknowledged keys (quiet hosts are unkeyed).
        // Let an in-flight pass finish: commits during it coalesce into one
        // follow-up rather than repeatedly cancelling the running reader.
        let mut code = self.code.status()?;
        if !self.held
            && !self.dirty
            && self.token.is_none()
            && view.control().ready
            && let Some(input) = &self.last
            && !input.tests.is_empty()
            && !paused
            && self.coverage.follow_up(code, &input.tests)
        {
eprintln!("PASS {} {:?} same={} dirty={} rejudge={} held={} asked={} goes_on={} now={:?} {}", "follow", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(), self.same_files(e), self.dirty, self.rejudge, self.held, e.asked(), e.goes_on(), coverage_dbg, self.pace.why(self.code.past()));
            self.pace.passes();
            self.passes += 1;
            self.code.replace(Some(input.clone()));
            code = self.code.status()?;
        }
        let newer = |last: &Arc<Input>| self.coverage.newer(&last.tests);
        self.pace.waits = paused && (self.refresh || self.last.as_ref().is_some_and(newer));
        code.pending |= self.pace.waits;
        Ok([code, self.lint.status()?])
    }
}
