mod follow;
use super::*;
pub(super) use follow::gives_up;
use follow::print;
use std::collections::{HashMap, HashSet};

pub(super) struct File {
    pub file: TestFileRef,
    pub initial: bool,
    pub result: &'static str,
    pub failures: usize,
    /// It rested when it was selected for a checkpoint (032-585). That is its
    /// answer: no run of this request, and later ones change nothing.
    pub rests: bool,
    /// It ran for this request, and no result of it can be saved (032-875).
    pub unsaved: bool,
    key: String,
    prior: Value,
    /// Asked for at this key, and before that at another one.
    asked: bool,
    again: bool,
    /// Its key is of a walk that another worktree made, and this one not yet.
    confirms: bool,
}
pub(super) struct Receipt {
    pub id: String,
    pub queued: usize,
    /// Those that rested as the daemon chose which to queue.
    pub unknown: HashSet<TestFileRef>,
}
pub(super) struct Selection {
    /// The request's revision, and the later one its verdict was read at.
    pub revision: i64,
    pub read: i64,
    pub waiting: bool,
    pub checkpoint: Option<Receipt>,
    pub files: Vec<File>,
    pub unmatched: Vec<String>,
    pub not_run: Vec<String>,
    pub others: Vec<Value>,
    pub omitted: usize,
    /// The runners with no listing, when the verdict was read (003-52).
    pub failed: Option<String>,
    /// Every request but one for listed test files alone. A failed runner's
    /// files may belong to it too (032-1416).
    open: bool,
    covered: HashSet<TestFileRef>,
    /// The inventory that the files were last held against.
    seen: u64,
    /// Somebody writes in this folder, and nothing else holds up the request.
    folder: Option<String>,
}
fn rows(reply: &Value) -> io::Result<&[Value]> {
    let obs = &reply["observation"];
    if obs["ready"].as_bool() != Some(true)
        || obs["conflict"].as_bool() != Some(false)
        || obs["quiet"].as_bool() != Some(false)
    {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    reply["files"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or(io::ErrorKind::InvalidData.into())
}
fn revision(reply: &Value) -> io::Result<i64> {
    reply["observation"]["revision"]
        .as_i64()
        .ok_or(io::ErrorKind::InvalidData.into())
}
fn current(row: &Value) -> bool {
    let k = &row["known"];
    row["current"].as_bool() == Some(true)
        && k["unknown"] == 0
        && ["pass", "fail", "skip"]
            .iter()
            .any(|&s| k[s].as_i64().is_some_and(|n| n > 0))
}
/// The most files without a result that a verdict names.
const NAMED: usize = 10;
impl Selection {
    pub fn new(plan: &Plan, live: &Live, first: &Value) -> io::Result<Self> {
        let revision = revision(first)?;
        let waiting = first["observation"]["awaitingInstall"].as_bool() == Some(true);
        let mut selection = Self {
            revision,
            read: revision,
            waiting,
            checkpoint: None,
            files: vec![],
            unmatched: vec![],
            not_run: vec![],
            others: vec![],
            omitted: 0,
            failed: None,
            open: plan.args.paths.is_empty(),
            covered: HashSet::new(),
            seen: if waiting { 0 } else { print(first)? },
            folder: None,
        };
        if waiting {
            return Ok(selection);
        }
        let mut inventory = vec![];
        for row in rows(first)? {
            let file = TestFileRef::from_json(row).ok_or(io::ErrorKind::InvalidData)?;
            let group = plan
                .policy
                .group_of(&file.project, &file.path.encode_utf16().collect::<Vec<_>>())
                .name
                .to_string();
            inventory.push((file, group, row));
        }
        let cut = narrow::Cut::new(plan, live, revision, &inventory)?;
        selection.unmatched = cut.unmatched;
        selection.not_run = cut.not_run;
        selection.others = cut.others;
        selection.omitted = cut.omitted;
        selection.open |= cut.open;
        for (i, (file, group, row)) in inventory.into_iter().enumerate() {
            let include = match plan.args.mode {
                Mode::All => true,
                Mode::Fast => group == "tests",
                Mode::Slow => group == "slow",
                Mode::Group => {
                    group == plan.args.name
                        && (plan.args.paths.is_empty() || cut.selected.contains(&i))
                }
            };
            if include || cut.reached.contains(&i) {
                selection.covered.insert(file.clone());
            }
            if include {
                selection.files.push(File {
                    file,
                    initial: current(row),
                    rests: false,
                    unsaved: false,
                    key: row["key"]
                        .as_str()
                        .ok_or(io::ErrorKind::InvalidData)?
                        .into(),
                    result: "not-finished",
                    failures: 0,
                    prior: row["known"]["runId"].clone(),
                    asked: !current(row),
                    again: false,
                    confirms: false,
                });
            }
        }
        Ok(selection)
    }
    /// What a group's request asks for.
    pub fn owed(&self) -> Vec<TestFileRef> {
        let owed = self.files.iter().filter(|f| !f.initial);
        owed.map(|f| f.file.clone()).collect()
    }
    /// The daemon chose what to queue later than the read that made this
    /// selection, and a rest can begin or end between the two.
    pub fn admitted(&mut self, receipt: Receipt) {
        for f in &mut self.files {
            f.rests = receipt.unknown.contains(&f.file);
        }
        self.checkpoint = Some(receipt);
    }
    pub fn queued(&self, plan: &Plan) -> usize {
        if let Some(receipt) = &self.checkpoint {
            // Of the files as they are now: one that it queued can be gone.
            let rests = self.files.iter().filter(|f| f.rests).count();
            return receipt.queued.min(self.files.len() - rests);
        }
        self.files
            .iter()
            .filter(|f| plan.args.force || !f.initial)
            .count()
    }
    fn update(&mut self, reply: &Value, force: bool) -> io::Result<()> {
        let mut map = HashMap::new();
        for row in rows(reply)? {
            map.insert(
                TestFileRef::from_json(row).ok_or(io::ErrorKind::InvalidData)?,
                row,
            );
        }
        for f in &mut self.files {
            (f.result, f.failures, f.unsaved) = ("unknown", 0, false);
            f.confirms = false;
            let Some(row) = map.get(&f.file) else {
                continue;
            };
            if f.rests || row["key"] != f.key.as_str() {
                continue;
            }
            f.confirms = row["unconfirmed"].as_bool() == Some(true);
            if f.confirms && current(row) && !force {
                f.result = "not-finished";
            } else if current(row) && (!force || f.prior != row["known"]["runId"]) {
                f.failures = row["known"]["fail"]
                    .as_i64()
                    .ok_or(io::ErrorKind::InvalidData)? as usize;
                f.result = if f.failures > 0 { "failed" } else { "passed" };
            } else {
                let known = &row["known"];
                f.unsaved = known["unsaved"].as_bool() == Some(true) && f.prior != known["runId"];
                let waits = matches!(row["phase"].as_str(), Some("queued" | "running"));
                // Its failure is told, and that is the answer. The runs after it only
                // look whether it can be saved, if nothing has changed (032-1333). Else
                // it is one once the daemon plans no other run.
                if f.unsaved
                    && (known["stands"].as_bool() == Some(true) || row["phase"] == "unknown")
                    && let Some(n @ 1..) = known["fail"].as_i64()
                {
                    (f.failures, f.result) = (n as usize, "failed");
                } else if waits {
                    (f.result, f.unsaved) = ("not-finished", false);
                }
            }
        }
        if self.checkpoint.is_none() {
            self.wait_for_folders(&map);
        }
        Ok(())
    }
    pub fn wait(&mut self, plan: &Plan, live: &Live) -> (String, u8) {
        if self.waiting && self.checkpoint.is_none() {
            let how = live
                .install_command()
                .map_or_else(String::new, |c| format!("; `{c}` installs them"));
            let which = if plan.args.paths.is_empty() {
                "the group's test files"
            } else {
                "the selected test files"
            };
            let revision = self.revision;
            let why = format!(
                "the deadline passed at revision {revision} while no dependencies are installed in this worktree, so Squeal runs none of {which} before the dependencies are installed{how}"
            );
            return (why, 3);
        }
        if let Some(none) = self.none(plan) {
            return none;
        }
        let mut confirm = false;
        // Why the checkpoint ended without a verdict.
        let mut ended = None;
        if let Some(receipt) = &self.checkpoint {
            let fast = plan.args.mode == Mode::Fast;
            let rests = self.files.iter().any(|f| f.rests);
            match live.wait_checkpoint(&receipt.id, self.revision, (fast, rests), &mut self.folder)
            {
                Ok(why) => ended = why,
                Err(e) => {
                    let late = e.kind() == io::ErrorKind::TimedOut && !serving::is_busy(&e);
                    let why = if late {
                        let folder = self.folder.as_deref().map(follow::writes_in);
                        let folder = folder.map_or_else(String::new, |why| format!("; {why}"));
                        format!(
                            "the deadline passed before every test file had a result at its present inputs{folder}; the checkpoint goes on in the daemon"
                        )
                    } else {
                        e.to_string()
                    };
                    return (why, 3);
                }
            }
            confirm = true;
        }
        let since = Instant::now();
        loop {
            let reply = match live.inventory(confirm) {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::TimedOut => break,
                // A revision landed between two pages. It is judged when read whole.
                Err(e) if live::moved(&e) => {
                    if live.pause().is_err() {
                        break;
                    }
                    continue;
                }
                Err(e) => return (format!("the daemon stopped or did not answer: {e}"), 3),
            };
            if reply["observation"]["awaitingInstall"].as_bool() == Some(true) {
                let reason = "no dependencies are installed in this worktree";
                return (ended.unwrap_or_else(|| reason.into()), 3);
            }
            if reply["observation"]["held"].as_bool() == Some(true) {
                return (
                    "validation is on hold; queued files run when the hold ends".into(),
                    3,
                );
            }
            // Only a published inventory can say what a later revision moved.
            if rows(&reply).is_ok()
                && let Ok(rev) = revision(&reply)
            {
                if print(&reply).is_ok_and(|now| now != self.seen) {
                    match self.follow(plan, live, &reply) {
                        Ok(true) => (),
                        Ok(false) => return self.moved(rev),
                        // Yet another revision landed under this look, or its
                        // first runs are still being saved.
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                || live.revision().is_ok_and(|now| now != rev) =>
                        {
                            if live.pause().is_err() {
                                break;
                            }
                            continue;
                        }
                        Err(e) => {
                            let (why, code) = self.moved(rev);
                            return (format!("{why}, and its files were not read: {e}"), code);
                        }
                    }
                }
                self.read = rev;
                if let Some(none) = self.none(plan) {
                    return none;
                }
            }
            let read = self.update(&reply, plan.args.force).is_ok();
            if read && self.checkpoint.is_none() {
                match self.ask(live, &reply) {
                    Ok(false) => (),
                    Ok(true) => confirm = false,
                    // A file can leave between the look and the question.
                    Err(e) if e.kind() == io::ErrorKind::TimedOut => break,
                    Err(_) if live.revision().is_ok_and(|now| now != self.read) => {
                        if live.pause().is_err() {
                            break;
                        }
                        continue;
                    }
                    Err(e) => return (format!("the daemon stopped or did not answer: {e}"), 3),
                }
            }
            if read && self.files.iter().all(|f| f.result != "not-finished") {
                if confirm {
                    // Whoever gave the files their results, it did not.
                    if let Some(why) = &ended
                        && self
                            .files
                            .iter()
                            .all(|f| f.result != "unknown" && !f.unsaved)
                    {
                        return (why.clone(), 3);
                    }
                    self.failed = failed_runner::why(&plan.root, &reply["observation"]);
                    return self.verdict(plan, live);
                }
                confirm = true;
                continue;
            }
            confirm = false;
            self.confirm(live);
            if let Some(folder) = &self.folder
                && live.gives_up(since)
            {
                return (gives_up(folder), 3);
            }
            if live.rest(since).is_err() {
                break;
            }
        }
        if let Some(why) = ended {
            return (why, 3);
        }
        let pending = self
            .files
            .iter()
            .filter(|f| f.result == "not-finished")
            .map(|f| f.file.path.as_str())
            .collect::<Vec<_>>();
        (
            format!(
                "the deadline passed with {} pending at revision {}; the request goes on in the daemon: {}",
                plural(pending.len(), "test file"),
                self.read,
                pending.join(", ")
            ),
            3,
        )
    }
    /// Why a group's request has nothing to wait for.
    fn none(&self, plan: &Plan) -> Option<(String, u8)> {
        if !self.files.is_empty() || plan.args.mode != Mode::Group {
            return None;
        }
        let why = if plan.args.paths.is_empty() {
            let read = self.read;
            format!("the group has no listed test files at revision {read}")
        } else {
            "these paths select none".into()
        };
        Some((why, 3))
    }
    fn moved(&mut self, rev: i64) -> (String, u8) {
        for f in &mut self.files {
            f.result = "unknown";
        }
        self.read = self.revision;
        (
            format!(
                "revision {rev} was recorded after the request's revision {}",
                self.revision
            ),
            3,
        )
    }
    fn verdict(&self, plan: &Plan, live: &Live) -> (String, u8) {
        let n = self.files.len();
        let rev = self.read;
        let failures: usize = self.files.iter().map(|f| f.failures).sum();
        let without = |f: &&File| f.result == "unknown" || f.unsaved;
        let unknown = self.files.iter().filter(without);
        let count = unknown.clone().count();
        if count > 0 {
            // Those that ran and keep no result hide no failure.
            let failed =
                failures > 0 && plan.args.mode != Mode::Slow && unknown.clone().all(|f| f.unsaved);
            let mut line = if failed {
                format!(
                    "ended at revision {rev} with {}; {} without a saved result:",
                    plural(failures, "known failure"),
                    plural(count, "test file")
                )
            } else {
                format!(
                    "{} without a current result at revision {rev} ({count} unknown):",
                    plural(count, "test file")
                )
            };
            for f in unknown.take(NAMED) {
                line += &format!("\n  {}", f.file.path);
                if f.unsaved && f.failures > 0 {
                    line += &format!(": {} in this run", plural(f.failures, "failure"));
                }
                if let Some(why) = live.reason(&f.file) {
                    line += &format!(": {why}");
                }
            }
            if count > NAMED {
                line += &format!("\n  and {} more", count - NAMED);
            }
            return (line, if failed { 1 } else { 3 });
        }
        let projects = self.files.iter().map(|f| f.file.project.as_str()).collect();
        let setups = match live.broken_setups(&projects) {
            Ok(n) => n,
            Err(e) => return (format!("its global setups were not read: {e}"), 3),
        };
        let (tests, failures) = (failures, failures + setups);
        if failures == 0 && !self.not_run.is_empty() {
            return (
                "the selected files cannot give a verdict for an unlisted test file".into(),
                3,
            );
        }
        if failures == 0 && !self.unmatched.is_empty() {
            let failed = self.failed.iter().map(|why| format!("; {why}"));
            return (self.unmatched_text() + &failed.collect::<String>(), 3);
        }
        let outcome = if failures == 0 {
            "no known failures".to_owned()
        } else {
            format!(
                "{}: {}",
                plural(failures, "known failure"),
                [(tests, "test"), (setups, "global setup")]
                    .iter()
                    .filter(|(n, _)| *n > 0)
                    .map(|(n, what)| plural(*n, what))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let queued = self.queued(plan);
        let counts = if plan.args.mode == Mode::Group {
            format!("{queued} queued by this request")
        } else {
            format!("{} already current, {queued} run now", n - queued)
        };
        let nothing = if self.unmatched.is_empty() {
            String::new()
        } else {
            format!("; {}", self.unmatched_text())
        };
        let read = format!("{outcome}; {}, {counts}{nothing}", plural(n, "test file"));
        if let Some(why) = self.failed.as_ref().filter(|_| self.open) {
            let line =
                format!("not complete at revision {rev}: {why}; from the other runners: {read}");
            return (
                line,
                if failures > 0 && plan.args.mode != Mode::Slow {
                    1
                } else {
                    3
                },
            );
        }
        (
            format!("completed at revision {rev}: {read}"),
            // A slow-only wait reports news, not a pass/fail verdict (005 D1).
            u8::from(plan.args.mode != Mode::Slow && failures > 0),
        )
    }
    pub fn unmatched_text(&self) -> String {
        format!(
            "{} {} no test file of any group",
            self.unmatched.join(", "),
            if self.unmatched.len() == 1 {
                "selects"
            } else {
                "select"
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 032-585. The inventory said that `a` rests and `b` does not. Both changed
    /// before the daemon chose what to queue.
    #[test]
    fn a_rest_that_ends_or_begins_before_the_admission_counts_each_file_once() {
        let file = |path: &str, rests| File {
            file: TestFileRef::new("app", path),
            initial: false,
            result: "not-finished",
            failures: 0,
            rests,
            unsaved: false,
            key: "k".into(),
            prior: Value::Null,
            asked: !rests,
            again: false,
            confirms: false,
        };
        let mut s = Selection {
            waiting: false,
            revision: 1,
            read: 1,
            checkpoint: None,
            files: vec![file("a", true), file("b", false)],
            unmatched: vec![],
            not_run: vec![],
            others: vec![],
            omitted: 0,
            failed: None,
            open: false,
            covered: HashSet::new(),
            seen: 0,
            folder: None,
        };
        s.admitted(Receipt {
            id: "id".into(),
            queued: 1,
            unknown: [TestFileRef::new("app", "b")].into(),
        });
        let rests: Vec<_> = s.files.iter().map(|f| f.rests).collect();
        assert_eq!(rests, [false, true]);
    }
}
