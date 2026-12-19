//! One updater owns staging and update.json. The separate current.json
//! selection transaction never spans a download or a tree copy (002 D8).
use super::{
    artifact,
    manifest::{RuntimeError as Error, check_root, node_version},
    paths::is_newer,
    publish::{publish, unwritable},
    release::{Release, remaining},
    retention,
    store::{read_update_state, readiness, runtime_root, select_current, write_atomic},
};
use squeal_json::{Value, object, to_string_pretty};
use squeal_zone::iso::iso_string;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const INTERVAL: f64 = 3_600_000.;
const RETRY: f64 = 300_000.;

struct Lock {
    _db: rusqlite::Connection,
    hint: PathBuf,
}
impl Drop for Lock {
    fn drop(&mut self) {
        // Metadata is advisory only. Remove it before releasing exclusion.
        let _ = fs::remove_file(&self.hint);
    }
}
fn lock(data: &Path, background: bool, now: f64) -> Result<Lock, Error> {
    let dir = data.join("runtime");
    let hint = dir.join("update.lock");
    fs::create_dir_all(&dir).map_err(|e| unwritable(data, &e))?;
    let db = rusqlite::Connection::open(dir.join("update.lock.sqlite"))
        .map_err(|e| unwritable(data, &e))?;
    db.busy_timeout(Duration::from_secs(if background { 0 } else { 30 }))
        .map_err(|e| unwritable(data, &e))?;
    if let Err(e) = db.execute_batch("BEGIN EXCLUSIVE") {
        if e.sqlite_error_code() != Some(rusqlite::ErrorCode::DatabaseBusy) {
            return Err(unwritable(data, &e));
        }
        let pid = fs::read_to_string(&hint)
            .ok()
            .and_then(|t| squeal_json::parse(&t).ok())
            .and_then(|v| v["pid"].as_i64())
            .filter(|&p| p > 0)
            .unwrap_or_default();
        return Err(Error::new(
            "busy",
            format!("another runtime update is running (pid {pid})"),
        ));
    }
    let info = object! {"schema"=>1_i64,"pid"=>i64::from(std::process::id()),"startedAt"=>now};
    write_atomic(&hint, &format!("{}\n", squeal_json::to_string(&info)))
        .map_err(|e| unwritable(data, &e))?;
    Ok(Lock { _db: db, hint })
}

fn iso(now: f64) -> String {
    iso_string(now).unwrap_or_default()
}
fn deferred(data: &Path, now: f64) -> bool {
    // Both implementations write UTC timestamps with fixed millisecond precision.
    read_update_state(data).is_some_and(|s| {
        s["nextCheckAt"].as_str().is_some_and(|next| {
            next.len() == 24
                && next.ends_with('Z')
                && iso(now).as_str() < next
                && next <= iso(now + INTERVAL).as_str()
        })
    })
}
fn record(
    data: &Path,
    now: f64,
    outcome: &str,
    tag: Option<&str>,
    selected: Option<&str>,
    error: Option<&Error>,
) -> Result<(), String> {
    let at = iso(now);
    let last = if error.is_none() {
        Value::from(at.clone())
    } else {
        read_update_state(data).map_or(Value::Null, |s| s["lastSuccessAt"].clone())
    };
    let delay = if error.is_some_and(|e| e.transient) {
        RETRY
    } else {
        INTERVAL
    };
    let failure =
        error.map(|e| object! {"code"=>e.kind,"transient"=>e.transient,"message"=>&e.message});
    let state = object! {
        "schema" => 1_i64, "checkedAt" => at, "nextCheckAt" => iso(now+delay),
        "outcome" => outcome, "release" => tag, "selected" => selected,
        "failure" => failure, "lastSuccessAt" => last
    };
    write_atomic(
        &data.join("runtime/update.json"),
        &format!("{}\n", to_string_pretty(&state)),
    )
    .map_err(|e| unwritable(data, &e).message)
}

fn check(root: &Path, data: &Path, release: &Release, end: Instant) -> Result<bool, Error> {
    let node = node_version();
    let version = &release.version;
    let newer = || {
        readiness(root, data, node)
            .selected()
            .is_none_or(|now| is_newer(version, &now))
    };
    remaining(end)?;
    if !newer() {
        return Ok(false);
    }
    let retained = runtime_root(data, version);
    let staged = if check_root(&retained, Some(version), node).is_ok() {
        None
    } else {
        let bytes = release.download(end)?;
        remaining(end)?;
        Some(artifact::stage(
            &bytes,
            version,
            node,
            &data.join("runtime/staging"),
        )?)
    };
    remaining(end)?;
    if !newer() {
        return Ok(false);
    }
    remaining(end)?;
    publish(
        staged.as_ref().map_or(retained.as_path(), |t| t.path()),
        data,
        node,
    )?;
    select_current(data, version, node, || remaining(end).map(|_| ()))?;
    Ok(true)
}

pub(super) fn run(
    root: &Path,
    data: &Path,
    tag: Option<&str>,
    background: bool,
    io: &crate::Io<'_>,
) -> Result<String, String> {
    let end = Instant::now() + Duration::from_secs(120);
    let now = || crate::clock(io.env);
    let selected = || readiness(root, data, node_version()).selected();
    if background && deferred(data, now()) {
        return Ok(String::new());
    }
    let _lock = lock(data, background, now()).map_err(|e| {
        if e.kind == "busy" {
            format!(
                "{}; Codex runtime {} stays selected. Retry in a minute.",
                e.message,
                selected().as_deref().unwrap_or("none")
            )
        } else {
            e.message
        }
    })?;
    if background && deferred(data, now()) {
        return Ok(String::new());
    }
    retention::clean_staging(data);
    let before = selected();
    let mut seen = None;
    let result = Release::resolve(tag, end).and_then(|r| {
        seen = Some(r.tag.clone());
        check(root, data, &r, end).map(|changed| (changed, r))
    });
    let winner = selected();
    let version = winner.as_deref().unwrap_or("none");
    let runtime = format!("Codex runtime {version}");
    match result {
        Err(e) => {
            record(
                data,
                now(),
                "failed",
                seen.as_deref(),
                winner.as_deref(),
                Some(&e),
            )?;
            let transient = if e.transient { ", transient" } else { "" };
            Err(format!(
                "{} ({}{transient}); {runtime} stays selected",
                e.message, e.kind
            ))
        }
        Ok((changed, r)) => {
            let tag = r.tag;
            let updated = changed && version == r.version;
            let outcome = if updated { "updated" } else { "current" };
            if updated {
                retention::prune(data, version);
            }
            record(data, now(), outcome, Some(&tag), winner.as_deref(), None)?;
            if updated {
                let was = before.as_deref().unwrap_or("none");
                Ok(format!(
                    "{runtime}, was {was} (release {tag}); new Codex sessions use it, running ones keep theirs"
                ))
            } else {
                Ok(format!("{runtime}, up to date: release {tag} is not newer"))
            }
        }
    }
}
