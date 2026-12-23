//! Timing is advisory: no estimate participates in selection or the exit code.
mod groups;
mod pool;
mod rate;
use super::*;
use queue::Queue;
use squeal_presence::host;
use squeal_states::reads::runs_in_flight;
use squeal_store::Snapshot;
use std::io::Write;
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
    factor: f64,
    done: usize,
    ms: i64,
) -> (usize, Option<i64>) {
    let mut times: Vec<_> = files.iter().filter_map(|f| duration(db, f)).collect();
    let n = times.len();
    if let Some(t) = rate::measured(
        done,
        ms,
        files.len(),
        times.iter().copied().fold(0., f64::max),
        factor,
    ) {
        return (n, Some(t));
    }
    if n == 0 || threshold && (n * 5 < files.len() || n < 10 && n * 2 < files.len()) {
        return (n, None);
    }
    times.sort_by(f64::total_cmp);
    let median = (times[n / 2] + times[(n - 1) / 2]) / 2.;
    let sum = times.iter().sum::<f64>() + (files.len() - n) as f64 * median;
    (
        n,
        Some(((sum / width as f64).max(times[n - 1]) * factor).ceil() as i64),
    )
}
pub(super) fn next(c: &Call, files: &[&File]) -> Option<i64> {
    if !c.store.is_file() {
        return None;
    }
    squeal_store::read(&c.store, StoreKind::Main, |db| {
        Ok(seconds(db, files, 1, false, 1., 0, 0).1)
    })
    .ok()
    .flatten()
}
fn factor(load: Option<f64>, cpus: i64) -> Option<f64> {
    let n = (load? / cpus.max(1) as f64 * 100.).round() / 100.;
    (n > 1.).then_some(n)
}
/// Both sides' estimates. Settings Rust refuses to read give none, and in text one line on
/// `err` says why; JSON keeps its shape (`"estimate": null`) and says nothing more.
pub(super) fn both(c: &Call, at: &Queue, now: &Queue, ms: i64, err: &mut dyn Write) -> Value {
    let queues = [at, now];
    let files = queues.map(|q| {
        let mut pending: Vec<_> = q
            .side
            .states
            .iter()
            .filter_map(|(f, s)| {
                (!s["pending"].is_null() && (c.paths.is_empty() || q.files.contains(f)))
                    .then_some(f)
            })
            .collect();
        pending.sort_by(|x, y| compare_utf16(&x.path, &y.path));
        pending
    });
    let done = queues.map(|q| {
        q.files
            .iter()
            .filter(|f| q.side.states.get(*f).is_some_and(known))
            .collect::<Vec<_>>()
    });
    let commit = at
        .tree
        .as_deref()
        .map(layout::worktree_id_of_real_path)
        .unwrap_or_default();
    let ids = [commit.as_str(), &c.own];
    let load = host::host_load();
    let widths = match pool::widths(c, load.cpus, ids, [files[0].len(), files[1].len()]) {
        Ok(widths) => widths,
        Err(e) => {
            if !c.args.json {
                let _ = writeln!(err, "squeal status --at: no time estimate: {e}");
            }
            return Value::Null;
        }
    };
    let factor = factor(load.one_minute, load.cpus);
    squeal_store::read(&c.store, StoreKind::Main, |db| {
        let mut work = [0, 1].map(|i| {
            groups::Work::read(
                queues[i].tree.as_deref().map(Path::new).unwrap_or(&c.root),
                db,
                &files[i],
                &done[i],
            )
        });
        let [a, b] = &mut work;
        a.share(b);
        b.share(a);
        let mut out = object! {};
        for (i, key) in ["commit", "now"].into_iter().enumerate() {
            let w = &work[i];
            let width = widths[i];
            let measurement = c.args.run.then_some((w.done, ms));
            let mut v = rate::estimate(&w.groups, width, factor, measurement, w.unknown);
            if !v.is_null() && !c.paths.is_empty() {
                let id = ids[i];
                let q = queues[i];
                let files = &files[i];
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
                    let done = files
                        .iter()
                        .find(|f| batch.contains(f))
                        .and_then(|f| w.owners.get(*f))
                        .map_or(w.done, |&i| w.groups[i].done);
                    let (known, whole) = seconds(
                        db,
                        &batch,
                        width,
                        true,
                        factor.unwrap_or(1.),
                        done,
                        if c.args.run { ms } else { 0 },
                    );
                    let left = whole.map(|n| (n - ran).max(0));
                    let total = v["seconds"].as_i64().zip(left).map(|(a, b)| a.max(b));
                    set(&mut v, "seconds", total);
                    let mut b = object! {
                        "named"=>named,"files"=>batch.len() as i64,"startedAt"=>run.started_at,
                        "ran"=>ran,"known"=>known as i64,"seconds"=>left
                    };
                    if batch.iter().all(|f| q.files.contains(*f)) {
                        set(&mut b, "alone", true);
                    }
                    set(&mut v, "batch", b);
                    break;
                }
            }
            set(&mut out, key, v);
        }
        Ok(out)
    })
    .unwrap_or(Value::Null)
}
