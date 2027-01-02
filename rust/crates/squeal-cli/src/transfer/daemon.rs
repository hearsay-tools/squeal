//! A fresh daemon gets first refusal. Once accepted, only it can report the outcome.
use super::{ImportOptions, Path, Repo, Value};
use crate::{remote::ask, run::live::Live};
use squeal_ci::transfer::ImportCounts;
use squeal_json::object;
use squeal_store::{
    SCHEMA_VERSION, StoreKind, read,
    repos::{worktree, worktree_liveness},
};
use std::{
    thread,
    time::{Duration, Instant},
};

fn accepted(v: &Value) -> bool {
    v["ok"].as_bool() == Some(true) && v["type"] == "import"
}
fn silent(reason: &str) -> String {
    format!(
        "squeal import: the daemon took the import and then stopped answering ({reason}); what it imported stays, run the command again"
    )
}

pub(super) fn request(
    repo: &Repo,
    file: &Path,
    options: ImportOptions<'_>,
) -> Result<Option<(ImportCounts, bool)>, String> {
    let Some(row) = read(&repo.path, StoreKind::Main, |s| worktree(s, &repo.id))
        .ok()
        .flatten()
    else {
        return Ok(None);
    };
    if !worktree_liveness(Some(&row), options.now as f64).is_alive() {
        return Ok(None);
    }
    let Some(daemon) = row.daemon else {
        return Ok(None);
    };
    let socket = Path::new(&daemon.socket_path);
    let sent = object! {"type"=>"import", "storeSchema"=>SCHEMA_VERSION,"worktreeId"=>repo.id.as_str(),"file"=>file.to_string_lossy().as_ref(),"fileHash"=>options.file_hash,"dryRun"=>options.dry_run};
    let Some(mut answer) = ask(socket, &sent).ok().flatten().filter(accepted) else {
        return Ok(None);
    };
    let poll = object! {"type"=>"import-status","requestId"=>answer["requestId"].clone()};
    let mut pauses = [20, 50, 100].into_iter();
    while answer.get("outcome") == Some(&Value::Null) {
        thread::sleep(Duration::from_millis(pauses.next().unwrap_or(250)));
        answer = ask(socket, &poll)
            .map_err(|why| silent(&why))?
            .ok_or_else(|| silent("its socket is gone"))?;
        if !accepted(&answer) {
            if answer["ok"].as_bool() == Some(true) {
                return Err(silent(&format!(
                    "it answered {}",
                    answer["type"].as_str().unwrap_or("undefined")
                )));
            }
            return Err(silent(answer["error"].as_str().unwrap_or("unknown error")));
        }
    }
    decode(&answer["outcome"]).map(Some)
}

fn decode(out: &Value) -> Result<(ImportCounts, bool), String> {
    if let Some(ms) = out["busyMs"].as_i64() {
        return Err(format!(
            "squeal import: store busy, waited {ms} ms: another process holds the store's lock; run the command again once it is released"
        ));
    }
    if let Some(why) = out["failed"].as_str() {
        return Err(format!("squeal import: {why}"));
    }
    let invalid = || silent("malformed import outcome");
    let count = |key: &str| {
        out["counts"][key]
            .as_i64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(invalid)
    };
    Ok((
        ImportCounts {
            results: count("results")?,
            already_stored: count("alreadyStored")?,
            closures: count("closures")?,
            observed: count("observed")?,
            startup: count("startup")?,
            rekeyed: count("rekeyed")?,
        },
        out["commitHere"].as_bool().ok_or_else(invalid)?,
    ))
}

/// Best effort after closing the store. A vanished daemon will read the keys on restart.
pub(super) fn notify(repo: &Repo) {
    // This daemon does not read the old message below. Without a question it shows the
    // results only after the next edit or hook (032-1427).
    let _ = Live::connect(&repo.root, Instant::now() + Duration::from_secs(2), false)
        .and_then(|live| live.take_stored());
    let Ok(rows) = read(&repo.path, StoreKind::Main, |s| {
        s.select(
            "worktrees",
            &["daemon_socket"],
            "WHERE daemon_socket IS NOT NULL",
            [],
        )
    }) else {
        return;
    };
    for batch in rows.chunks(16) {
        thread::scope(|scope| {
            for row in batch {
                if let Some(path) = row.get("daemon_socket").and_then(|v| v.as_text()) {
                    let _ = thread::Builder::new().spawn_scoped(scope, move || {
                        let _ = ask(Path::new(path), &object! {"type"=>"retry"});
                    });
                }
            }
        });
    }
}
