//! Group an ordered RunReport once. Completion, not mere presence of a
//! result (or a file-ended event), is the adapter's completion certificate.
use super::*;
use squeal_json::JsString;

pub(super) struct Report<'a> {
    pub end: End,
    pub outage: bool,
    epoch: u64,
    pub failure: Option<JsString>,
    files: HashMap<TestFileRef, Evidence<'a>>,
    environment: HashMap<&'a str, &'a [Value]>,
}

#[derive(Default)]
pub(super) struct Evidence<'a> {
    completed: bool,
    withheld: bool,
    focused: bool,
    unproved: bool,
    remote: Option<&'a str>,
    observed: Option<&'a Value>,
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
            outage: false,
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
        self.outage = v.get("notRun").is_some_and(crate::assembly::heals);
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
            if row.remote.is_none() || !r["paths"].as_array()?.is_empty() {
                row.unproved = true;
            }
        }
        Some(())
    }

    pub fn has_results(&self) -> bool {
        self.files.values().any(|e| e.completed)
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
        let Some(row) = row.filter(|r| r.completed) else {
            if self.outage {
                return Decision::Unknown;
            }
            return match self.end {
                End::NotStarted => Decision::NotStarted,
                End::Lost => Decision::Lost,
                End::Cancelled => Decision::Cancelled,
                End::TimedOut => Decision::TimedOut,
                End::Crashed => Decision::Unknown,
                End::Completed => Decision::Missing,
                End::Invalid => Decision::Invalid,
            };
        };
        if row.focused {
            return Decision::Focused;
        }
        if row.unproved || row.remote != s.remote.as_deref() || now.remote != s.remote {
            return Decision::UnprovedRemote;
        }
        let environment = self
            .environment
            .get(s.file.project.as_str())
            .copied()
            .unwrap_or_default();
        if row.covered(ledger, s, now, self.epoch, environment) != Some(true) {
            return Decision::Unstable;
        }
        if row.results.is_empty() && row.errors.is_empty() && !row.skipped {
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
        out.remote = now.remote.clone();
        Decision::Accepted
    }
}

impl Evidence<'_> {
    /// A newly observed input needs a new key and another run. A directory
    /// read needs matching keyed observations on both sides of the run, a
    /// recursive one of each directory it can reach too. A guest's tree was
    /// proven before `Report::decide` compared its machine.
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
        let named = |v: &Value| {
            v.as_str()
                .and_then(|p| ledger.paths().lookup(p.as_bytes()))
                .is_some_and(|p| inputs.contains(&p))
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
        Some(
            v["paths"].as_array()?.iter().all(named)
                && optional(v, "modules")?.iter().all(named)
                && optional(v, "direct")?.iter().all(named)
                && v["directories"]
                    .as_array()?
                    .iter()
                    .all(|read| read.as_str().is_some_and(held))
                && optional(v, "recursive")?
                    .iter()
                    .all(|read| read.as_str().is_some_and(tree))
                && optional(v, "rewritten")?.is_empty(),
        )
    }
}
