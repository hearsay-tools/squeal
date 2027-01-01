//! A per-registration result barrier. One successful write acknowledges one
//! batch. Never feed unfiltered host results to the scheduler or the store.

mod doubt;
mod other;
mod pace;
mod project;
mod report;
mod selection;
mod setup;
mod state;
pub use selection::*;
pub use setup::Setups;
pub use state::*;

use crate::{
    listing::{Git, Launch, Scratch},
    paths::PathId,
    revision::{Batch, Candidate, Content, Ledger, Source, Trigger},
};
use squeal_json::Value;
use squeal_keys::volatile::TempRoots;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

struct Flight {
    run: Provenance,
    epoch: u64,
    files: Vec<Selection>,
    /// Where to look for what the run left behind.
    root: PathBuf,
    /// The folders as they were when it started, if anybody looked.
    launch: Option<Launch>,
    /// Files whose next run waits if this one is refused.
    rests: HashMap<TestFileRef, Rest>,
    words: Words,
}

/// What a reason needs beside the report.
#[derive(Debug, Clone, Default)]
pub struct Words {
    pub runner: String,
    /// Why the run was lost, if it was.
    pub loss: Option<String>,
    /// The kernel ended a process of this machine meanwhile, as the memory ran
    /// out. Nothing says if it was one of the run.
    pub starved: bool,
    /// The run's own time limit, in milliseconds.
    pub limit: Option<u64>,
    /// Past that limit, the files without a result run again in smaller runs.
    /// It says nothing of them yet.
    pub splits: bool,
}

type Id = (String, PathId);

fn id(ledger: &Ledger, file: &TestFileRef) -> Option<Id> {
    Some((
        file.project.clone(),
        ledger.paths().lookup(file.path.as_bytes())?,
    ))
}

pub struct Outcomes {
    worktree: String,
    roots: TempRoots,
    last: Option<u64>,
    active: HashMap<u64, Flight>,
    running: HashMap<Id, u64>,
    known: HashMap<Id, Known>,
    pending: Option<ResultBatch>,
    /// Failed in a run that can have lost a process, each at this key. The
    /// next failure counts, so that a real one never waits for longer.
    doubted: HashMap<Id, String>,
    /// Only of files whose last run told a failure beside a name that moved.
    moving: HashMap<Id, doubt::Moving>,
    failing: pace::Failing,
}

impl Outcomes {
    pub fn new(worktree: impl Into<String>, roots: TempRoots) -> Self {
        Self {
            worktree: worktree.into(),
            roots,
            last: None,
            active: HashMap::new(),
            running: HashMap::new(),
            known: HashMap::new(),
            pending: None,
            doubted: HashMap::new(),
            moving: HashMap::new(),
            failing: Default::default(),
        }
    }

    /// Seed only from the worktree's trusted snapshot, preserving stored fingerprints.
    pub fn seed(&mut self, ledger: &Ledger, file: &TestFileRef, known: Known) -> io::Result<()> {
        let id = id(ledger, file).ok_or_else(|| io::Error::other("uninterned seed"))?;
        if self.last.is_some() || self.known.contains_key(&id) || !distinct_checks(&known.states) {
            return Err(io::Error::other(format!(
                "late or duplicate seed for {file:?}"
            )));
        }
        self.failing.heard(&id, &known.states, false);
        self.known.insert(id, known);
        Ok(())
    }

    /// Another worktree's result replaces an older one here, with the
    /// inventory that has its key. A run of the older state says nothing more.
    pub(crate) fn take_over(
        &mut self,
        ledger: &Ledger,
        file: &TestFileRef,
        known: Known,
    ) -> io::Result<()> {
        self.ready()?;
        let id = id(ledger, file).ok_or_else(|| io::Error::other("uninterned result"))?;
        if !distinct_checks(&known.states) {
            return Err(io::Error::other(format!("ambiguous result for {file:?}")));
        }
        self.running.remove(&id);
        self.failing.heard(&id, &known.states, true);
        self.known.insert(id, known);
        Ok(())
    }

    /// Last acknowledged observation, not necessarily current. Compare its key.
    pub fn known(&self, ledger: &Ledger, file: &TestFileRef) -> Option<&Known> {
        self.known_by_id(&id(ledger, file)?)
    }

