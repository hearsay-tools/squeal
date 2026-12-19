//! Named status and edit waits. Only a pinned, reconciled daemon can attest to a pass.
use crate::Io;
use std::time::Duration;

const NEEDS_TEST: &str = "--check selects checks inside a test file named by its own path";

#[derive(Default)]
struct Options {
    wait: Option<Duration>,
    checks: Vec<String>,
    paths: Vec<String>,
    full: bool,
    notes: bool,
    json: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next().map(String::as_str))
                .filter(|s| !s.is_empty())
        };
        match flag {
            "--wait" if options.wait.is_none() => {
                let ms = value()
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse().ok())
                    .ok_or("--wait takes a whole number of milliseconds")?;
                options.wait = Some(Duration::from_millis(ms));
            }
            "--check" => options.checks.push(
                value()
                    .ok_or("--check takes a part of a check name")?
                    .into(),
            ),
            "--json" if inline.is_none() => options.json = true,
            "--full" if inline.is_none() => options.full = true,
            "--notes" if inline.is_none() => {
                options.notes = true;
                options.full = true;
            }
            _ if arg.starts_with("--") => return Err(format!("unknown option \"{arg}\"")),
            _ => options.paths.push(arg.clone()),
        }
    }
    if !options.checks.is_empty() && options.paths.is_empty() {
        return Err(NEEDS_TEST.into());
    }
    Ok(options)
}

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let opts = match parse(args) {
        Ok(o) => o,
        Err(e) => {
            let _ = write!(io.stderr, "squeal status: {e}\n\n{}", crate::HELP);
            return 2;
        }
    };
    execute(&opts, io)
}

mod details;
mod focus;
pub(crate) mod live;
mod named;
mod report;
mod selection;
mod snapshot;
use live::Live;
use selection::{Selection, Store};
use squeal_daemon::socket::Checkpoint;
use squeal_json::{Value, object};
use squeal_states::model::Validity;
use std::{path::Path, time::Instant};

const SETTLE: Duration = Duration::from_millis(750);
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn yes(v: &Value) -> bool {
    v.as_bool() == Some(true)
}
fn insert(v: &mut Value, k: &str, x: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(k, x);
    }
}

