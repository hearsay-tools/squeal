//! Group an ordered RunReport once. Completion, not mere presence of a
//! result (or a file-ended event), is the adapter's completion certificate.
use super::*;
use squeal_json::JsString;
use squeal_scheduler::{RestCause, Retry};
use std::{collections::BTreeSet, path::Path};

pub(super) struct Report<'a> {
    pub end: End,
    pub setup_report: Option<&'a Value>,
    loaded: Option<&'a Value>,
    pub outage: bool,
    splits: bool,
    epoch: u64,
    pub failure: Option<JsString>,
    files: HashMap<TestFileRef, Evidence<'a>>,
    environment: HashMap<&'a str, &'a [Value]>,
}

#[derive(Default)]
pub(super) struct Evidence<'a> {
    completed: bool,
    withheld: bool,
    /// The lane left it for a run here, whatever stopped its siblings.
    returned: bool,
    focused: bool,
    unproved: bool,
    unmade: Option<&'a [Value]>,
    remote: Option<&'a str>,
    observed: Option<&'a Value>,
    /// See `Report::make`.
    made: HashSet<&'a str>,
    pub skipped: bool,
    pub results: Vec<&'a Value>,
    pub errors: Vec<&'a Value>,
    pub duration: Option<f64>,
}

pub(super) fn milliseconds(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) if n.is_finite() && *n >= 0. => Some(*n),
        Value::Int(n) if *n >= 0 => Some(*n as f64),
        _ => None,
    }
}

fn optional<'a>(v: &'a Value, key: &str) -> Option<&'a [Value]> {
    match v.get(key) {
        None => Some(&[]),
        Some(a) => Some(a.as_array()?),
    }
}

impl<'a> Report<'a> {
    pub fn read(completion: Completion<'a>, flight: &Flight) -> Self {
        let (end, report) = match completion {
            Completion::Lost => (End::Lost, None),
            Completion::NotStarted => (End::NotStarted, None),
            Completion::TimedOut(r) => (End::TimedOut, r),
            Completion::Cancelled(r) => (End::Cancelled, r),
            Completion::Report(r) => (End::Completed, Some(r)),
        };
        let mut reply = Self {
            end,
            setup_report: match completion {
                Completion::Report(v) | Completion::TimedOut(Some(v))
                    if flight.words.runner == "vitest" && v.get("notRun").is_none() =>
                {
                    Some(v)
                }
                _ => None,
            },
            loaded: report.and_then(|r| r.get("envLoaded")),
            outage: false,
            splits: false,
            epoch: flight.epoch,
            failure: None,
            files: HashMap::new(),
            environment: HashMap::new(),
        };
        if let Some(v) = report {
            reply.failure = v["failure"].as_js_str().cloned();
            if reply.index(v, flight).is_none() {
                reply.end = End::Invalid;
                reply.files.clear();
            }
        }
        reply
    }

