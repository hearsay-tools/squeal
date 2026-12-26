//! `squeal ci record`: best-effort recording must not change the command's status.
mod args;
mod end;
mod raw;
pub use raw::own_node_options;
pub(crate) use raw::tokenize;
mod signal;
mod start;
use crate::{endpoints, parts::*, withheld::*};
pub use args::{RECORD_USAGE, RecordArgs, manifest_for, parse_record};
use squeal_json::{Object, Value, object, to_string};
use squeal_store::layout::{find_worktree_root, normalize};
use start::Started;
use std::{
    env, fs,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    time::Instant,
};
pub const DEFAULT_PARTS_DIR: &str = "squeal-parts";
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn say(err: &mut String, s: &str) {
    err.push_str(&format!("squeal ci record: {s}\n"));
}
/// Arguments after `ci record`; inherits the command's stdio. The current
/// executable must route `ci endpoints-child` to `endpoints::serve_end`.
pub fn run_cli(args: &[String], cwd: &Path) -> (i32, String, String) {
    run_with_exe(args, cwd, &env::current_exe().unwrap_or_default())
}
pub fn run_with_exe(args: &[String], cwd: &Path, exe: &Path) -> (i32, String, String) {
    let cwd = crate::parts::physical_cwd(cwd);
    let cwd = cwd.as_path();
    let input = parse_record(args).and_then(|a| manifest_for(&a, cwd).map(|(p, w)| (a, p, w)));
    let (args, plan, warning) = match input {
        Ok(v) => v,
        Err(e) => {
            return (
                2,
                String::new(),
                format!("squeal ci record: {e}\n{RECORD_USAGE}"),
            );
        }
    };
    let mut err = String::new();
    if let Some(s) = warning {
        say(&mut err, &s);
    }
    let mut cmd = Command::new(&args.command[0]);
    cmd.args(&args.command[1..]).current_dir(cwd);
    let tracking = match start::start(cwd, &args, &plan) {
        Err(e) => {
            say(
                &mut err,
                &format!("{e}; the command runs unchanged, nothing recorded"),
            );
            None
        }
        Ok(started) => {
            for k in [
                "SQUEAL_CI_NODE_TEST_FILE",
                "SQUEAL_CI_NODE_TEST_PROCESS",
                "SQUEAL_CI_SELECT",
                "SQUEAL_OBSERVE",
            ] {
                cmd.env_remove(k);
            }
            cmd.envs(&started.vars);
            let before = end::StartedAt::before(&started.root, exe);
            Some((started, before))
        }
    };
    let exit = match run_child(&mut cmd) {
        Ok(s) => s
            .code()
            .unwrap_or_else(|| 128 + s.signal().unwrap_or_default()),
        Err(e) => {
            let name = &args.command[0];
            let code = if e.kind() == std::io::ErrorKind::NotFound {
                127
            } else {
                126
            };
            let reason = match e.kind() {
                std::io::ErrorKind::NotFound => "ENOENT".into(),
                std::io::ErrorKind::PermissionDenied => "EACCES".into(),
                _ => e.to_string(),
            };
            say(
                &mut err,
                &format!("could not run {name}: spawn {name} {reason}"),
            );
            code
        }
    };
    if let Some((started, before)) = tracking {
        let out = normalize(&cwd.join(args.out.as_deref().unwrap_or(DEFAULT_PARTS_DIR)));
        if let Err(e) = before
            .finish(&started, exe, &mut err)
            .and_then(|taken| finish(&started, &args, taken, &out, &mut err))
        {
            say(&mut err, &format!("no part written: {e}"));
        }
    }
    (exit, String::new(), err)
}

fn run_child(cmd: &mut Command) -> std::io::Result<ExitStatus> {
    let guard = signal::ForwardGuard::reserve()?;
    let mut child = cmd.spawn()?;
    guard.publish(child.id());
    guard.wait(&mut child)
}