    pub(crate) fn known_by_id(&self, id: &Id) -> Option<&Known> {
        self.known.get(id)
    }

    /// The store lost the proof of this result (032-764). What was seen stays
    /// known, so the same failure is no news, but it is current at no key.
    pub(crate) fn unproved(&mut self, id: &Id) {
        if let Some(k) = self.known.get_mut(id) {
            k.key = None;
        }
    }

    /// Drop a delisted file and invalidate any in-flight observation of it.
    pub fn forget(&mut self, ledger: &Ledger, file: &TestFileRef) -> io::Result<()> {
        self.ready()?;
        if let Some(id) = id(ledger, file) {
            self.running.remove(&id);
            self.known.remove(&id);
            self.failing.forget(&id);
        }
        Ok(())
    }

    fn ready(&self) -> io::Result<()> {
        if self.pending.is_some() {
            return Err(io::Error::other("result batch awaiting acknowledgement"));
        }
        Ok(())
    }

    /// `seq` is the scheduler's increasing run number, not a per-host call id.
    pub fn start(
        &mut self,
        seq: u64,
        run_id: impl Into<String>,
        ledger: &Ledger,
        files: Vec<Selection>,
    ) -> io::Result<()> {
        self.ready()?;
        let run_id = run_id.into();
        if self.last.is_some_and(|last| seq <= last) || run_id.is_empty() || files.is_empty() {
            return Err(io::Error::other(format!("late or empty run {seq}")));
        }
        let mut seen = HashSet::new();
        for s in &files {
            let valid = id(ledger, &s.file).is_some_and(|id| {
                (s.outside || matches!(ledger.hash(id.1), Content::Present(_)))
                    && s.inputs.contains(&id.1)
                    && seen.insert(id)
            });
            if !valid
                || s.key.is_empty()
                || s.remote.as_ref().is_some_and(String::is_empty)
                || s.inputs.iter().any(|&p| ledger.moved_at(p).is_none())
            {
                return Err(io::Error::other(format!(
                    "run {seq}: duplicate or incomplete selection {:?}",
                    s.file
                )));
            }
        }
        let head = ledger
            .head()
            .ok_or_else(|| io::Error::other("missing selection HEAD"))?;
        let run = Provenance {
            worktree: self.worktree.clone(),
            run_id,
            revision: ledger.number(),
            commit: head.head.clone(),
            dirty: head.dirty,
        };
        self.running.extend(seen.into_iter().map(|id| (id, seq)));
        self.last = Some(seq);
        self.active.insert(
            seq,
            Flight {
                run,
                epoch: ledger.epoch(),
                files,
                root: PathBuf::new(),
                launch: None,
                rests: HashMap::new(),
                words: Words::default(),
            },
        );
        Ok(())
    }

    /// The writer declined the whole selection before dispatch. No run to
    /// record, and no authority over a newer selection of the same file.
    pub(crate) fn unstart(&mut self, ledger: &Ledger, seq: u64) {
        if let Some(f) = self.active.remove(&seq) {
            for s in f.files {
                if let Some(id) = id(ledger, &s.file)
                    && self.running.get(&id) == Some(&seq)
                {
                    self.running.remove(&id);
                }
            }
        }
    }

    /// Only after the lane has checked the remote tree, before terminal projection.
    pub(crate) fn proven_placement(&mut self, seq: u64, machines: &HashMap<TestFileRef, String>) {
        for selected in &mut self.active.get_mut(&seq).unwrap().files {
            selected.remote = machines.get(&selected.file).cloned();
        }
    }

    pub(crate) fn launches(&mut self) -> impl Iterator<Item = &mut Launch> {
        self.active.values_mut().filter_map(|f| f.launch.as_mut())
    }