    fn index(&mut self, v: &'a Value, flight: &Flight) -> Option<()> {
        let end = match v["end"].as_str()? {
            "completed" => End::Completed,
            "crashed" => End::Crashed,
            "timed-out" => End::TimedOut,
            _ => return None,
        };
        if self.end == End::Completed || end == End::TimedOut {
            self.end = end;
        }
        milliseconds(&v["durationMs"])?;
        if !matches!(v.get("failure")?, Value::Null | Value::String(_)) {
            return None;
        }
        // A split may still certify the files completed here. Only the missing
        // side is an outage. Do not lose that distinction to a crashed end.
        self.outage = v
            .get("notRun")
            .is_some_and(|r| crate::assembly::remote_reason(r, true));
        // A delivered cut can prevent admission of just one leg. Still index
        // any whole files from the other leg.
        let cut = self.end == End::Cancelled && v["notRun"]["kind"] == "cancelled";
        if !self.outage
            && ((!cut && v.get("notRun").is_some()) || v.get("startupFailure").is_some())
        {
            self.end = End::NotStarted;
            return Some(());
        }
        for s in &flight.files {
            self.files.insert(s.file.clone(), Evidence::default());
        }
        for f in v["completedFiles"].as_array()? {
            let row = self.files.get_mut(&TestFileRef::from_json(f)?)?;
            if row.completed {
                return None;
            }
            row.completed = true;
        }
        for f in optional(v, "withheld")? {
            self.files.get_mut(&TestFileRef::from_json(f)?)?.withheld = true;
        }
        for f in optional(v, "returned")? {
            self.files.get_mut(&TestFileRef::from_json(f)?)?.returned = true;
        }
        for r in v["results"].as_array()? {
            let c = &r["check"];
            let file = TestFileRef::new(c["project"].as_str()?, c["testPath"].as_str()?);
            self.files.get_mut(&file)?.results.push(r);
        }
        for e in v["fileErrors"].as_array()? {
            let errors = e["errors"].as_array()?;
            if errors.is_empty() {
                return None;
            }
            self.row(e)?.errors.extend(errors);
        }
        for r in optional(v, "fileDurations")? {
            if self
                .row(r)?
                .duration
                .replace(milliseconds(&r["durationMs"])?)
                .is_some()
            {
                return None;
            }
        }
        for r in optional(v, "skippedFiles")? {
            r["reason"].as_js_str()?;
            self.row(r)?.skipped = true;
        }
        for r in optional(v, "focused")? {
            self.row(r)?.focused = true;
        }
        for r in optional(v, "observed")? {
            if self.row(r)?.observed.replace(r).is_some() {
                return None;
            }
        }
        for r in optional(v, "environmentObserved")? {
            let project = r["project"].as_str()?;
            if self
                .environment
                .insert(project, r["paths"].as_array()?)
                .is_some()
            {
                return None;
            }
        }
        self.placement(v)
    }

    /// The runner says that SIGKILL ended the process of this file, which no
    /// test of it failed before.
    pub fn killed(&self, file: &TestFileRef) -> bool {
        let row = self.files.get(file);
        row.is_some_and(|row| row.errors.iter().any(|e| e["code"] == "SIGKILL"))
    }

