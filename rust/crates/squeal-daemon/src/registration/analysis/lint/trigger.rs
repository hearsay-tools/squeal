//! Observe the main-store consumer cut before starting lint. Never hold the
//! Main snapshot while decoding its metadata or submitting a Lint job.
use super::*;
const RECHECK_MS: i64 = turns::RECHECK_MS as i64;

pub(super) fn delays(db: &Backend, input: &Input, now: i64) -> io::Result<(i64, i64)> {
    let in_turn = turns::in_turn(&db.scratch, &db.id, now)?;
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