    /// Only after the listing proved these paths absent at launch. `finish`
    /// looks if the run has left any of them behind, and if the folders it
    /// listed for the first time are as they were at `launch`.
    pub(crate) fn own_scratch(&mut self, seq: u64, mut scratch: Scratch, launch: Option<Launch>) {
        let flight = self.active.get_mut(&seq).unwrap();
        for selected in &mut flight.files {
            selected.left = scratch.files.remove(&selected.file).unwrap_or_default();
            selected.unmoved = scratch.unmoved.remove(&selected.file).unwrap_or_default();
            selected.unmoved.git = match selected.remote {
                Some(_) => Some(Git::There),
                None => launch.as_ref().and_then(|launch| launch.git.clone()),
            };
        }
        if let Some(launch) = &launch {
            flight.root.clone_from(&launch.root);
        }
        flight.launch = launch;
    }

    /// Those of the key that a run of this test file was sent with.
    pub(crate) fn inputs(&self, seq: u64, file: &Value) -> &[PathId] {
        let file = TestFileRef::from_json(file);
        let flight = self.active.get(&seq);
        let mut files = flight.into_iter().flat_map(|f| &f.files);
        let selected = files.find(|s| Some(&s.file) == file.as_ref());
        selected.map_or(&[], |s| &s.inputs)
    }

