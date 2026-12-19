//! A Vitest run shares one tagged log. A node:test run indexes its separate streams by file.
use super::*;
use std::{
    fs,
    io::{BufRead, BufReader},
};

pub(super) fn directory(s: &Snapshot<'_>, run: &str) -> Read<Value> {
    Ok(s.select("runs", &["log_dir"], "WHERE id=?", [run])?
        .first()
        .map_or(Value::Null, |r| field(r, "log_dir")))
}
pub(super) fn label(c: &CheckId) -> String {
    if c.project.is_empty() {
        c.test_path.clone()
    } else {
        format!("[{}] {}", c.project, c.test_path)
    }
}
fn project_dir(dir: &Path, c: &CheckId) -> std::path::PathBuf {
    let mut name = String::new();
    for b in c.project.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            name.push(b as char)
        } else {
            name.push_str(&format!("%{b:02X}"))
        }
    }
    dir.join("node-test").join(name)
}
fn file_index(dir: &Path, c: &CheckId) -> Option<usize> {
    let path = dir.join("run.json");
    if !path.is_file() {
        return None;
    }
    let data = squeal_json::parse(&fs::read_to_string(path).ok()?).ok()?;
    array(&data["files"])
        .iter()
        .position(|f| f["testFile"] == c.test_path.as_str())
}
#[derive(Default)]
struct Console {
    lines: Vec<String>,
    total: i64,
}
impl Console {
    fn read(&mut self, path: &Path, stream: Option<&str>, label: &str) -> bool {
        if !path.is_file() {
            return false;
        }
        let Ok(f) = fs::File::open(path) else {
            return false;
        };
        let quoted = squeal_json::quote(label);
        let printed = if label.is_empty() || label.contains(": ") || quoted.len() != label.len() + 2
        {
            &quoted
        } else {
            label
        };
        for bytes in BufReader::new(f).split(b'\n') {
            let Ok(bytes) = bytes else { return false };
            let line = String::from_utf8_lossy(&bytes);
            if stream.is_none() {
                let Some(rest) = line
                    .strip_prefix("[stdout] ")
                    .or_else(|| line.strip_prefix("[stderr] "))
                else {
                    continue;
                };
                let tagged = if rest.starts_with('"') {
                    rest.strip_prefix(&quoted)
                        .is_some_and(|s| s.starts_with(": "))
                } else {
                    rest.split_once(": ").is_some_and(|(file, _)| file == label)
                };
                if !tagged {
                    continue;
                }
            }
            self.total += 1;
            if self.total <= 200 {
                self.lines.push(match stream {
                    Some(stream) => format!("[{stream}] {printed}: {line}"),
                    None => line.into_owned(),
                })
            }
        }
        true
    }
    fn json(self) -> Value {
        object! {"lines" => self.lines,"total" => self.total,"limit" => 200i64}
    }
}
/// Only identities and paths leave the snapshot, never a borrowed store row.
pub(super) struct Plan {
    check: CheckId,
    shown: Option<Source>,
    unknown: Option<(Object, Option<Source>)>,
}

impl Plan {
    pub(super) fn fill(self, out: &mut Object, logs: bool) {
        if let Some(source) = self.shown {
            out.insert("runLog", source.read(&self.check, logs));
        }
        if let Some((mut unknown, source)) = self.unknown {
            if let Some(source) = source {
                let log = source.read(&self.check, logs);
                if log["state"] == "pruned" {
                    unknown.insert("missing", "never-written")
                } else {
                    unknown.insert("log", log)
                }
            }
            out.insert("unknownRun", unknown);
        }
    }
}

struct Source {
    run: String,
    wt: String,
    dir: std::path::PathBuf,
    producer: bool,
}

impl Source {
    fn read(self, c: &CheckId, logs: bool) -> Value {
        let Self {
            run,
            wt,
            dir,
            producer,
        } = self;
        let node = project_dir(&dir, c);
        let mut out = Object::new();
        out.insert("runId", run);
        out.insert("worktreeId", wt);
        let mut console = Console::default();
        let label = label(c);
        let state = if let Some(i) = file_index(&node, c) {
            let stdout = node.join(format!("stdout-{i}.log"));
            let stderr = node.join(format!("stderr-{i}.log"));
            out.insert("path", stdout.to_string_lossy().as_ref());
            out.insert("stderrPath", stderr.to_string_lossy().as_ref());
            if !stdout.exists() && !stderr.exists() {
                "pruned"
            } else {
                if logs {
                    console.read(&stdout, Some("stdout"), &label);
                    console.read(&stderr, Some("stderr"), &label);
                }
                "node-test"
            }
        } else {
            let path = dir.join("vitest.log");
            out.insert("path", path.to_string_lossy().as_ref());
            if !path.exists() && dir.exists() {
                "not-vitest"
            } else if !path.exists() || (logs && !console.read(&path, None, &label)) {
                "pruned"
            } else {
                "present"
            }
        };
        out.insert("state", state);
        out.insert(
            "console",
            (logs && state != "pruned").then(|| console.json()),
        );
        if producer {
            out.insert("fromProducer", true)
        }
        out.into()
    }
}