fn finish(
    started: &Started,
    args: &RecordArgs,
    taken: end::Taken,
    out: &Path,
    err: &mut String,
) -> Result<(), String> {
    let bodies = match raw::runs(&started.root, &started.temp.0, &started.policy) {
        Ok(v) => v,
        Err(e) => {
            say(err, &e);
            return Ok(());
        }
    };
    if bodies.is_empty() {
        say(
            err,
            if started.vitest {
                "no Vitest run in this command: nothing recorded"
            } else {
                "no node --test process left a part: nothing recorded"
            },
        );
        return Ok(());
    }
    for b in &bodies {
        for s in strings(&b["warnings"]) {
            say(err, &s);
        }
    }
    if let Some(e) = taken.error {
        say(err, &format!("no endpoint hashes: {e}"));
    }
    let base = header(&started.root, false, now())?;
    let recorded = taken.recorded;
    let hooks = &recorded["hooks"];
    let mut cost = Object::new();
    cost.insert("command", uuid().map_err(|e| e.to_string())?);
    cost.insert("hooksMs", number(&hooks["ms"]).unwrap_or_default().round());
    cost.insert("threads", hooks["threads"].clone());
    cost.insert(
        "afterMs",
        (taken.command_end.elapsed().as_secs_f64() * 1000.).round(),
    );
    if let Some((_, _, elapsed)) = &taken.fields {
        cost.insert("endpointsMs", (elapsed.as_secs_f64() * 1000.).round());
    }
    let mut rows = vec![];
    let mut files = 0;
    let mut ended = vec![];
    for b in &bodies {
        let mut h = base.clone();
        for (k, v) in entries(&b["header"]) {
            h.insert(k, v.clone());
        }
        if args.select.is_none()
            && let Some((i, n)) = args.shard
        {
            let own = &b["header"]["shard"];
            if own["count"] != 1 && (own["index"] != i || own["count"] != n) {
                say(
                    err,
                    &format!(
                        "the runner ran its own shard {}/{}; the part says {i}/{n}, as --shard names it",
                        to_string(&own["index"]),
                        to_string(&own["count"])
                    ),
                );
            }
            h.insert("shard", object! {"index"=>i,"count"=>n,"labelled"=>true});
        }
        h.insert("cost", cost.clone());
        let mut p = Object::new();
        p.insert("format", PART_FORMAT);
        p.insert("header", h);
        for k in ["projects", "testFiles"] {
            p.insert(k, b[k].clone());
        }
        for k in ["evidence", "touched"] {
            p.insert(k, recorded[k].clone());
        }
        if let Some((stable, unstable, _)) = &taken.fields {
            p.insert("stable", stable.clone());
            p.insert("unstable", unstable.clone());
        }
        if let Some(c) = b.get("coverage") {
            p.insert("coverage", c.clone());
        }
        let part = p.into();
        write_part(out, &part).map_err(|e| format!("{}: {e}", out.display()))?;
        rows.push(part);
        files += items(&b["testFiles"]).len();
        if b["header"]["end"] != "completed" {
            ended.push(text(&b["header"]["end"]));
        }
    }
    let note = if ended.is_empty() {
        String::new()
    } else {
        format!(" (no test file from a run that {})", ended.join(", "))
    };
    let plural = |n| if n == 1 { "" } else { "s" };
    say(
        err,
        &format!(
            "wrote {} part{} with {files} test file{} to {}{note}",
            rows.len(),
            plural(rows.len()),
            plural(files),
            out.display()
        ),
    );
    if !recorded["withheld"].is_null() {
        say(err, &withheld_line(&recorded["withheld"]));
    }
    for b in &bodies {
        if let Some(c) = b["header"].get("coverage") {
            if let Some(off) = c["off"].as_str() {
                let what = if off == "failed" {
                    "failed"
                } else {
                    "was not added"
                };
                say(
                    err,
                    &format!(
                        "no coverage records: Squeal's provider {what}: {}",
                        text(&c["note"])
                    ),
                );
            } else {
                let tests = items(&b["testFiles"]);
                let n = tests.iter().filter(|f| f.get("record").is_some()).count();
                let lost = c["note"]
                    .as_str()
                    .map(|s| format!("; {s}"))
                    .unwrap_or_default();
                say(
                    err,
                    &format!(
                        "coverage records for {n} of {} test files{lost}",
                        tests.len()
                    ),
                );
            }
        }
    }
    if let Some(line) = cost_text(rows.iter()) {
        say(err, &line);
    }
    Ok(())
}
