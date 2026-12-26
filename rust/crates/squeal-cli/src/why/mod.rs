//! Read `why` in one snapshot. A log belongs to the proven producer, never simply the newest result.
mod extras;
mod log;
mod notes;
mod output;
mod resolve;
mod state;
mod text;
use crate::{Io, code, failures::records::*};
use squeal_json::{Object, Value, object};
use squeal_states::{
    FingerprintRules,
    model::CheckId,
    results::{ResultRow, results_for_check},
};
use squeal_store::{Snapshot, repos};
use std::path::Path;

pub fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let mut names = vec![];
    let mut json = false;
    let mut logs = false;
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "--include-logs" => logs = true,
            _ if a.starts_with("--") => {
                let _ = write!(
                    io.stderr,
                    "squeal why: unknown option \"{a}\"\n\n{}",
                    crate::HELP
                );
                return 2;
            }
            _ => names.push(a),
        }
    }
    let [query] = names.as_slice() else {
        let _ = write!(
            io.stderr,
            "squeal why: expected one check name\n\n{}",
            crate::HELP
        );
        return 2;
    };
    let mut shell = repos::wait_consumer(|k| (io.env)(k));
    if shell.session.is_none() {
        shell.session = (io.env)("PI_SESSION_ID").filter(|s| !s.is_empty());
    }
    let look = crate::status_wait::look::first(&io.cwd);
    let mut report = code::with_store(&io.cwd, |s, root, paths, id| {
        let ctx = Context {
            s,
            id,
            root,
            dir: &paths.dir,
            keys: repos::test_file_keys(s, id)?,
            confirmed: meta(s, &format!("failure-keys:{id}"))?,
            focused: meta(s, &format!("focused:{id}"))?,
            kept: kept(s)?,
            shell: &shell,
        };
        ctx.resolve(query)
    })
    .map(|(mut out, plan)| {
        // Scanning a shared log to count all lines can take much longer than
        // the store read. Drop the snapshot before even opening the index.
        if let Some(plan) = plan {
            plan.fill(&mut out, logs);
        }
        Value::Object(out)
    })
    .unwrap_or_else(|e| e.to_object().into());
    let out = if json {
        look.tell(&mut report);
        squeal_json::to_string_pretty(&report)
    } else {
        look.lead(io.stdout);
        text::format(&report, io)
    };
    let _ = writeln!(io.stdout, "{out}");
    look.code(u8::from(report["found"].as_bool() != Some(true)))
}
type Report = (Object, Option<log::Plan>);