    fn row(&mut self, r: &Value) -> Option<&mut Evidence<'a>> {
        self.files.get_mut(&TestFileRef::from_json(&r["testFile"])?)
    }

    fn placement(&mut self, v: &'a Value) -> Option<()> {
        if v.get("fileRemotes").is_some() {
            for r in optional(v, "fileRemotes")? {
                if self.row(r)?.remote.replace(r["remote"].as_str()?).is_some() {
                    return None;
                }
            }
        } else if let Some(remote) = v.get("remote") {
            for row in self.files.values_mut() {
                row.remote = Some(remote.as_str()?);
            }
        }
        // A different core needs its own key. This engine cannot prove it.
        if v.get("executedCore").is_some() {
            for row in self.files.values_mut() {
                row.unproved = true;
            }
        }
        for r in optional(v, "fileCores")? {
            self.row(r)?.unproved = true;
        }
        for r in optional(v, "remoteRuntimeUnmade")? {
            let row = self.row(r)?;
            // Even an empty list is evidence of execution on a remote.
            let paths = r["paths"].as_array()?;
            if row.unmade.replace(paths).is_some() || paths.iter().any(|p| p.as_str().is_none()) {
                return None;
            }
            if row.remote.is_none() || !paths.is_empty() {
                row.unproved = true;
            }
        }
        Some(())
    }

    /// The words of stable. A lost machine has its own, which are read back.
    pub fn word(&mut self, words: &Words) {
        self.splits = words.splits;
        if let Some(ms) = words.limit.filter(|_| self.end == End::TimedOut) {
            let text = format!("timed out after {} s", ms as f64 / 1000.);
            self.failure = Some(text.into());
        } else if !words.runner.is_empty()
            && !self.outage
            && !matches!(self.end, End::NotStarted | End::Cancelled)
            && let Some(failure) = &self.failure
        {
            let mut text = JsString::from(format!("{}: ", words.runner));
            text.push_js(failure);
            self.failure = Some(text);
        }
    }

    /// `is_setting` checks previous observations; the report also knows
    /// first reads, including those a test rewrote and then removed.
    pub fn loaded(&self, ledger: &Ledger, file: &TestFileRef, p: PathId) -> Option<bool> {
        let name = str::from_utf8(ledger.paths().resolve(p)?).ok()?;
        let hash = self.loaded?.get(name)?;
        let matches = match ledger.hash(p) {
            Content::Present(h) => hash.as_str() == Some(h),
            Content::Absent => *hash == Value::Null,
            Content::Unknown => false,
        };
        if let Some(row) = self.files.get(file)?.observed {
            for field in ["paths", "rewritten", "modules"] {
                if optional(row, field)?
                    .iter()
                    .any(|v| v.as_str() == Some(name))
                {
                    return Some(false);
                }
            }
        }
        Some(matches)
    }

    pub fn has_results(&self) -> bool {
        self.files.values().any(|e| e.completed)
            || self.setup_report.is_some_and(|v| {
                v.get("startupFailure").is_some() || v.get("startedProjects").is_some()
            })
    }

    /// Why so many runs in a row gave no result, with the files this run knows
    /// of, and when the next one may start. The stable's words, but for files
    /// left behind: it saves those. A moved environment names none.
    pub fn refusal(
        &self,
        s: &Selection,
        ledger: &Ledger,
        moved: &HashSet<PathId>,
        epoch: u64,
        rest: &Rest,
        words: &Words,
    ) -> (String, Option<RestCause>) {
        let evidence = self.files.get(&s.file);
        let row = evidence.and_then(|row| row.observed);
        let reported = |field| {
            let paths = row.and_then(|row| row.get(field)?.as_array());
            let paths = paths.into_iter().flatten().filter_map(Value::as_str);
            paths
                .filter(|p| !s.scratch.contains(*p) && !s.left.contains_key(*p))
                .map(str::to_owned)
        };
        let listed = s.listings.moved(&rest.listings).map(|dir| {
            let name = dir.and_then(|dir| ledger.paths().require(dir).ok());
            String::from_utf8_lossy(name.unwrap_or(b".")).into_owned() + "/"
        });
        let inputs = s.inputs.iter();
        let changed: BTreeSet<_> = inputs
            .filter(|&&p| moved.contains(&p) || ledger.moved_at(p).is_none_or(|e| e > epoch))
            .filter_map(|&p| ledger.paths().require(p).ok())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .chain(reported("rewritten"))
            .chain(rest.outside.iter().cloned())
            .collect();
        let head = row.and_then(|row| s.other_head(row));
        let unread: BTreeSet<_> = reported("paths")
            .filter(|p| {
                let id = ledger.paths().lookup(p.as_bytes());
                !row.is_some_and(|row| s.names_git(p, row) || p == ".git" && head.is_some())
                    && id.is_none_or(|id| !s.inputs.contains(&id))
            })
            .collect();
        let (cause, reason, paths) = if let (true, true, Some((what, looks))) =
            (changed.is_empty(), unread.is_empty(), head.clone())
        {
            let looks = looks.into_iter().map(str::to_owned).collect();
            (RestCause::NewReads, what, looks)
        } else if changed.is_empty() && unread.is_empty() && !s.left.is_empty() {
            let left = s.left.values();
            let left = left.map(|own| own.top.to_string_lossy().into_owned());
            (
                RestCause::LeftFiles,
                "left files behind that they had made",
                left.collect(),
            )
        } else if changed.is_empty() && !unread.is_empty() {
            (
                RestCause::NewReads,
                "read paths no earlier run had read",
                unread,
            )
        } else {
            (
                RestCause::ChangedInputs,
                "",
                changed.into_iter().chain(listed).collect(),
            )
        };
        let reason = match (rest.runs, reason) {
            (runs, _) if rest.names => format!(
                "files or folders came or went in the worktree's root, which this test lists, during {runs} runs in a row"
            ),
            (runs, "") => format!("inputs changed during {runs} runs in a row"),
            (runs, what) => format!("{runs} runs in a row {what}"),
        };
        // Whatever else changed, this alone left it without a result.
        let (reason, paths) = match &words.loss {
            Some(why) => {
                let (runs, runner) = (rest.runs, &words.runner);
                let lost = format!("{runs} runs in a row were lost ({runner}: {why})");
                (lost, BTreeSet::new())
            }
            None if words.starved => {
                let runs = rest.runs;
                let ended = format!("{runs} runs in a row ended as the system ran out of memory");
                (ended, BTreeSet::new())
            }
            None => (reason, paths),
        };
        let shown: Vec<_> = paths.iter().take(3).map(String::as_str).collect();
        let named = match paths.len() - shown.len() {
            0 if shown.is_empty() => String::new(),
            0 => format!(" ({})", shown.join(", ")),
            more => format!(" ({} and {more} more)", shown.join(", ")),
        };
        // Lost runs, a moving key and linked folders can settle on their own.
        let cause = (self.end == End::Completed
            && evidence.is_some_and(|e| e.completed)
            && !words.starved
            && words.loss.is_none()
            && rest.outside.is_empty()
            && matches!(rest.next, Next::At(_)))
        .then_some(cause);
        let next = match &rest.next {
            Next::At(until) => {
                if let Retry::Hours(_, hours) = rest.previous.after(cause) {
                    let unit = if hours == 1 { "hour" } else { "hours" };
                    format!("next try in {hours} {unit}; `squeal retry <test file>` runs it now")
                } else {
                    let s = until.div_euclid(1000).rem_euclid(86_400);
                    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
                    format!("next run not before {h:02}:{m:02}:{s:02} UTC")
                }
            }
            Next::Env => "check whether a test or setup writes this file; it runs again after an edit, or when you ask".to_owned(),
            Next::Names => "it runs again after an edit, or when you ask".to_owned(),
            Next::Group { name, commit } => {
                let moment = if *commit {
                    "at the next commit or "
                } else {
                    ""
                };
                format!("it runs again only {moment}when you ask (`squeal run {name}`)")
            }
        };
        (format!("{reason}{named}; {next}"), cause)
    }

    /// The guest proves its files, not its listings. In both cases the run
    /// must itself have named the addition, not only another run of this file.
    pub fn names(&self, s: &Selection, now: &Current, ledger: &Ledger, new: &Grown) -> bool {
        if now.remote.is_none() {
            return true;
        }
        let row = self.files.get(&s.file).and_then(|row| row.observed);
        let read = |key: &str| -> HashSet<_> {
            row.and_then(|row| row[key].as_array())
                .into_iter()
                .flatten()
                .filter_map(|p| ledger.paths().lookup(p.as_str()?.as_bytes()))
                .collect()
        };
        let files = read("paths");
        let dirs = read("directories");
        new.files.iter().all(|p| files.contains(p))
            && new
                .folders
                .iter()
                .all(|(dir, _)| dir.is_some_and(|id| dirs.contains(&id)))
    }

    pub fn seen(&self, file: &TestFileRef) -> String {
        self.files
            .get(file)
            .and_then(|r| r.observed)
            .map_or("none".into(), |v| v.to_string())
    }

    /// The names that this file asked for and that never came while the run
    /// lasted, as the watch says (032-1013). So any reader saw what the key says.
    pub fn never(
        &self,
        s: &Selection,
        ledger: &Ledger,
        launch: Option<&Launch>,
    ) -> HashSet<PathId> {
        let row = self.files.get(&s.file).and_then(|row| row.observed);
        let names = row.and_then(|row| row["paths"].as_array());
        let names = names.into_iter().flatten().filter_map(Value::as_str);
        let id = |p: &str| ledger.paths().lookup(p.as_bytes());
        let absent = |id: &PathId| ledger.hash(*id) == Content::Absent;
        let never = launch.map(|launch| launch.never(names));
        let never = never.into_iter().flatten().filter_map(id);
        never.filter(absent).collect()
    }

    /// 032-1262. From here on, the names that this file itself made on another
    /// machine speak against no result of it, if that machine has new ones each
    /// time: those that it wrote and read, and those below a folder that it wrote
    /// and that its run `before`, at the same key, did not. Without that run it
    /// is none, as the names can be the same next time. No result is saved on
    /// this word: nobody knows what stood there. Returns the folders it wrote.
    pub fn make(
        &mut self,
        file: &TestFileRef,
        ledger: &Ledger,
        before: Option<HashSet<String>>,
    ) -> HashSet<String> {
        let Some(row) = self.files.get_mut(file) else {
            return HashSet::new();
        };
        let Some(seen) = row.observed else {
            return HashSet::new();
        };
        let all = |field| {
            seen.get(field)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        let names = |field| all(field).filter_map(Value::as_str);
        if let Some(before) = before {
            let new: HashSet<_> = names("written").filter(|p| !before.contains(*p)).collect();
            let again: HashSet<_> = names("rewritten").collect();
            let below = |p: &str| {
                let mut dirs = Path::new(p).ancestors().filter_map(Path::to_str);
                dirs.any(|dir| new.contains(dir))
            };
            let here = |p: &str| {
                let id = ledger.paths().lookup(p.as_bytes());
                id.is_some_and(|id| matches!(ledger.hash(id), Content::Present(_)))
            };
            let read = ["paths", "directories", "recursive", "rewritten"];
            let read = read.into_iter().flat_map(names);
            row.made = read
                .filter(|p| (again.contains(p) || below(p)) && !here(p))
                .collect();
        }
        names("written").map(str::to_owned).collect()
    }

    /// Three of the names of `make`.
    pub fn made(&self, file: &TestFileRef) -> Vec<String> {
        let row = self.files.get(file);
        let mut names: Vec<_> = row.into_iter().flat_map(|row| &row.made).collect();
        names.sort();
        names.into_iter().take(3).map(|p| (*p).to_owned()).collect()
    }

    /// 026-111/113. A completed guest file needs its own positive proof,
    /// including when this worktree already has a regular file there.
    fn unmade(
        &self,
        out: &mut FileOutcome,
        s: &Selection,
        now: &Current,
        ledger: &Ledger,
    ) -> Option<String> {
        let row = self.files.get(&s.file)?;
        if s.runtime.created.is_empty()
            || row.remote != s.remote.as_deref()
            || now.remote != s.remote
            || row.unmade.is_some() && !now.guest
        {
            return None;
        }
        let missing: Vec<_> = s
            .runtime
            .created
            .iter()
            .filter_map(|id| {
                let name = str::from_utf8(ledger.paths().resolve(*id)?).ok()?;
                let missing = match row.unmade {
                    Some(paths) => paths.iter().any(|p| p.as_str() == Some(name)),
                    None => now.guest || now.unmade.contains(id),
                };
                missing.then_some(name)
            })
            .collect();
        (!missing.is_empty()).then(|| {
            out.unmade = missing.iter().take(3).map(|p| (*p).to_owned()).collect();
            let mut paths = missing[..missing.len().min(5)].join(", ");
            if missing.len() > 5 {
                paths.push_str(&format!(" and {} more", missing.len() - 5));
            }
            format!("runtime files declared createdByRun were missing or not regular files when the run ended ({paths})")
        })
    }

    pub fn decide(
        &self,
        out: &mut FileOutcome,
        s: &Selection,
        now: &Current,
        ledger: &Ledger,
        previous: &[State],
        roots: &TempRoots,
    ) -> Decision {
        let row = self.files.get(&s.file);
        if row.is_some_and(|r| r.withheld) {
            return Decision::Unstable;
        }
        if row.is_some_and(|r| r.returned) {
            return Decision::Cancelled;
        }
        let Some(row) = row.filter(|r| r.completed) else {
            if self.outage {
                return Decision::Unknown;
            }
            return match self.end {
                End::NotStarted => Decision::NotStarted,
                End::Lost => Decision::Lost,
                End::Cancelled => Decision::Cancelled,
                End::TimedOut if self.splits => Decision::Cancelled,
                End::TimedOut => Decision::TimedOut,
                End::Crashed => Decision::Unknown,
                End::Completed => Decision::Missing,
                End::Invalid => Decision::Invalid,
            };
        };
        if row.focused {
            return Decision::Focused;
        }
        if let Some(reason) = self.unmade(out, s, now, ledger) {
            out.rest(previous, reason, roots);
            return Decision::Unknown;
        }
        if row.unproved || row.remote != s.remote.as_deref() || now.remote != s.remote {
            return Decision::UnprovedRemote;
        }
        let environment = self
            .environment
            .get(s.file.project.as_str())
            .copied()
            .unwrap_or_default();
        // Without a key, what else it read makes no claim false.
        if !now.outside && row.covered(ledger, s, now, self.epoch, environment) != Some(true) {
            return Decision::Unstable;
        }
        if !s.allow_empty && row.results.is_empty() && row.errors.is_empty() && !row.skipped {
            return Decision::Missing;
        }
        if row.project(out, previous, roots).is_none() {
            out.states.clear();
            out.failures.clear();
            return Decision::Invalid;
        }
        // Expansion can add a previously known test that aliases one which ran.
        // Exact duplicates were already rejected; only lone surrogates are lossy.
        if out
            .states
            .iter()
            .any(|s| matches!(&s.check, Check::Test(n) if !n.is_well_formed()))
            && !distinct_checks(&out.states)
        {
            out.states.clear();
            out.failures.clear();
            return Decision::NameCollision;
        }
        out.ignored_computed = now.guest
            && row
                .observed
                .is_some_and(|o| o["ignoredComputed"].as_bool() == Some(true));
        out.remote = now.remote.clone();
        Decision::Accepted
    }
}

