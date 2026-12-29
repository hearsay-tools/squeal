//! 032-1133. Like `store/prune.ts`, count used pages, not WAL or log
//! bytes. Evict cold sets first and the newest main results last. A key
//! current anywhere stays, even when the remaining pages exceed the cap.
use super::*;

/// The longest retention and largest explicit cap across registered trees.
pub(super) fn limits(cleaner: &Cleaner<'_>) -> io::Result<Option<(f64, Option<i64>)>> {
    let (mut longest, mut largest) = (None, None);
    for worktree in removal::registered(&cleaner.service.scratch)? {
        cleaner.going()?;
        let Ok(loaded) = load_bounded_policy(Path::new(&worktree.root)) else {
            continue;
        };
        let number = |name: &str| match loaded.policy.get("store")?[name] {
            Value::Int(n) => Some(n as f64),
            Value::Real(n) => Some(n),
            _ => None,
        };
        longest = longest
            .into_iter()
            .chain(number("retentionDays"))
            .reduce(f64::max);
        largest = largest
            .into_iter()
            .chain(number("maxSizeMb"))
            .reduce(f64::max);
    }
    Ok(longest.map(|days| (days, largest.map(|mb| (mb * 1048576.) as i64))))
}

const USED: &str = "SELECT (page_count-freelist_count)*page_size
    FROM pragma_page_count,pragma_freelist_count,pragma_page_size";
const FREE: &str = "PRAGMA freelist_count";
const BATCH: usize = 32;

type Cursor = (i64, i64);
type Candidate = (Cursor, String);

// A tuple comparison with an implicit rowid can seek back to the start of
// the same timestamp on every page. Seek past ties explicitly, then ahead.
pub(super) const TIED: &str =
    "SELECT last_used_at,rowid,key FROM results INDEXED BY results_by_last_use
    WHERE last_used_at=? AND rowid>? ORDER BY last_used_at,rowid LIMIT ?";
const NEXT: &str = "SELECT last_used_at,rowid,key FROM results INDEXED BY results_by_last_use
    WHERE last_used_at>? ORDER BY last_used_at,rowid LIMIT ?";

fn due<'a>(tx: &'a Transaction<'_>, tier: &str) -> Result<rusqlite::Statement<'a>> {
    tx.prepare(&format!(
        "SELECT {tier}
        AND EXISTS (SELECT 1 FROM results WHERE rowid=?2 AND key=?3 AND last_used_at=?1)
        AND NOT EXISTS (SELECT 1 FROM results INDEXED BY results_by_key
            WHERE key=?3 AND last_used_at>?1)"
    ))
}

pub(super) fn page(
    tx: &Transaction<'_>,
    tier: &str,
    after: Cursor,
    most: usize,
) -> Result<(Option<Cursor>, Vec<Candidate>)> {
    let row = |r: &rusqlite::Row<'_>| Ok(((r.get(0)?, r.get(1)?), r.get(2)?));
    let mut keys: Vec<Candidate> = tx
        .prepare(TIED)?
        .query_map((after.0, after.1, most as i64), row)?
        .collect::<Result<_>>()?;
    if keys.len() < most {
        let mut next = tx.prepare(NEXT)?;
        for key in next.query_map((after.0, (most - keys.len()) as i64), row)? {
            keys.push(key?);
        }
    }
    let cursor = keys.last().map(|k| k.0);
    let mut ask = due(tx, tier)?;
    let mut seen = HashSet::new();
    let mut found = vec![];
    for ((at, id), key) in keys {
        if seen.insert((at, key.clone())) && ask.query_row((at, id, &key), |r| r.get(0))? {
            found.push(((at, id), key));
        }
    }
    Ok((cursor, found))
}

