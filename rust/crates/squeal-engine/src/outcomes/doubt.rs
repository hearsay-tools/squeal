//! 032-1318. A test that fails writes a picture, a trace or a log into a folder
//! that Git ignores, or a file anywhere that Git does not track and that it loads
//! then. That is an input in doubt, so such a run gives no result.
//! Its failures are told all the same, at no key. What else it says is not: a
//! pass can rest on a file that somebody else has changed since.
use super::*;

const REASON: &str =
    "this run looked at files that it may have written itself: only its failures count";

/// What of a run's reads the run can have written itself.
#[derive(Default)]
pub(super) struct Doubt {
    names: HashSet<String>,
    /// Those of them that the test's own process is not seen to have written, or
    /// that it listed: somebody else can have changed them meanwhile (032-1333).
    others: HashSet<String>,
    /// These names count as the run's own now.
    pub aside: bool,
}

/// What moved during a run that told a failure, and that failure.
pub(super) struct Moving {
    names: HashSet<PathId>,
    fails: Vec<(Check, Option<squeal_json::JsString>)>,
}

impl Moving {
    /// The run before this one said the same, and the same names moved during it: so
    /// each run moves them, by a program that it starts (032-1333).
    pub fn again(&self, last: &Self) -> bool {
        !self.names.is_empty() && self.names.is_subset(&last.names) && self.fails == last.fails
    }
}

fn strings<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    let items = row.get(field).and_then(Value::as_array);
    items.into_iter().flatten().filter_map(Value::as_str)
}

/// The files of this report with a failure.
fn failed(report: &Value) -> HashSet<TestFileRef> {
    let rows = |field| {
        let rows = report.get(field).and_then(Value::as_array);
        rows.into_iter().flatten()
    };
    let checks = rows("results").filter(|r| r["outcome"].as_str() == Some("fail"));
    let checks = checks.filter_map(|r| {
        let check = &r["check"];
        let (project, path) = (check["project"].as_str()?, check["testPath"].as_str()?);
        Some(TestFileRef::new(project, path))
    });
    let errors = rows("fileErrors").filter_map(|r| TestFileRef::from_json(&r["testFile"]));
    checks.chain(errors).collect()
}

impl Doubt {
    pub fn has(&self, name: &str) -> bool {
        self.aside && self.names.contains(name)
    }

    /// `keyed`: whether the run's key had this name.
    fn new(row: &Value, names: HashSet<String>, keyed: impl Fn(&str) -> bool) -> Self {
        let all = |fields: &[&str]| {
            let all = fields.iter().flat_map(|field| strings(row, field));
            all.collect::<HashSet<_>>()
        };
        let own = all(&["rewritten", "made", "unlisted"]);
        let listed = all(&["directories", "recursive"]);
        // It wrote this one and asked for it, and nobody saw which was first (032-1324).
        let first = all(&["verifiedScratch"]);
        let asked = all(&["rewritten"]);
        let old = |p| asked.contains(p) && !first.contains(p) && keyed(p);
        let others = names.iter().map(String::as_str);
        let others = others.filter(|p| !own.contains(p) || listed.contains(p) || old(p));
        Self {
            others: others.map(str::to_owned).collect(),
            names,
            aside: false,
        }
    }

    /// A file that the test's own process wrote and that Git does not track, code
    /// too (032-1196). Else names that Git ignores: a file below a folder that the
    /// run wrote, or a folder that it listed or made. Of a folder nobody can
    /// tell who wrote in it: a helper process says nothing.
    fn of(
        row: &Value,
        s: &Selection,
        ledger: &Ledger,
        ignores: impl Fn(&str) -> bool,
        tracks: impl Fn(PathId, &str) -> bool,
        loads: impl Fn(&str) -> bool,
    ) -> HashSet<String> {
        let name = |id: PathId| str::from_utf8(ledger.paths().resolve(id)?).ok();
        let fields = ["directories", "recursive", "unlisted", "made"];
        let folders = fields.into_iter().flat_map(|field| strings(row, field));
        let folders: HashSet<_> = folders.collect();
        // `written` leaves out a file that the run only wrote and read back.
        let own = strings(row, "rewritten").filter(|p| !folders.contains(p));
        let own = own.filter_map(|p| Path::new(p).parent());
        let written = strings(row, "written").map(Path::new).chain(own);
        let written: HashSet<_> = written.filter(|dir| *dir != Path::new("")).collect();
        let below = |p: &&str| {
            let mut above = Path::new(p).ancestors().skip(1);
            !written.is_empty() && above.any(|dir| written.contains(dir))
        };
        let own = strings(row, "rewritten").filter(|p| {
            let id = ledger.paths().lookup(p.as_bytes());
            let own = *p != s.file.path && !folders.contains(p);
            own && id.is_some_and(|id| !tracks(id, p))
        });
        let own: Vec<_> = own.collect();
        let fields = ["paths", "rewritten"].into_iter();
        let files = fields.flat_map(|field| strings(row, field));
        let files = files.chain(s.inputs.iter().filter_map(|&id| name(id)));
        // Code is never in doubt, also if no key had it before. Some runners
        // report it only as a path.
        let code = ["modules", "direct"].into_iter();
        let code: HashSet<_> = code.flat_map(|field| strings(row, field)).collect();
        let files = files.filter(|p| !code.contains(p) && !loads(p));
        let keyed = s.listings.folders().filter_map(|dir| name(dir?));
        let all = files.filter(below).chain(folders).chain(keyed);
        let all = all.filter(|p| ignores(p)).chain(own);
        all.map(str::to_owned).collect()
    }
}