impl Evidence<'_> {
    /// A newly observed input needs a new key and another run. A directory
    /// read needs matching keyed observations on both sides of the run, a
    /// recursive one of each directory it can reach too. A guest's tree was
    /// proven before `Report::decide` compared its machine. The run's own
    /// scratch is no input: it says nothing about the key.
    fn covered(
        &self,
        ledger: &Ledger,
        selected: &Selection,
        now: &Current,
        start: u64,
        environment: &[Value],
    ) -> Option<bool> {
        if self.observed.is_none() && environment.is_empty() {
            return Some(true);
        }
        let inputs: HashSet<_> = selected.inputs.iter().copied().collect();
        // A name that nothing had is in the inputs from now on, but the key says
        // nothing of it, so it is the same key.
        let absent = selected.absent(ledger);
        let own = |p: &str| selected.scratch.contains(p) || self.made.contains(p);
        let named = |v: &Value| {
            v.as_str().is_some_and(|p| {
                let id = ledger.paths().lookup(p.as_bytes());
                own(p) || id.is_some_and(|id| inputs.contains(&id) || absent.contains(&id))
            })
        };
        if !environment.iter().all(named) {
            return Some(false);
        }
        let Some(v) = self.observed else {
            return Some(true);
        };
        let held = |dir: &str| selected.listings.covers(&now.listings, ledger, start, dir);
        let tree = |dir| {
            selected
                .listings
                .covers_tree(&now.listings, ledger, start, dir)
        };
        let looked = selected.saw_head(v);
        if v.get("gitLook").is_some() && !looked {
            return Some(false);
        }
        let git = |dir: &str| looked && dir == ".git";
        Some(
            v["paths"]
                .as_array()?
                .iter()
                .all(|p| named(p) || p.as_str().is_some_and(|p| selected.names_git(p, v)))
                && optional(v, "modules")?.iter().all(named)
                && optional(v, "direct")?.iter().all(named)
                && v["directories"].as_array()?.iter().all(|read| {
                    read.as_str()
                        .is_some_and(|dir| own(dir) || git(dir) || held(dir))
                })
                && optional(v, "recursive")?
                    .iter()
                    .all(|read| read.as_str().is_some_and(|dir| own(dir) || tree(dir)))
                && optional(v, "rewritten")?.iter().all(|v| {
                    let folder = |p: &str| selected.unmoved.folders.contains(p) && named(v);
                    let excluded = |p: &str| {
                        ledger
                            .paths()
                            .lookup(p.as_bytes())
                            .is_some_and(|id| selected.runtime.excluded.contains(&id))
                    };
                    v.as_str()
                        .is_some_and(|p| own(p) || folder(p) || excluded(p))
                }),
        )
    }
}

#[cfg(test)]
mod repeated;
