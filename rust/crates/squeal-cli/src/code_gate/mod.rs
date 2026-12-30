//! One-shot quality gate. The proof command shares the runner and key readers, never a daemon.
pub(crate) mod cache;
pub(crate) mod cancel;
mod coverage;
mod estimate;
mod evidence;
pub(crate) mod history;
mod logs;
mod parts;
pub(crate) mod runner;
mod scope;
mod stop;
use crate::Io;
use squeal_ci::git_names::{byte_names, git_bytes};
use squeal_json::Value;
use std::{
    path::Path,
    time::{Duration, Instant},
};
pub(crate) use stop::Stop;

pub(crate) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(crate) fn strings(v: &Value) -> Vec<String> {
    list(v)
        .iter()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}
pub(crate) fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub(crate) fn set(v: &mut Value, key: &str, val: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(key, val)
    }
}
pub(crate) fn names(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let bytes = git_bytes(root, args)?;
    byte_names(&bytes)
        .into_iter()
        .map(|s| String::from_utf8(s.to_vec()).map_err(|e| e.to_string()))
        .collect()
}
pub(crate) fn changes(root: &Path, from: &str) -> Result<Vec<String>, String> {
    let mut paths = names(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--ignore-submodules=all",
            "-z",
            from,
            "--",
        ],
    )?;
    paths.extend(names(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?);
    Ok(squeal_keys::js::sorted_unique(paths))
}
pub(crate) fn deadline(seconds: i64) -> Instant {
    Instant::now() + Duration::from_secs(seconds.min(i32::MAX as i64) as u64)
}
pub(crate) fn bounded(cmd: &mut std::process::Command, end: Instant) -> Result<(), String> {
    match bounded_exit(cmd, end).map_err(Stop::message)? {
        Some(0) => Ok(()),
        code => Err(format!(
            "{} failed ({code:?})",
            cmd.get_program().to_string_lossy()
        )),
    }
}
pub(crate) fn bounded_exit(
    cmd: &mut std::process::Command,
    end: Instant,
) -> Result<Option<i32>, Stop> {
    Stop::left(end)?;
    let mut child = squeal_hosts::process::group::spawn_stdio(cmd).map_err(|e| e.to_string())?;
    loop {
        if let Some(exit) = child.try_wait() {
            return Ok(exit.code);
        }
        if let Err(stop) = Stop::left(end) {
            // Drop KILLs survivors and joins the waiter while it owns the pgid.
            child.kill(squeal_hosts::process::group::Signal::TERM)?;
            let grace = Instant::now() + Duration::from_millis(100);
            while !cancel::forced() && child.try_wait().is_none() && Instant::now() < grace {
                std::thread::sleep(Duration::from_millis(10));
            }
            return Err(stop);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
mod args;
mod collect;
mod evaluate;
mod exceptions;
mod inventory;
mod report;
mod runs;
use args::Args;
use squeal_json::object;
fn number(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(n) => *n,
        _ => f64::NAN,
    }
}
pub fn run(words: &[String], io: &mut Io<'_>) -> u8 {
    let usage = |e: String| format!("{e}\n\nUsage: {}", args::USAGE);
    let gate = || {
        let mut a = Args::parse(words, &io.cwd).map_err(usage)?;
        let root = squeal_store::layout::find_worktree_root(&io.cwd)
            .ok_or_else(|| format!("{} is not inside a git worktree", io.cwd.display()))?;
        a.locate(&root, &io.cwd).map_err(usage)?;
        let exceptions = a
            .exceptions
            .as_ref()
            .map(|p| {
                exceptions::load(&io.cwd.join(p)).map_err(|e| format!("--exceptions {p}: {e}"))
            })
            .transpose()?;
        let parts = squeal_ci::parts::read_parts_in(&a.parts)?;
        let inv = inventory::Inventory::read(&root, &a)?;
        let evidence = collect::Collection::gather(&root, &inv, &a, &parts)
            .map_err(|e| if e.starts_with("--") { usage(e) } else { e })?;
        let rows = evaluate::evaluate(&inv, &evidence, exceptions.as_deref().unwrap_or_default())?;
        let count = |state: &str| rows.iter().filter(|r| r["state"] == state).count() as i64;
        let counts = ["pass", "violation", "incomplete", "skipped", "accepted"]
            .into_iter()
            .map(|s| (s, count(s)))
            .collect::<squeal_json::Object>();
        let (verdict, code) = if count("violation") > 0 {
            ("violations", 1)
        } else if count("incomplete") > 0
            || !inv.uncounted.is_empty()
            || evidence
                .files
                .iter()
                .any(|f| !f.ev.failures.is_empty() || !f.left && !f.ev.done())
        {
            ("incomplete", 3)
        } else {
            ("pass", 0)
        };
        let runs = evidence.runs();
        for run in &runs {
            if let Some(log) = run["log"].as_str() {
                let _ = writeln!(
                    io.stderr,
                    "squeal code: {} log of failed or unfinished test files: {log}",
                    text(&run["runner"])
                );
            }
        }
        let unused = exceptions.map(|entries| exceptions::unused(&entries, &inv.base, &rows));
        let mut v = object! {
            "format" => "squeal-code-gate/1",
            "createdAt" => squeal_zone::iso::iso_string(io.now).map_err(|_| "invalid clock")?,
            "versions" => object! {
                "squeal" => crate::VERSION, "counter" => squeal_code_pass::count::COUNTER_VERSION,
                "coverageProvider" => 3, "coverageRecord" => squeal_code_pass::store::COVERAGE_RECORD_VERSION,
                "qualityPolicy" => 5
            },
            "base" => object! {"ref" => &a.base, "commit" => inv.base, "policy" => inv.policy},
            "head" => object! {"commit" => inv.head, "dirty" => inv.dirty, "paths" => inv.blobs},
            "budget" => object! {"seconds" => a.seconds, "timedOut" => evidence.timed_out},
            "scope" => evidence.scope, "functions" => rows,
            "omitted" => inv.omitted, "uncounted" => inv.uncounted
        };
        if let Some(unused) = unused {
            set(&mut v, "exceptions", object! {"unused"=>unused})
        }
        set(&mut v, "runs", runs);
        if !evidence.closures.is_empty() {
            set(&mut v, "incompleteClosures", evidence.closures)
        }
        set(&mut v, "verdict", verdict);
        set(&mut v, "counts", counts);
        Ok::<_, String>((
            code,
            if a.json {
                squeal_json::to_string_pretty(&v)
            } else {
                report::format(&v, words, io)
            },
        ))
    };
    let result = match cancel::guard(words.iter().any(|w| w == "--json"), gate) {
        Ok(result) => result,
        Err(code) => return code,
    };
    match result {
        Ok((code, output)) => {
            let _ = writeln!(io.stdout, "{output}");
            code
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal code: {e}");
            2
        }
    }
}
