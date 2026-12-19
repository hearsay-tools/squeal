//! Timing is advisory: no estimate participates in selection or the exit code.
use super::*;
use queue::Queue;
use squeal_states::reads::runs_in_flight;
use squeal_store::Snapshot;
use std::time::{SystemTime, UNIX_EPOCH};

// Like gate history, use the larger of the file duration and the sum of
// its cases at the newest key, not the age or duration of the entire run.
fn duration(db: &Snapshot<'_>, f: &File) -> Option<f64> {
    db.connection()
        .query_row(
            "SELECT max(max(CASE WHEN c.kind='file' THEN r.duration_ms ELSE 0 END),
              sum(CASE WHEN c.kind='file' THEN 0 ELSE r.duration_ms END))
         FROM results r JOIN checks c ON c.id=r.check_id
         WHERE c.project=?1 AND c.test_path=?2 AND r.key=(
            SELECT r2.key FROM results r2 JOIN checks c2 ON c2.id=r2.check_id
            WHERE c2.project=?1 AND c2.test_path=?2
            ORDER BY r2.recorded_at DESC,r2.rowid DESC LIMIT 1)",
            (&f.project, &f.path),
            |r| r.get::<_, f64>(0),
        )
        .ok()
        .map(|ms| ms / 1000.)
}
fn seconds(
    db: &Snapshot<'_>,
    files: &[&File],
    width: usize,
    threshold: bool,
) -> (usize, Option<i64>) {
    let mut times: Vec<_> = files.iter().filter_map(|f| duration(db, f)).collect();
    let n = times.len();
    if n == 0 || threshold && (n * 5 < files.len() || n < 10 && n * 2 < files.len()) {
        return (n, None);
    }
    times.sort_by(f64::total_cmp);
    let median = (times[n / 2] + times[(n - 1) / 2]) / 2.;
    let sum = times.iter().sum::<f64>() + (files.len() - n) as f64 * median;
    (
        n,
        Some((sum / width as f64).max(times[n - 1]).ceil() as i64),
    )
}
pub(super) fn next(c: &Call, files: &[&File]) -> Option<i64> {
    if !c.store.is_file() {
        return None;
    }
    squeal_store::read(&c.store, StoreKind::Main, |db| {
        Ok(seconds(db, files, 1, false).1)
    })
    .ok()
    .flatten()
}
pub(super) fn side(c: &Call, q: &Queue) -> Value {
    let mut files: Vec<_> = q
        .files
        .iter()
        .filter(|f| {
            q.side
                .states
                .get(*f)
                .is_some_and(|s| !s["pending"].is_null())
        })
        .collect();
    if files.is_empty() {
        return Value::Null;
    }
    files.sort_by(|x, y| compare_utf16(&x.path, &y.path));
    let id = q.tree.as_deref().map(layout::worktree_id_of_real_path);
    let width = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(files.len());
    let count = files.len() as i64;
    squeal_store::read(&c.store, StoreKind::Main, |db| {
        let (known, time) = seconds(db, &files, width, true);
        let basis = match time {
            None => "unknown",
            Some(_) if known * 2 < files.len() => "guess",
            Some(_) => "durations",
        };
        let mut v = object! {"files"=>count,"width"=>width as i64};
        if time.is_none() {
            set(&mut v, "seconds", Value::Null);
        }
        set(&mut v, "basis", basis);
        set(&mut v, "known", known as i64);
        if let Some(seconds) = time {
            set(&mut v, "seconds", seconds);
        }
        if !c.paths.is_empty() {
            let id = id.as_ref().unwrap_or(&c.own);
            let start = db
                .connection()
                .query_row(
                    "SELECT daemon_started_at FROM worktrees WHERE id=?",
                    [id],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or_default();
            for run in runs_in_flight(db, id, start)?.iter().rev() {
                let batch: Vec<_> = run.test_files.iter().collect();
                let named: Vec<_> = files
                    .iter()
                    .filter(|f| batch.contains(f))
                    .map(|f| f.json())
                    .collect();
                if named.is_empty() {
                    continue;
                }
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as i64;
                let ran = ((now - run.started_at).max(0) + 500) / 1000;
                let (known, whole) = seconds(db, &batch, width, true);
                let mut b = object! {
                    "named"=>named,"files"=>batch.len() as i64,"startedAt"=>run.started_at,
                    "ran"=>ran,"known"=>known as i64,"seconds"=>whole.map(|n|(n-ran).max(0))
                };
                if batch.iter().all(|f| q.files.contains(*f)) {
                    set(&mut b, "alone", true);
                }
                set(&mut v, "batch", b);
                break;
            }
        }
        Ok(v)
    })
    .unwrap_or(Value::Null)
}