    /// What the keys of this run have.
    pub(crate) fn selected(&self, seq: u64) -> impl Iterator<Item = PathId> + '_ {
        let files = self.active.get(&seq).into_iter().flat_map(|f| &f.files);
        files.flat_map(|s| s.inputs.iter().copied())
    }

    /// The files whose next run waits if this one is refused
    /// (`Scheduler::rests_if_refused`). It must then say why and how long. The
    /// scheduler alone counts.
    pub fn rests(&mut self, seq: u64, files: HashMap<TestFileRef, Rest>) {
        if let Some(flight) = self.active.get_mut(&seq) {
            flight.rests = files;
        }
    }

    /// How to say why the run left files without a result.
    pub fn words(&mut self, seq: u64, words: Words) {
        if let Some(flight) = self.active.get_mut(&seq) {
            flight.words = words;
        }
    }

    /// Consume the one terminal reply. A failed disk read leaves the flight
    /// intact: retry with the same report, or settle it explicitly as lost.
    pub fn finish(
        &mut self,
        seq: u64,
        completion: Completion<'_>,
        ledger: &Ledger,
        source: &mut impl Source,
        at: i64,
        current: impl FnMut(&TestFileRef) -> Option<Current>,
    ) -> io::Result<&ResultBatch> {
        self.finish_checked(seq, completion, ledger, at, current, |inputs| {
            reobserve(ledger, inputs, source, at)
        })
    }

    /// A loss without results must settle even if the root can no longer be opened.
    pub(crate) fn finish_with_source<S: Source>(
        &mut self,
        seq: u64,
        completion: Completion<'_>,
        ledger: &Ledger,
        open: impl FnOnce() -> io::Result<S>,
        at: i64,
        current: impl FnMut(&TestFileRef) -> Option<Current>,
    ) -> io::Result<&ResultBatch> {
        self.finish_checked(seq, completion, ledger, at, current, |inputs| {
            reobserve(ledger, inputs, &mut open()?, at)
        })
    }

    fn finish_checked(
        &mut self,
        seq: u64,
        completion: Completion<'_>,
        ledger: &Ledger,
        at: i64,
        current: impl FnMut(&TestFileRef) -> Option<Current>,
        observe: impl FnOnce(HashSet<PathId>) -> io::Result<HashSet<PathId>>,
    ) -> io::Result<&ResultBatch> {
        self.ready()?;
        let flight = self
            .active
            .get(&seq)
            .ok_or_else(|| io::Error::other(format!("unknown or finished run {seq}")))?;
        let ids = flight
            .files
            .iter()
            .map(|s| id(ledger, &s.file))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| io::Error::other(format!("run {seq} does not belong to this ledger")))?;
        let mut reply = report::Report::read(completion, flight);
        reply.word(&flight.words);
        let now: Vec<_> = flight.files.iter().map(|s| &s.file).map(current).collect();
        let moved = if reply.has_results() {
            let selected = flight.files.iter().flat_map(|s| s.inputs.iter());
            let held = now.iter().flatten().flat_map(|now| now.inputs.iter());
            let beyond = now.iter().flatten().flat_map(|now| &now.beyond);
            let mut inputs: HashSet<_> = selected.chain(held).copied().collect();
            for path in beyond {
                inputs.remove(path);
            }
            observe(inputs)?
        } else {
            HashSet::new()
        };
        let mut flight = self.active.remove(&seq).unwrap();
        // As it was before the run began, also if it changed and came back.
        let stood = |inputs: &[PathId], absent: &HashSet<PathId>, own: &HashSet<PathId>| {
            let mut inputs = inputs.iter().filter(|p| !own.contains(p));
            inputs.all(|p| {
                let before = ledger.moved_at(*p).is_some_and(|at| at <= flight.epoch);
                !moved.contains(p) && (before || absent.contains(p))
            })
        };
        let mut folders = None;
        // Nobody looks at the disk while a run is on. What it did not find, or
        // the names in a folder, the folders themselves vouch for. For a missing
        // name the watch can too: other names come and go there (032-1013).
        let mut kept = |new: &Grown, own: &HashSet<PathId>, s: &Selection, now: &Current| {
            let absent = |id: &&PathId| {
                ledger.hash(**id) == Content::Absent && !own.contains(id) && !s.never.contains(id)
            };
            let mut absent = new.files.iter().filter(absent).peekable();
            if new.folders.is_empty() && absent.peek().is_none() {
                return true;
            }
            match folders.get_or_insert_with(|| flight.launch.as_ref()?.folders(ledger)) {
                Some(f) => {
                    new.folders.iter().all(|(dir, _)| f.stood(*dir))
                        && absent.all(|id| f.absent(*id))
                }
                None if new.folders.is_empty() => now.key != s.key,
                None => {
                    // A listing alone must not excuse a new absence. With the
                    // listing already keyed, only a present file grows the key.
                    let present = |id: &PathId| matches!(ledger.hash(*id), Content::Present(_));
                    now.key != s.key
                        && now.remote.is_some()
                        && (absent.peek().is_none() || new.files.iter().any(present))
                        && flight.launch.as_ref().is_some_and(|launch| {
                            new.folders
                                .iter()
                                .all(|(dir, hash)| dir.is_some_and(|id| launch.held(id, hash)))
                        })
                }
            }
        };
        let mut files = Vec::new();
        for ((mut s, id), now) in flight.files.into_iter().zip(ids).zip(now) {
            // Presence does not enter the key for createdByRun. A change of
            // policy still invalidates the pick, including an old unmade list.
            let now = now.filter(|now| now.runtime == s.runtime);
            let outside = now.as_ref().is_some_and(|now| now.outside);
            s.settle_scratch(&flight.root, ledger);
            s.never = reply.never(&s, ledger, flight.launch.as_ref());
            let mut own = s.own(ledger);
            // The refreshed key proves presence. A late local edit still
            // counts, except for outputs checked on the executing machine.
            own.extend(s.runtime.excluded.iter().filter(|id| {
                !moved.contains(id) || (s.remote.is_some() && s.runtime.created.contains(id))
            }));
            let previous = self.known.get(&id).map_or(&[][..], |k| &k.states);
            let mut out = FileOutcome::new(&s, id.1);
            if self.running.get(&id) == Some(&seq) {
                self.running.remove(&id);
                // An absent file is an input, but no part of the key.
                let grown = now.as_ref().is_some_and(|now| {
                    !now.by_run
                        && now.loaded.is_empty()
                        && (now.key != s.key || now.inputs.len() != s.inputs.len())
                        && stood(&now.inputs, &s.absent(ledger), &own)
                        && s.grown(now).is_some_and(|new| {
                            reply.names(&s, now, ledger, &new) && kept(&new, &own, &s, now)
                        })
                });
                if let Some(now) = now.as_ref()
                    && now.key != s.key
                    && grown
                {
                    // It read what no key held, and that has not moved either:
                    // the run is one of the new key (032-671, 032-566).
                    let before = s.grow(now);
                    let decision = reply.decide(&mut out, &s, now, ledger, previous, &self.roots);
                    if decision == Decision::Accepted {
                        out.decision = decision;
                        out.key.clone_from(&now.key);
                        out.compare(previous, None, &self.roots);
                    } else {
                        (s.inputs, s.listings) = before;
                        out = FileOutcome::new(&s, id.1);
                    }
                } else if let Some(now) = now.as_ref().filter(|now| now.key == s.key && !now.by_run)
                {
                    if grown {
                        s.grow(now);
                    }
                    // Only at the very same key, never for a grown one. A
                    // later disk movement than the ledger still vetoes it.
                    let mut stable = own.clone();
                    let certified = now.loaded.iter().all(|&p| {
                        !moved.contains(&p) && reply.loaded(ledger, &s.file, p) == Some(true)
                    });
                    stable.extend(&now.loaded);
                    out.decision = if certified && stood(&s.inputs, &s.absent(ledger), &stable) {
                        reply.decide(&mut out, &s, now, ledger, previous, &self.roots)
                    } else {
                        Decision::Unstable
                    };
                    // A failed runtime proof already has its per-file reason.
                    if out.decision != Decision::Unknown || out.states.is_empty() {
                        out.compare(previous, reply.failure.as_ref(), &self.roots);
                    }
                    if reply.outage && out.decision == Decision::Unknown && out.states.is_empty() {
                        out.states.push(State {
                            check: Check::File,
                            outcome: Outcome::Unknown,
                            duration_ms: None,
                            location: None,
                            summary: reply.failure.clone(),
                            fingerprint: None,
                        });
                    }
                }
                // First with the test's own writes alone aside: then all that it
                // read is as it was, and the failure is one of the files as they
                // are now (032-1333). Else somebody else can have changed what it
                // read, or a program that it started. The next runs tell which.
                let last = self.moving.remove(&id);
                for alone in [true, false] {
                    if !matches!(out.decision, Decision::Stale | Decision::Unstable) {
                        break;
                    }
                    let Some(now) = &now else { break };
                    let Some((before, rest)) = s.set_aside(now, ledger, alone) else {
                        continue;
                    };
                    // All else is as sure as for a result that is saved.
                    let sure = rest.loaded.is_empty()
                        && stood(&rest.inputs, &s.absent(ledger), &own)
                        && s.grown(&rest).is_some_and(|new| {
                            reply.names(&s, &rest, ledger, &new) && kept(&new, &own, &s, &rest)
                        });
                    let (mut told, mut decision) = (FileOutcome::new(&s, id.1), out.decision);
                    if sure {
                        s.grow(&rest);
                        decision =
                            reply.decide(&mut told, &s, &rest, ledger, previous, &self.roots);
                    }
                    s.put_back(before);
                    let fails = told.states.iter().any(|s| s.outcome == Outcome::Fail);
                    if decision == Decision::Accepted && fails {
                        told.decision = Decision::Seen;
                        let mut stands = alone;
                        if !alone {
                            let absent = s.absent(ledger);
                            let stood = |p| stood(&[p], &absent, &own);
                            if let Some(moving) = s.moving(now, ledger, &told.states, stood) {
                                stands = last.as_ref().is_some_and(|last| moving.again(last));
                                self.moving.insert(id.clone(), moving);
                            }
                        }
                        told.seen_at = stands.then(|| now.key.clone());
                        told.only_failures(previous);
                        told.compare(previous, None, &self.roots);
                        out = told;
                    }
                }
                if matches!(out.decision, Decision::Unstable | Decision::Stale)
                    && let Some(now) = &now
                {
                    let name = |p: &PathId| {
                        String::from_utf8_lossy(ledger.paths().resolve(*p).unwrap_or(b"?")).into_owned()
                    };
                    let absent = s.absent(ledger);
                    let all: std::collections::BTreeSet<_> = s.inputs.iter().chain(now.inputs.iter()).map(|p| (name(p), *p)).collect();
                    let rows: Vec<_> = all.iter().filter_map(|(n, p)| {
                        let at = ledger.moved_at(*p);
                        let bad = moved.contains(p) || at.is_none_or(|at| at > flight.epoch);
                        bad.then(|| format!("{n} moved_now={} moved_at={at:?} own={} absent={} hash={:?} in_run={} in_now={}", moved.contains(p), own.contains(p), absent.contains(p), ledger.hash(*p), s.inputs.contains(p), now.inputs.contains(p)))
                    }).collect();
                    eprintln!("PROBE {:?} same_key={} by_run={} epoch run={} now={} rev={} loaded={:?} row={} rows={rows:#?}", out.decision, now.key == s.key, now.by_run, flight.epoch, ledger.epoch(), ledger.number(),
                        now.loaded.iter().map(name).collect::<Vec<_>>(),
                        reply.observed_of(&s.file));
                }
                let mut words = flight.words.clone();
                words.starved &= s.remote.is_none();
                let killed = reply.killed(&s.file);
                words.starved = doubted(&mut self.doubted, &id, &out, words.starved, killed);
                if words.starved {
                    out = FileOutcome::new(&s, id.1);
                    out.decision = Decision::Unstable;
                }
                let refused = matches!(out.decision, Decision::Stale | Decision::Unstable);
                if refused && let Some(rest) = flight.rests.get_mut(&s.file) {
                    // Somebody waits to hear that it is repaired.
                    let short = rest.itself && (self.failing.has(&id) || reply.fails(&s.file));
                    if short {
                        rest.previous = squeal_scheduler::Retry::Ordinary;
                    }
                    let (reason, cause) =
                        reply.refusal(&s, ledger, &moved, flight.epoch, rest, &words);
                    out.cause = cause.filter(|_| !short);
                    out.rest(previous, reason, &self.roots);
                }
            }
            out.there_only = s.runs_there_only();
            if (outside || out.there_only) && out.decision == Decision::Accepted {
                out.decision = Decision::Seen;
                out.seen_at = now.as_ref().map(|now| now.key.clone());
            }
            if outside {
                // No key tells of an edit behind what keeps it from a result.
                out.seen_at = None;
            }
            files.push(out);
        }
        Ok(self.pending.insert(ResultBatch {
            seq,
            run: flight.run,
            revision: ledger.number(),
            at,
            end: reply.end,
            setups: Setups::of(&reply, &mut files, ledger, &self.roots),
            failure: reply.failure,
            files,
        }))
    }

    pub fn pending(&self) -> Option<&ResultBatch> {
        self.pending.as_ref()
    }

    pub fn ack(&mut self, seq: u64) -> io::Result<()> {
        let batch = self
            .pending
            .take_if(|b| b.seq == seq)
            .ok_or_else(|| io::Error::other(format!("no pending result batch {seq}")))?;
        for file in batch.files {
            let id = (file.file.project, file.path);
            let sure = file.decision == Decision::Accepted;
            self.failing.heard(&id, &file.states, sure);
            if !file.states.is_empty() {
                self.known.insert(
                    id,
                    Known {
                        key: (file.decision == Decision::Accepted).then_some(file.key),
                        run: batch.run.clone(),
                        recorded_at: batch.at,
                        seen_at: file.seen_at,
                        remote: file.remote,
                        states: file.states,
                    },
                );
            }
        }
        Ok(())
    }
}