impl Context<'_, '_> {
    fn source(&self, run: &str, wt: &str, dir: &Value, producer: bool) -> Source {
        let dir = dir
            .as_str()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| self.dir.join("runs").join(run));
        Source {
            run: run.into(),
            wt: wt.into(),
            dir,
            producer,
        }
    }

    pub(super) fn logs(
        &self,
        out: &mut Object,
        c: &CheckId,
        state: &Value,
        shown: Option<&ResultRow>,
        replaced: Option<&ResultRow>,
    ) -> Read<Plan> {
        // Reserve both fields in JSON property order. Object::insert replaces in place.
        out.insert("runLog", Value::Null);
        let shown = if let Some(r) = shown {
            Some(self.source(
                &r.run_id,
                &r.worktree_id,
                &directory(self.s, &r.run_id)?,
                false,
            ))
        } else {
            match self.unshown(c, state, replaced)? {
                Ok(log) => Some(log),
                Err(gap) => {
                    out.insert("runLogUnavailable", gap);
                    None
                }
            }
        };
        let unknown = if state["outcome"] == "unknown" {
            out.insert("unknownRun", Value::Null);
            Some(self.unknown(c, state)?)
        } else {
            None
        };
        Ok(Plan {
            check: c.clone(),
            shown,
            unknown,
        })
    }
    fn unshown(
        &self,
        c: &CheckId,
        v: &Value,
        replaced: Option<&ResultRow>,
    ) -> Read<Result<Source, &'static str>> {
        if v.is_null() {
            return Ok(Err("no-state"));
        }
        if v["origin"].is_null() {
            return Ok(Err("no-origin"));
        }
        let id = c.identity();
        let key = self.key(c);
        let current = v["validity"] == "current";
        let producers = meta(self.s, &format!("failure-producers:{}", self.id))?;
        let p = &producers[id.as_str()];
        if v["outcome"] == "fail"
            && let Some(run) = p["runId"].as_str()
            && number(&p["recordedAt"]).is_some()
            && replaced.is_none_or(|r| r.run_id != run)
            && let Some(fk) = self.confirmed[id.as_str()].as_str()
            && (!current || Some(fk) == key)
        {
            let rows = self
                .s
                .select("runs", &["worktree_id", "log_dir"], "WHERE id=?", [run])?;
            let Some(row) = rows.first() else {
                return Ok(Err("producer-pruned"));
            };
            let source = state::source(self.id, v);
            if field(row, "worktree_id") == source.as_str() {
                return Ok(Ok(self.source(run, &source, &field(row, "log_dir"), true)));
            }
        }
        Ok(Err(if replaced.is_some() {
            "replaced"
        } else if current && key.is_some() {
            "not-stored"
        } else {
            "unidentified"
        }))
    }
    fn unknown(&self, c: &CheckId, state: &Value) -> Read<(Object, Option<Source>)> {
        let records = meta(self.s, "unknown-runs")?;
        let record = array(&records).iter().find(|r| {
            r["worktreeId"] == self.id
                && r["testFile"]["project"] == c.project.as_str()
                && r["testFile"]["path"] == c.test_path.as_str()
                && r["reason"] == state["summary"]
                && r["revision"] == state["observedAt"]
        });
        let run = record.and_then(|r| r["runId"].as_str());
        let rows = self.s.select(
            "runs",
            &["worktree_id", "revision", "log_dir"],
            "WHERE id=?",
            [run],
        )?;
        let row = rows.first();
        let wt = row.map_or_else(|| Value::from(self.id), |r| field(r, "worktree_id"));
        let mut out = Object::new();
        out.insert("runId", run);
        out.insert("worktreeId", wt.clone());
        out.insert(
            "revision",
            row.map_or_else(|| state["observedAt"].clone(), |r| field(r, "revision")),
        );
        out.insert("error", state["summary"].clone());
        match (record, run, row) {
            (None, _, _) => out.insert("missing", "older-daemon"),
            (_, None, _) => out.insert("missing", "never-written"),
            (_, _, None) => out.insert("missing", "pruned"),
            (_, Some(run), Some(row)) => {
                let source = self.source(run, str_of(&wt), &field(row, "log_dir"), false);
                return Ok((out, Some(source)));
            }
        }
        Ok((out, None))
    }
}
