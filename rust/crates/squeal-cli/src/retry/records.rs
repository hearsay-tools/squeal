//! v1 meta.retries and retries-asked, in the same IMMEDIATE transaction
//! as the current-key decision. Never consume a retry for an unknown result.
use super::{Answer, Request, TestFileRef};
use rusqlite::{Connection, OptionalExtension, Result};
use squeal_json::{Value, array, object};
use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};

fn read(db: &Connection, name: &str) -> Result<Vec<Value>> {
    let raw: Option<String> = db
        .query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
        .optional()?;
    match raw.as_deref().map(squeal_json::parse) {
        None => Ok(Vec::new()),
        Some(Ok(Value::Array(rows))) => Ok(rows),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
fn save(db: &Connection, name: &str, rows: Vec<Value>) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        (name, squeal_json::to_string(&Value::Array(rows))),
    )?;
    Ok(())
}
fn trim<T>(items: &mut Vec<T>, cap: usize, discard: impl Fn(&T) -> bool) {
    let mut extra = items.len().saturating_sub(cap);
    items.retain(|v| {
        if extra > 0 && discard(v) {
            extra -= 1;
            false
        } else {
            true
        }
    });
}
fn write(db: &Connection, mut rows: Vec<Value>, now: i64) -> Result<()> {
    let mut facts = read(db, "retries-asked")?;
    facts.extend(rows.iter().map(|r| {
        array![
            r["testFile"]["project"].clone(),
            r["testFile"]["path"].clone(),
            r["key"].clone(),
            r["askedAt"].clone()
        ]
    }));
    facts.sort_by_key(|r| std::cmp::Reverse(r[3].as_i64()));
    let mut seen = HashSet::new();
    facts.retain(|r| {
        seen.insert((
            r[0].as_str().unwrap_or_default().to_owned(),
            r[1].as_str().unwrap_or_default().to_owned(),
            r[2].as_str().unwrap_or_default().to_owned(),
        ))
    });
    facts.reverse();
    trim(&mut rows, 1024, |r| !r["end"].is_null());
    if facts.len() > 4096
        || rows.len() > 1024
        || facts
            .first()
            .is_some_and(|r| r[3].as_i64().unwrap_or(0) < now - 604_800_000)
    {
        let mut q =
            db.prepare("SELECT project,path,key FROM test_file_keys WHERE key IS NOT NULL")?;
        let held = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<HashSet<_>>>()?;
        let keeps = |p: &Value, f: &Value, k: &Value| {
            held.contains(&(
                p.as_str().unwrap_or_default().to_owned(),
                f.as_str().unwrap_or_default().to_owned(),
                k.as_str().unwrap_or_default().to_owned(),
            ))
        };
        let live = |r: &Value| keeps(&r[0], &r[1], &r[2]);
        facts.retain(|r| r[3].as_i64().unwrap_or(0) >= now - 604_800_000 || live(r));
        trim(&mut facts, 4096, |r| !live(r));
        trim(&mut facts, 4096, |_| true);
        trim(&mut rows, 1024, |r| {
            !keeps(&r["testFile"]["project"], &r["testFile"]["path"], &r["key"])
        });
    }
    save(db, "retries-asked", facts)?;
    save(db, "retries", rows)
}
impl Request<'_> {
    pub(super) fn record(
        &self,
        db: &Connection,
        file: &TestFileRef,
        key: &str,
        failure: bool,
        stale: bool,
    ) -> Result<Answer> {
        let path = self.path;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let mut rows = read(db, "retries")?;
        let matches = |r: &Value| {
            r["key"] == key
                && r["testFile"]["project"] == file.project.as_str()
                && r["testFile"]["path"] == path
        };
        let pending = |r: &Value| matches(r) && r["end"].is_null();
        if self.options.cancel {
            let mut count = 0;
            for row in rows.iter_mut().filter(|r| pending(r)) {
                if let Value::Object(o) = row {
                    o.insert(
                        "end",
                        object! {"outcome"=>"cancelled","at"=>now,"worktreeId"=>self.id},
                    );
                    count += 1;
                }
            }
            if count == 0 {
                return Ok((
                    1,
                    format!("No pending retry of {path} at its current inputs."),
                ));
            }
            write(db, rows, now)?;
            return Ok((
                0,
                format!(
                    "Retry withdrawn: {path} ({count} request{}).",
                    if count == 1 { "" } else { "s" }
                ),
            ));
        }
        let unbound = self.unbound(db)?;
        // Another worktree's retry gives no verdict here, so it spends none of
        // ours and nothing joins it.
        let here = |r: &Value| r["askedIn"] == self.id;
        let joins = rows.iter().any(|r| pending(r) && here(r));
        if failure {
            if let Some(r) = rows.iter().rev().find(|r| {
                matches(r)
                    && here(r)
                    && r["session"] == self.session
                    && r["noResult"].as_bool() != Some(true)
                    && (pending(r)
                        || r["end"]["worktreeId"] == self.id
                            && matches!(r["end"]["outcome"].as_str(), Some("passed" | "failed")))
            }) {
                let how = match r["end"]["outcome"].as_str() {
                    Some("passed") => "it passed",
                    Some("failed") => "it failed again",
                    _ => "it is still pending",
                };
                return Ok((
                    1,
                    format!(
                        "Not retried: {path} was already retried in this session at its current inputs ({}; {how}). The failure stands.",
                        r["reason"].as_str().unwrap_or_default()
                    ),
                ));
            }
        } else if joins {
            if let Some(why) = unbound {
                return Ok((
                    0,
                    format!("{path} has a run asked at its inputs already, not started: {why}."),
                ));
            }
            return Ok((
                0,
                format!(
                    "{path} has a run asked at its inputs already, pending, so nothing more is queued. {}",
                    self.wait()
                ),
            ));
        }
        let reason = self.options.reason.unwrap_or("environment");
        let id = squeal_ci::parts::uuid()
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        let mut row = object! {
            "id"=>id, "testFile"=>file.json(), "key"=>key, "session"=>self.session,
            "reason"=>reason, "askedAt"=>now, "askedIn"=>self.id,
            "claim"=>Value::Null, "end"=>Value::Null
        };
        if !failure && let Value::Object(o) = &mut row {
            o.insert("noResult", true);
        }
        rows.push(row);
        write(db, rows, now)?;
        if failure {
            let join = if joins {
                " It joins a retry another session asked for."
            } else {
                ""
            };
            if let Some(why) = unbound {
                return Ok((
                    0,
                    format!(
                        "Retry queued (reason: {reason}): {path} is not started: {why}.{join} Its FAIL stays counted until a retry passes; squeal status lists the retry while it is pending."
                    ),
                ));
            }
            Ok((
                0,
                format!(
                    "Retry queued (reason: {reason}): {path} {}.{join} Its FAIL stays counted until a retry passes; squeal status lists the retry while it is pending. {} waits for its result; the wait leaves the retry at its normal priority.",
                    when(reason, self.lanes.and_then(|lanes| lanes.hold(file, key))),
                    self.wait_command()
                ),
            ))
        } else {
            if let Some(why) = unbound {
                return Ok((
                    0,
                    format!(
                        "Run queued: {path} has no result at its inputs, not started: {why}; that is its one run at these inputs, and it spends no retry of this session."
                    ),
                ));
            }
            let state = if stale {
                "stale: its last result is at other inputs".to_owned()
            } else {
                self.unknown(db, file, key)?
            };
            let whatever = if self.options.reason.is_some() {
                ", whatever the reason"
            } else {
                ""
            };
            Ok((
                0,
                format!(
                    "Run queued: {path} has no result at its inputs ({state}). It runs once in its turn at its normal priority{whatever}; that is its one run at these inputs, and it spends no retry of this session. {}",
                    self.wait()
                ),
            ))
        }
    }
}
fn when(reason: &str, wait: Option<squeal_text::retry_views::HoldWait>) -> String {
    use squeal_text::{
        retry::{hold_text, load_allows, load_text},
        retry_views::{HoldWait, HostLoad},
    };
    let turn = "runs once more in its turn at its normal priority";
    let hold = hold_text(
        &wait.unwrap_or(HoldWait::Unknown),
        &"squeal".into(),
        &squeal_zone::Local,
    );
    let start = format!("; it has not started{hold}");
    if reason != "load" {
        return format!("{turn}{start}");
    }
    let host = squeal_presence::host::host_load();
    let load = HostLoad {
        cpus: host.cpus as f64,
        one_minute: host.one_minute,
    };
    let text = load_text(&load);
    if !load_allows(&load) {
        format!(
            "joins the queue when the one-minute load average falls below the CPU count, or after at most 10 min above it, then with a load note, and {turn}, at no set time ({text} now)"
        )
    } else {
        format!("{turn}: the one-minute load average is below the CPU count ({text}){start}")
    }
}