impl Outcomes {
    /// Call before `finish`, after the pass that closed the run. `ignores`: what
    /// Git ignored in that pass. `tracks`: what it tracked. `loads`: whether a path
    /// that this runner only reports as read is code.
    pub(crate) fn doubt(
        &mut self,
        seq: u64,
        ledger: &Ledger,
        report: Option<&Value>,
        ignores: impl Fn(&str) -> bool,
        tracks: impl Fn(PathId, &str) -> bool,
        loads: impl Fn(&str) -> bool,
    ) {
        let (Some(flight), Some(report)) = (self.active.get_mut(&seq), report) else {
            return;
        };
        let failed = failed(report);
        let rows = report.get("observed").and_then(Value::as_array);
        for row in rows.into_iter().flatten() {
            let Some(file) = TestFileRef::from_json(&row["testFile"]) else {
                continue;
            };
            if failed.contains(&file)
                && let Some(s) = flight.files.iter_mut().find(|s| s.file == file)
            {
                let keyed = |p: &str| {
                    let id = ledger.paths().lookup(p.as_bytes());
                    id.is_some_and(|id| s.inputs.contains(&id))
                };
                let names = Doubt::of(row, s, ledger, &ignores, &tracks, &loads);
                s.doubt = Doubt::new(row, names, keyed);
            }
        }
    }
}

impl FileOutcome {
    /// Keep the failures alone. No pass, skip or missing test of this run says
    /// that an earlier failure is gone.
    pub(super) fn only_failures(&mut self, previous: &[State]) {
        let unknown = |s: &State| State {
            check: s.check.clone(),
            outcome: Outcome::Unknown,
            duration_ms: None,
            location: s.location.clone(),
            summary: Some(REASON.into()),
            fingerprint: None,
        };
        for s in &mut self.states {
            if s.outcome != Outcome::Fail {
                *s = unknown(s);
            }
        }
        let here: HashSet<_> = self.states.iter().map(|s| s.check.clone()).collect();
        let gone = previous.iter().filter(|s| !here.contains(&s.check));
        self.states.extend(gone.map(unknown));
    }
}

impl Selection {
    /// The names in doubt that are not seen to be the test's own writes and that moved
    /// during the run. None if one is new to the key: nobody knows what it was before.
    pub(super) fn moving(
        &self,
        now: &Current,
        ledger: &Ledger,
        states: &[State],
        stood: impl Fn(PathId) -> bool,
    ) -> Option<Moving> {
        let folders: HashSet<_> = self.listings.folders().collect();
        let listed: HashSet<_> = self.listings.moved_to(&now.listings).collect();
        let mut names = HashSet::new();
        for name in &self.doubt.others {
            let id = ledger.paths().lookup(name.as_bytes())?;
            let file = self.inputs.contains(&id);
            if !file && !folders.contains(&Some(id)) {
                return None;
            }
            if file && !stood(id) || listed.contains(&Some(id)) {
                names.insert(id);
            }
        }
        let fails = states.iter().filter(|s| s.outcome == Outcome::Fail);
        let fails = fails.map(|s| (s.check.clone(), s.fingerprint.clone()));
        Some(Moving {
            names,
            fails: fails.collect(),
        })
    }

    /// Leave the names in doubt out of both keys, or put them back. `own`: only
    /// those that the test wrote itself.
    pub(super) fn set_aside(
        &mut self,
        now: &Current,
        ledger: &Ledger,
        own: bool,
    ) -> Option<(Before, Current)> {
        let names = (self.doubt.names.iter()).filter(|p| !own || !self.doubt.others.contains(*p));
        let mut names = names.peekable();
        names.peek()?;
        let ids = names.filter_map(|p| ledger.paths().lookup(p.as_bytes()));
        let ids: HashSet<_> = ids.collect();
        let rest = |inputs: &[PathId]| {
            inputs
                .iter()
                .copied()
                .filter(|p| !ids.contains(p))
                .collect()
        };
        let now = now.without(rest(&now.inputs), now.listings.without(&ids));
        let inputs = rest(&self.inputs);
        let inputs = std::mem::replace(&mut self.inputs, inputs);
        let listings = self.listings.without(&ids);
        let listings = std::mem::replace(&mut self.listings, listings);
        self.doubt.aside = true;
        Some(((inputs, listings), now))
    }

    pub(super) fn put_back(&mut self, before: Before) {
        (self.inputs, self.listings) = before;
        self.doubt.aside = false;
    }
}