// Recheck under the write lock. Returning the ids through DELETE avoids a
// scan for orphaned failure texts after each batch. No partial result sets.
pub(super) fn take(
    tx: &Transaction<'_>,
    tier: &str,
    keys: &[Candidate],
    cap: i64,
    named: &HashSet<String>,
) -> Result<(usize, bool)> {
    let end = Instant::now() + HOLD;
    let mut ask = due(tx, tier)?;
    let mut size = tx.prepare(USED)?;
    let mut remove = tx.prepare("DELETE FROM results WHERE key=? RETURNING failure_id")?;
    let mut text = tx.prepare(
        "DELETE FROM failure_texts WHERE id=?1
        AND NOT EXISTS (SELECT 1 FROM results WHERE failure_id=?1)",
    )?;
    let mut rows = 0;
    for (i, ((at, id), key)) in keys.iter().enumerate() {
        if i > 0 && (rows >= BATCH || Instant::now() >= end) {
            return Ok((i, false));
        }
        if size.query_row([], |r| r.get::<_, i64>(0))? <= cap {
            return Ok((i, true));
        }
        if !ask.query_row((at, id, key), |r| r.get::<_, bool>(0))? {
            continue;
        }
        let mut deleted = remove.query([key])?;
        while let Some(row) = deleted.next()? {
            rows += 1;
            if let Some(id) = row.get::<_, Option<String>>(0)?
                && !named.contains(&id)
            {
                text.execute([id])?;
            }
        }
    }
    Ok((keys.len(), false))
}

impl Cleaner<'_> {
    pub(super) fn evict(&mut self, cap: i64, named: &Arc<HashSet<String>>) -> io::Result<()> {
        for tier in [UNPROTECTED, UNUSED] {
            if !self.claim()? {
                return Err(Stopped.into());
            }
            let mut cursor = (i64::MIN, i64::MIN);
            loop {
                let (last, due) = self.read(Main, |tx, most| {
                    if tx.query_row(USED, [], |r| r.get::<_, i64>(0))? <= cap {
                        return Ok((None, vec![]));
                    }
                    page(tx, tier, cursor, most)
                })?;
                let Some(next) = last else { break };
                cursor = next;
                let (due, mut from) = (Arc::new(due), 0);
                while from < due.len() {
                    self.moment()?;
                    let (start, keys, named) = (Instant::now(), due.clone(), named.clone());
                    let job = Job::new("cleaner", Priority::Prune, move |tx| {
                        take(tx, tier, &keys[from..], cap, &named)
                    });
                    let (done, met) = self.write(Main, job.declared(Effect::no_result))?;
                    self.pause(start)?;
                    if met {
                        return Ok(());
                    }
                    from += done;
                }
            }
        }
        Ok(())
    }

    /// Same eight-page steps as stable. Re-enter the queue after HOLD, and
    /// stop if a step made no progress, including on a non-incremental DB.
    pub(super) fn vacuum(&mut self, kind: StoreKind) -> io::Result<()> {
        let mut free = self.read(kind, |tx, _| tx.query_row(FREE, [], |r| r.get::<_, i64>(0)))?;
        if free > 0 && !self.claim()? {
            return Err(Stopped.into());
        }
        while free > 0 {
            self.moment()?;
            let start = Instant::now();
            let job = Job::new("cleaner", Priority::Prune, vacuum_step);
            let left = self.write(kind, job.declared(Effect::no_result))?;
            self.pause(start)?;
            if left >= free {
                break;
            }
            free = left;
        }
        Ok(())
    }
}

pub(super) fn vacuum_step(tx: &Transaction<'_>) -> Result<i64> {
    let end = Instant::now() + HOLD;
    let mut count = tx.prepare(FREE)?;
    let mut step = tx.prepare("PRAGMA incremental_vacuum(8)")?;
    let mut before = count.query_row([], |r| r.get::<_, i64>(0))?;
    loop {
        let mut rows = step.query([])?;
        while rows.next()?.is_some() {}
        let left = count.query_row([], |r| r.get::<_, i64>(0))?;
        if left == 0 || left >= before || Instant::now() >= end {
            return Ok(left);
        }
        before = left;
    }
}