/// Is this what the loss of a process can look like, and not told before?
fn doubted(
    failed: &mut HashMap<Id, String>,
    id: &Id,
    out: &FileOutcome,
    starved: bool,
    killed: bool,
) -> bool {
    use Decision::*;
    match out.decision {
        Accepted => {
            let before = failed.remove(id);
            let fails = out.states.iter().any(|s| s.outcome == Outcome::Fail);
            // That its own process was killed is no word of a test, however often.
            let doubt = starved && fails && (killed || before.as_ref() != Some(&out.key));
            if doubt {
                failed.insert(id.clone(), out.key.clone());
            }
            doubt
        }
        Unknown | Missing | TimedOut | Lost => starved,
        _ => false,
    }
}

/// The watcher may be late. Stage a single read of the union, but never
/// publish that observation as a revision or overwrite a staged edit.
fn reobserve(
    ledger: &Ledger,
    inputs: HashSet<PathId>,
    source: &mut impl Source,
    at: i64,
) -> io::Result<HashSet<PathId>> {
    let staged = ledger.stage(
        source,
        Batch {
            trigger: Trigger::Interval,
            created_at: at,
            head: ledger
                .head()
                .ok_or_else(|| io::Error::other("missing ledger HEAD"))?
                .clone(),
            candidates: inputs.into_iter().map(Candidate::file).collect(),
        },
    )?;
    Ok(staged
        .changes()
        .iter()
        .map(|change| change.path)
        .chain(staged.touched().iter().copied())
        .collect())
}