struct Answer {
    status: Value,
    selected: Selection,
    outcome: &'static str,
    ms: i64,
    transitions: i64,
    synced: bool,
    asked: Vec<(String, &'static str)>,
}

fn execute(opts: &Options, io: &mut Io<'_>) -> u8 {
    let start = Instant::now();
    let Some(end) = start.checked_add(opts.wait.unwrap_or(SETTLE)) else {
        return 2;
    };
    let Some(root) = squeal_store::layout::find_worktree_root(&io.cwd) else {
        return report::unavailable(snapshot::read(io, opts), opts, io);
    };
    let Some(store) = Store::new(&root, &io.cwd, opts) else {
        return report::unavailable(snapshot::read(io, opts), opts, io);
    };
    let mut live = None;
    let mut asked = vec![];
    let mut refreshed = false;
    let mut initial = None;
    loop {
        let by = end.min(Instant::now() + Duration::from_secs(5));
        if live.is_none() {
            live = Live::connect(&root, false, by).ok().map(|(l, _)| l);
        }
        let observation = live.as_ref().and_then(|l| l.status(!refreshed, by).ok());
        refreshed |= observation.is_some();
        let obs = observation.as_ref().unwrap_or(&Value::Null);
        let readers = live
            .as_ref()
            .filter(|_| refreshed)
            .map(|l| store.live_readers(l, obs, by))
            .unwrap_or_default();
        // Bracket status with the inventory/state marker: publication can change
        // a result without advancing the workspace revision.
        let selection = store.read(&readers);
        let mut status = snapshot::read(io, opts);
        // The socket may answer ping while registration still creates the schema.
        if (!yes(&status["available"]) || selection.is_err())
            && Instant::now() < end
            && start.elapsed() < SETTLE
        {
            std::thread::sleep(
                Duration::from_millis(40).min(end.saturating_duration_since(Instant::now())),
            );
            continue;
        }
        if !yes(&status["available"]) {
            return report::unavailable(status, opts, io);
        }
        let selected = match selection {
            Ok(v) => v,
            Err(e) => {
                let v = squeal_status::open::unavailable_of(&e, &store.paths);
                return report::unavailable(Value::Object(v.to_object()), opts, io);
            }
        };
        let proof = live
            .as_ref()
            .filter(|_| {
                refreshed && yes(&obs["ready"]) && !yes(&obs["conflict"]) && !yes(&obs["quiet"])
            })
            .and_then(|l| l.checkpoint(Checkpoint::default(), by).ok());
        let synced = proof.as_ref().is_some_and(|p| {
            p["revision"] == status["revision"]
                && p["revision"] == obs["revision"]
                && p["total"] == obs["fileCount"]
                && selected
                    .files
                    .iter()
                    .all(|f| p["revision"] == f.row.revision)
                && store.unchanged(&selected)
        });
        if proof.is_some() {
            insert(
                &mut status,
                "daemon",
                object! {"state"=>"alive","lastHeartbeatAt"=>obs["atMs"].clone()},
            );
        }
        let failures = report::failures(&status);
        let first = initial.get_or_insert_with(|| failures.clone());
        let transitions = first.symmetric_difference(&failures).count() as i64;
        let down = live.is_none() && status["daemon"]["state"] != "alive";
        let expired = Instant::now() >= end;
        let no_daemon = down && (expired || start.elapsed() >= SETTLE);
        if !opts.checks.is_empty()
            && !selected.files.iter().any(|f| f.named)
            && yes(&status["testFilesListed"])
            && !yes(&status["runnerPartPending"])
        {
            let _ = writeln!(io.stderr, "squeal status: {NEEDS_TEST}");
            return 2;
        }
        let mut outcome = None;
        if no_daemon {
            outcome = Some("no-daemon");
        } else if synced {
            if yes(&obs["held"]) || !list(&status["holds"]).is_empty() {
                outcome = Some("on-hold");
            } else if opts.paths.is_empty() {
                if transitions > 0 {
                    outcome = Some("news");
                } else if !yes(&obs["pending"])
                    && !yes(&obs["running"])
                    && !yes(&status["runnerPartPending"])
                {
                    outcome = Some("quiet");
                }
            } else if !yes(&status["runnerPartPending"]) && yes(&status["testFilesListed"]) {
                if opts.wait.is_some()
                    && !expired
                    && asked.is_empty()
                    && let Some(l) = &live
                {
                    let files = selected
                        .files
                        .iter()
                        .filter(|f| f.named && f.state != Validity::Current && f.row.key.is_some())
                        .take(1024)
                        .collect::<Vec<_>>();
                    if !files.is_empty()
                        && l.ask(files.iter().map(|f| f.row.test_file.clone()).collect(), by)
                            .is_ok()
                    {
                        asked = files
                            .into_iter()
                            .map(|f| (f.row.id(), f.state.as_str()))
                            .collect();
                        continue;
                    }
                }
                let pending = selected.files.iter().any(|f| {
                    f.state == Validity::Pending
                        || (f.state != Validity::Current
                            && asked.iter().any(|(id, _)| *id == f.row.id()))
                });
                if selected.files.is_empty() {
                    outcome = Some("unmatched");
                } else if !pending {
                    outcome = Some("settled");
                } else if opts.wait.is_none() {
                    outcome = Some("timeout");
                }
            }
        }
        if outcome.is_some() || expired {
            return report::print(
                Answer {
                    status,
                    selected,
                    outcome: outcome.unwrap_or("timeout"),
                    ms: start.elapsed().as_millis() as i64,
                    transitions,
                    synced,
                    asked,
                },
                opts,
                io,
            );
        }
        std::thread::sleep(
            Duration::from_millis(60).min(end.saturating_duration_since(Instant::now())),
        );
    }
}

/// Render the checkpoint only against its own worktree revision.
pub(crate) fn warmup_text(io: &Io<'_>, revision: i64, at: &Value) -> Option<String> {
    let opts = Options::default();
    let mut status = snapshot::read(io, &opts);
    if !yes(&status["available"])
        || status["revision"] != revision
        || !yes(&status["testFilesListed"])
        || yes(&status["runnerPartPending"])
    {
        return None;
    }
    insert(
        &mut status,
        "daemon",
        object! {"state"=>"alive","lastHeartbeatAt"=>at.clone()},
    );
    Some(snapshot::render(io, &status, &opts, &"squeal".into()))
}
