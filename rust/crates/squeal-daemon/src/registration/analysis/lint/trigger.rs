//! Observe the main-store consumer cut before starting lint. Never hold the
//! Main snapshot while decoding its metadata or submitting a Lint job.
use super::*;
use rusqlite::OptionalExtension;
const RECHECK_MS: i64 = 15_000;
const EXPIRY_MS: i64 = 12 * 60 * 60 * 1000;

pub(super) fn delays(db: &Backend, input: &Input, now: i64) -> io::Result<(i64, i64)> {
    let (turns, heard) = writer::snapshot(&db.scratch, StoreKind::Main, |tx| {
        let turns = tx
            .query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("turn:{}", db.id)],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let heard = tx
            .prepare(
                "SELECT session_id||char(10)||agent_id FROM consumers WHERE worktree_id=?
            AND max(last_seen_at,coalesce(last_delivered_at,0))>=?",
            )?
            .query_map((&db.id, now - EXPIRY_MS), |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((turns, heard))
    })?;
    let turns = turns
        .as_deref()
        .map(squeal_json::parse)
        .transpose()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let in_turn =
        turns.is_some_and(|t| heard.iter().any(|key| t[key.as_str()]["turn"] == "in-turn"));
    let pause = if in_turn { RECHECK_MS } else { 0 };
    let slow = input.policy.policy.get("slow").unwrap();
    let idle = if slow["trigger"] == "idle" {
        pause
    } else {
        let ms = match slow["quietMs"] {
            Value::Int(n) => n,
            Value::Real(n) => n.ceil() as i64,
            _ => unreachable!(),
        };
        let left = input.at.saturating_add(ms).saturating_sub(now).max(0);
        if left == 0 && db.busy() {
            RECHECK_MS
        } else {
            left
        }
    };
    Ok((pause, idle))
}

// Release exactly these observed blobs. Decode and encode outside the writer;
// a racing release is not permission to overwrite another mapping.
pub(super) fn release(
    db: &Backend,
    tool: LintTool,
    paths: &[(String, String)],
    commit: bool,
) -> io::Result<()> {
    use squeal_lint::store::LintTx;
    if paths.is_empty() {
        return Ok(());
    }
    let mut updates = vec![];
    for name in ["release", "committed"] {
        if !commit && name == "committed" {
            continue;
        }
        let key = format!("lint-{name}:{}", lint_scope(&db.id, tool));
        let old = db.read(|tx| LintTx::new(tx).meta(&key))?;
        let mut map = old
            .as_deref()
            .and_then(|s| squeal_json::parse(s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        for (path, blob) in paths {
            map.insert(
                path,
                if name == "release" {
                    Value::from(blob)
                } else {
                    Value::from((blob, 0_i64))
                },
            );
        }
        updates.push((key, old, squeal_json::to_string(&map.into())));
    }
    db.write(move |tx| {
        let store = LintTx::new(tx);
        for (key, old, next) in &updates {
            if store.meta(key)? != *old {
                return Err(rusqlite::Error::InvalidQuery);
            }
            store.set_meta(key, next)?;
        }
        Ok(())
    })
}
