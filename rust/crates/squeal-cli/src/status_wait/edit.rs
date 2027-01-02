//! The edit window is registration-local. Freeze the consumer's lower bound
//! before Refresh and its upper bound at Refresh. Only a whole, proved list
//! can say that the window is empty. No path, request or run is inferred
//! from a test file's name or from its revision alone.
use super::*;
use squeal_store::{
    Snapshot, StoreError, StoreKind,
    repos::{self, TestFileRef},
};
use std::collections::{BTreeSet, HashMap, HashSet};
mod news;

/// Whether a wait without a name holds until the imports of every test file are
/// confirmed since the start, and until what turned out different has run
/// (032-1425). Without it the wait says how many are not, and ends.
const HOLDS_FOR_LISTS: bool = false;

pub(super) struct Window {
    seq: i64,
    heard: i64,
    through: Option<i64>,
    start: news::Start,
    // If a later edit opens a fresh move after the last result, the earlier
    // one is still this wait's for news but the later one cannot hold it.
    seen: HashMap<TestFileRef, i64>,
    /// They had their result by an import list that was not confirmed.
    lists: HashSet<(String, String)>,
}

fn heard(db: &Snapshot<'_>, id: &str, io: &Io<'_>) -> Result<i64, StoreError> {
    let mut revision = repos::latest_revision(db, id)?.map_or(0, |r| r.number);
    let shell = repos::wait_consumer(io.env);
    let Some(session) = shell.session else {
        return Ok(revision);
    };
    if let Some(raw) = db.meta(&format!("revision-told:{id}"))?
        && let Ok(slots) = squeal_json::parse(&raw)
    {
        for record in repos::consumers(db, id)? {
            let c = record.consumer;
            if c.session_id == session
                && shell.agent.as_ref().is_none_or(|a| a == &c.agent_id)
                && let Some(n) = slots.get(&repos::slot(&c)).and_then(Value::as_i64)
            {
                revision = revision.min(n);
            }
        }
    }
    Ok(revision)
}

pub(super) struct Report {
    pub since: i64,
    pub files: i64,
    pub pending: i64,
    pub transitions: i64,
    pub other: i64,
    pub groups: Vec<String>,
    /// Results that the wait holds for as their import list is open, or was
    /// another one and the test runs again.
    pub lists: i64,
    /// Transitions in test files whose import list was another one.
    pub corrected: i64,
}

impl Window {
    pub fn begin(store: &Store, io: &Io<'_>, live: &Live, end: Instant) -> Option<Self> {
        let first = live.status(false, end).ok()?;
        let (heard, start) = squeal_store::read(&store.paths.store, StoreKind::Main, |db| {
            Ok((heard(db, &store.id, io)?, news::Start::read(db, store)?))
        })
        .ok()?;
        Some(Self {
            seq: n(&first["editSeq"]),
            heard,
            through: None,
            start,
            seen: HashMap::new(),
            lists: HashSet::new(),
        })
    }

    pub fn capture(&mut self, obs: &Value) {
        if let Some(revision) = obs["revision"].as_i64() {
            self.through.get_or_insert(revision);
        }
    }

