use super::*;
use std::collections::{HashMap, HashSet};

pub(super) struct File {
    pub file: TestFileRef,
    pub initial: bool,
    pub result: &'static str,
    pub failures: usize,
    key: String,
    prior: Value,
}
pub(super) struct Selection {
    pub revision: i64,
    pub files: Vec<File>,
    pub unmatched: Vec<String>,
    pub others: Vec<Value>,
    pub omitted: usize,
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
impl Selection {
    pub fn new(plan: &Plan, live: &Live, first: &Value) -> io::Result<Self> {
        let revision = revision(first)?;
        let mut selection = Self {
            revision,
            files: vec![],
            unmatched: vec![],
            others: vec![],
            omitted: 0,
        };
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
        let mut chosen = HashSet::new();
        let mut other: Vec<(String, HashSet<usize>, Vec<String>)> = Vec::new();
        for path in &plan.args.paths {
            let direct = inventory.iter().any(|(f, _, _)| f.path == *path);
            let mut reached = HashSet::new();
            if direct {
                reached.insert(path.to_owned());
            } else {
                let reply = live.checkpoint(Some(path), false)?;
                if reply["revision"] != revision {
                    return Err(io::Error::other("revision changed during selection"));
                }
                for name in reply["tests"]
                    .as_array()
                    .ok_or(io::ErrorKind::InvalidData)?
                {
                    reached.insert(name.as_str().ok_or(io::ErrorKind::InvalidData)?.to_owned());
                }
            }
            if reached.is_empty() {
                selection.unmatched.push(path.clone());
            }
            for (i, (f, group, _)) in inventory.iter().enumerate() {
                if !reached.contains(&f.path) {
                    continue;
                }
                if *group == plan.args.name {
                    chosen.insert(i);
                    continue;
                }
                let index = other
                    .iter()
                    .position(|(g, _, _)| g == group)
                    .unwrap_or_else(|| {
                        other.push((group.clone(), HashSet::new(), vec![]));
                        other.len() - 1
                    });
                let (_, files, paths) = &mut other[index];
                files.insert(i);
                if !paths.contains(path) {
                    paths.push(path.clone());
                }
            }
        }
        selection.others=other.into_iter().map(|(group,files,paths)|object!{"group"=>group,"files"=>files.len() as i64,"paths"=>paths}).collect();
        for (i, (file, group, row)) in inventory.into_iter().enumerate() {
            let include = match plan.args.mode {
                Mode::All => true,
                Mode::Fast => group == "tests",
                Mode::Slow => group == "slow",
                Mode::Group => {
                    group == plan.args.name && (plan.args.paths.is_empty() || chosen.contains(&i))
                }
            };
            if include {
                selection.files.push(File {
                    file,
                    initial: current(row),
                    key: row["key"]
                        .as_str()
                        .ok_or(io::ErrorKind::InvalidData)?
                        .into(),
                    result: "not-finished",
                    failures: 0,
                    prior: row["known"]["runId"].clone(),
                });
            }
        }
        Ok(selection)
    }
    pub fn queued(&self, plan: &Plan) -> usize {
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
            f.result = "unknown";
            let Some(row) = map.get(&f.file) else {
                continue;
            };
            if row["key"] != f.key.as_str() {
                continue;
            }
            if current(row) && (!force || f.prior != row["known"]["runId"]) {
                f.failures = row["known"]["fail"]
                    .as_i64()
                    .ok_or(io::ErrorKind::InvalidData)? as usize;
                f.result = if f.failures > 0 { "failed" } else { "passed" };
            } else if matches!(row["phase"].as_str(), Some("queued" | "running")) {
                f.result = "not-finished";
            }
        }
        Ok(())
    }
    pub fn wait(&mut self, plan: &Plan, live: &Live) -> (String, u8) {
        if self.files.is_empty() && plan.args.mode == Mode::Group {
            return (
                if plan.args.paths.is_empty() {
                    format!(
                        "the group has no listed test files at revision {}",
                        self.revision
                    )
                } else {
                    "these paths select none".into()
                },
                3,
            );
        }
        let mut confirm = false;
        loop {
            let reply = match live.snapshot(confirm, true) {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::TimedOut => break,
                Err(e) => return (format!("the daemon stopped or did not answer: {e}"), 3),
            };
            if reply["observation"]["held"].as_bool() == Some(true) {
                return (
                    "validation is on hold; queued files run when the hold ends".into(),
                    3,
                );
            }
            if let Ok(rev) = revision(&reply)
                && rev != self.revision
            {
                for f in &mut self.files {
                    f.result = "unknown";
                }
                return (
                    format!(
                        "revision {rev} was recorded after the request's revision {}",
                        self.revision
                    ),
                    3,
                );
            }
            if self.update(&reply, plan.args.force).is_ok()
                && self.files.iter().all(|f| f.result != "not-finished")
            {
                if confirm {
                    return self.verdict(plan);
                }
                confirm = true;
                continue;
            }
            confirm = false;
            if live.pause().is_err() {
                break;
            }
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
                self.revision,
                pending.join(", ")
            ),
            3,
        )
    }
    fn verdict(&self, plan: &Plan) -> (String, u8) {
        let n = self.files.len();
        let rev = self.revision;
        let unknown = self.files.iter().filter(|f| f.result == "unknown").count();
        if unknown > 0 {
            return (
                format!(
                    "{} without a current result at revision {rev} ({unknown} unknown)",
                    plural(unknown, "test file")
                ),
                3,
            );
        }
        let failures: usize = self.files.iter().map(|f| f.failures).sum();
        if failures == 0 && !self.unmatched.is_empty() {
            return (self.unmatched_text(), 3);
        }
        let outcome = if failures == 0 {
            "no known failures".to_owned()
        } else {
            format!(
                "{}: {}",
                plural(failures, "known failure"),
                plural(failures, "test")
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
        (
            format!(
                "completed at revision {rev}: {outcome}; {}, {counts}{nothing}",
                plural(n, "test file")
            ),
            u8::from(failures > 0),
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