struct Context<'a, 'c> {
    s: &'a Snapshot<'c>,
    id: &'a str,
    root: &'a Path,
    dir: &'a Path,
    keys: Vec<repos::TestFileKey>,
    confirmed: Value,
    focused: Value,
    kept: Vec<Value>,
    shell: &'a repos::ShellSession,
}
impl Context<'_, '_> {
    fn key(&self, c: &CheckId) -> Option<&str> {
        self.keys
            .iter()
            .find(|k| k.test_file.project == c.project && k.test_file.path == c.test_path)?
            .key
            .as_deref()
    }
    fn report(&self, c: &CheckId) -> Read<Report> {
        let (s, id) = (self.s, self.id);
        let roots = roots(s)?;
        let latest = repos::latest_revision(s, id)?;
        let revision = latest.as_ref().map(|r| r.number);
        let mut out = Object::new();
        out.insert("schemaVersion", 1i64);
        out.insert("available", true);
        out.insert("found", true);
        out.insert("worktreeId", id);
        out.insert(
            "worktreeRoot",
            roots[id].as_str().unwrap_or(&self.root.to_string_lossy()),
        );
        out.insert("revision", revision);
        if let Some(commit) = squeal_states::header::revision_commit(s, id, latest.as_ref())? {
            out.insert("commit", commit)
        }
        out.insert("check", c.json());
        out.insert("worktreeRoots", roots.clone());
        extras::imports(&mut out, s)?;
        let n = resolve::check_id(s, c)?;
        let state = self.state(c, n)?;
        if let Some(reason) =
            squeal_store::failed_runners::FailedRunners::read(s, id)?.why(&c.project)
        {
            out.insert("unknownReason", reason);
        }
        out.insert("knownState", state.clone());
        let rules = state::rules();
        if let Some(recorded) = self.recorded(c, &state, revision.unwrap_or_default(), &rules)? {
            out.insert("recorded", recorded)
        }
        let all = results_for_check(s, c)?;
        let key = self.key(c);
        let at = all.iter().position(|r| Some(r.key.as_str()) == key);
        let held = at.filter(|&i| {
            all[i].worktree_id != id
                && all[i].outcome.as_str() == "fail"
                && self.confirmed[c.identity().as_str()].as_str() != key
        });
        let shown = self.shown(&state, &all, held, key, &rules)?;
        if let Some(r) = shown.map(|i| &all[i])
            && r.outcome.as_str() == "fail"
            && let Some(frame) = squeal_states::test_file_frame(c, &r.errors)
        {
            out.insert("testFileFrame", frame)
        }
        out.insert("history", self.history(c, n)?);
        // Fetch full entries only for the visible windows and a held failure. Duration statistics cover all rows.
        let rows = s.select(
            "results",
            &["rowid", "outcome", "duration_ms"],
            "WHERE check_id=? ORDER BY recorded_at DESC,rowid DESC",
            [n],
        )?;
        let read = |i: usize| stored(s, c, field(&rows[i], "rowid").as_i64().unwrap_or_default());
        let remotes = meta(s, "failed-run-remotes")?;
        let entry = |i: usize| -> Read<Value> {
            let mut e = Object::new();
            let r = &all[i];
            e.insert("result", read(i)?);
            e.insert("worktreeRoot", roots[r.worktree_id.as_str()].clone());
            e.insert("logDir", log::directory(s, &r.run_id)?);
            if let Some(remote) = remotes[r.run_id.as_str()][c.test_file().id().as_str()].as_str() {
                e.insert("remote", remote)
            }
            Ok(e.into())
        };
        out.insert(
            "results",
            (0..all.len())
                .take(20)
                .map(entry)
                .collect::<Read<Vec<_>>>()?,
        );
        out.insert(
            "durations",
            resolve::stats(
                rows.iter()
                    .map(|r| (field(r, "outcome"), field(r, "duration_ms"))),
            ),
        );
        let replaced = at
            .filter(|_| shown.is_none() && state["validity"] == "current")
            .map(|i| &all[i]);
        let logs = self.logs(&mut out, c, &state, shown.map(|i| &all[i]), replaced)?;
        if let Some(r) = replaced {
            out.insert(
                "replacedAtKey",
                object! {
                    "runId" => &r.run_id,
                    "worktreeId" => &r.worktree_id,
                    "recordedAt" => r.recorded_at,
                    "key" => &r.key,
                    "logDir" => log::directory(s,&r.run_id)?
                },
            )
        }
        if let Some(i) = held {
            out.insert("heldFailure", read(i)?)
        }
        let identity = c.identity();
        let flaky = meta(s, "flaky-checks")?;
        if let Some(note) = flaky.get(&identity).filter(|v| {
            ["key", "fromWorktreeId", "toWorktreeId"]
                .iter()
                .all(|&k| v[k].as_str().is_some())
                && ["from", "to"]
                    .iter()
                    .all(|&k| matches!(v[k].as_str(), Some("pass" | "fail")))
                && v.get("failure").is_none_or(|f| f.as_str().is_some())
                && number(&v["at"]).is_some()
        }) {
            out.insert("flaky", note.clone())
        }
        let older = (20..all.len())
            .filter(|&i| all[i].outcome.as_str() == "fail")
            .take(5)
            .map(entry)
            .collect::<Read<Vec<_>>>()?;
        if !older.is_empty() {
            out.insert("olderFailures", older)
        }
        let mut kept = vec![];
        for e in self.kept.iter().filter(|e| check(&e["check"]) == *c) {
            let p = &e["provenance"];
            kept.push(object! {
                "failure" => e.clone(),
                "worktreeRoot" => roots[str_of(&p["worktreeId"])].clone(),
                "logDir" => log::directory(s,str_of(&p["runId"]))?,
                "errors" => failure_text(s,&e["failureId"])?.1
            });
        }
        if !kept.is_empty() {
            out.insert("replacedFailures", kept)
        }
        if let Some(first) = meta(s, "rerun-first-failures")?.get(&identity)
            && key.is_some()
            && first["key"].as_str() == key
            && ["runId", "worktreeId", "failure"]
                .iter()
                .all(|&k| first[k].as_str().is_some())
            && number(&first["at"]).is_some()
            && let Value::Object(mut v) = first.clone()
        {
            v.insert("logDir", log::directory(s, str_of(&first["runId"]))?);
            out.insert("rerunFirstFailure", v)
        }
        self.changes(&mut out, c, &state, revision)?;
        self.details(&mut out, c)?;
        Ok((out, Some(logs)))
    }
}