    pub fn report(
        &mut self,
        phases: &phases::Phases,
        store: &Store,
        selection: &Selection,
    ) -> Option<Report> {
        let through = self.through?;
        let mut moves = Vec::new();
        let mut unseen = HashSet::new();
        let mut since = self.heard.saturating_add(1);
        let mut files = HashSet::new();
        for (file, m) in &phases.moves {
            if let Some(&first) = self.seen.get(file) {
                files.insert(file);
                since = since.min(first);
            } else if m.dropped_through > self.seq {
                return None;
            }
            // Resolution after we started still counts as our news, even
            // when a later move overtook the very first page. Only the open
            // stretch can hold the wait, never a later run after resolution.
            let prior = m
                .prior
                .iter()
                .map(|&[first, last, seq]| (first, last, Some(seq)));
            for (first, last, closed) in prior.chain([(m.first, m.last, m.closed)]) {
                if first > through || closed.is_some_and(|seq| seq <= self.seq) {
                    continue;
                }
                if !m.lane {
                    unseen.insert(first);
                    if last <= through {
                        unseen.insert(last);
                    }
                }
                moves.push((file, m, [first, last], closed.is_none()));
            }
        }
        let mut pending = 0;
        let mut groups = BTreeSet::new();
        for (file, m, revisions, open) in moves {
            let Some(first) = revisions
                .into_iter()
                .find(|r| *r <= through && (*r > self.heard || unseen.contains(r)))
            else {
                continue;
            };
            since = since.min(first);
            self.seen.entry(file.clone()).or_insert(first);
            files.insert(file);
            if open {
                if !m.lane && m.pending {
                    pending += 1;
                }
                if !m.pending
                    && let Some(group) = &m.request
                {
                    groups.insert(group.clone());
                }
            }
        }
        let changes = self.start.changes(store, selection)?;
        let own = changes.iter().filter(|f| files.contains(*f)).count();
        let (mut lists, mut corrected) = (0, 0);
        if HOLDS_FOR_LISTS {
            lists = phases.lists(&mut self.lists);
            let corrects = |f: &&TestFileRef| {
                !files.contains(*f) && self.lists.contains(&(f.project.clone(), f.path.clone()))
            };
            corrected = changes.iter().filter(corrects).count();
        }
        Some(Report {
            since: if files.is_empty() { self.heard } else { since },
            files: files.len() as i64,
            pending,
            transitions: own as i64,
            other: (changes.len() - own - corrected) as i64,
            lists,
            corrected: corrected as i64,
            groups: groups.into_iter().collect(),
        })
    }
}

pub(super) fn nothing_runs(status: &Value) -> bool {
    let files = &status["testFileCounts"];
    let phases = &status["testFilesByPhase"];
    let tests = &status["testsByPhase"];
    status["daemon"]["state"] == "alive"
        && status["daemon"]["stopping"].is_null()
        // It is tried again, and then its files run.
        && list(&status["failedRunners"]).is_empty()
        && !yes(&status["awaitingInstall"])
        && list(&status["holds"]).is_empty()
        && (status["checkpoint"].is_null() || yes(&status["checkpoint"]["owed"]))
        && n(&phases["running"])
            + n(&phases["queued"])
            + n(&tests["running"])
            + n(&tests["queued"])
            + n(&files["stale"])
            == 0
        && n(&phases["onRequest"]) + n(&files["unknown"]) > 0
}

impl Report {
    pub fn payload(&self) -> Value {
        let mut payload = object! {"since"=>self.since, "testFiles"=>self.files, "pending"=>self.pending, "otherTransitions"=>self.other};
        if !self.groups.is_empty() {
            insert(&mut payload, "onRequestGroups", self.groups.clone());
        }
        payload
    }
    pub fn line(&self, status: &Value, outcome: &str, after: &str) -> String {
        use squeal_text::words::plural;
        let rev = n(&status["revision"]);
        let edits = format!("the edits since revision {} affect", self.since);
        let files = format!("{} {edits}", plural(self.files as f64, "test file"));
        let mut line = match outcome {
            "news" if self.transitions == 0 => format!(
                "Returned on news: {} in test files that import something else than Squeal had saved, at revision {rev} {after}",
                plural(self.corrected as f64, "transition")
            ),
            "news" => format!(
                "Returned on news: {} in the {files}, at revision {rev} {after}",
                plural(self.transitions as f64, "transition")
            ),
            "quiet" => {
                let quiet = match self.files {
                    0 if list(&status["failedRunners"]).is_empty() => {
                        format!("{edits} no test file")
                    }
                    0 => format!("{edits} no test file of the runners that can list"),
                    1 => format!("the {files} is not pending"),
                    _ => format!("none of the {files} is pending"),
                };
                let mut line = format!("Returned on quiet: {quiet}, at revision {rev} {after}");
                if n(&status["testFileCounts"]["pending"]) > 0
                    || !list(&status["outstanding"]).is_empty()
                {
                    line += "; this wait does not hold for the rest of the worktree";
                }
                let waits = n(&status["testFilesByPhase"]["onRequest"]);
                if waits > 0 && nothing_runs(status) {
                    line += &format!(
                        "; nothing more runs by itself; {} {} for a request",
                        plural(waits as f64, "test file"),
                        if waits == 1 { "waits" } else { "wait" }
                    );
                }
                line
            }
            _ => format!(
                "Returned on timeout {after}: {} of the {files} pending at revision {rev}",
                self.pending
            ),
        };
        if self.other > 0 {
            line += &format!(
                "; {} of other checks",
                plural(self.other as f64, "transition")
            );
        }
        line
    }
}
