//! Observe the direct CLI's fixture, never its socket. Times below are
//! relative to the parent's observation of body entry, not the CLI clock.
use super::Repo;
use rusqlite::{Connection, OpenFlags};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub(super) fn store(r: &Repo) -> Connection {
    Connection::open_with_flags(
        r.root.join(".git/squeal/store.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap()
}

pub(super) fn key(db: &Connection, pending: Option<&str>) -> String {
    db.query_row(
        "SELECT key FROM test_file_keys WHERE project='app' AND path='x.test.mjs' AND pending IS ?",
        [pending],
        |row| row.get(0),
    )
    .unwrap()
}

pub(super) fn passed(db: &Connection, key: &str) -> bool {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM results r JOIN checks c ON r.check_id=c.id
         WHERE c.project='app' AND c.test_path='x.test.mjs' AND c.kind='file'
         AND r.key=? AND r.outcome='pass')",
        [key],
        |row| row.get(0),
    )
    .unwrap()
}

#[derive(Debug)]
pub(super) struct Evidence {
    pub consumed_by: Option<Duration>,
    pub absent_at: Duration,
    pub present_by: Option<Duration>,
}

/// One autocommit statement per sample. A read error fails the fixture,
/// never counts as absence. Include a fresh read after reaping the child,
/// even if the pass was already visible. Bound late diagnostics separately.
pub(super) fn observe(
    db: Connection,
    key: &str,
    consumed: &Path,
    entered: Instant,
    absent_at: Duration,
    exited: &AtomicBool,
) -> Evidence {
    let mut evidence = Evidence {
        consumed_by: None,
        absent_at,
        present_by: None,
    };
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        let reaped = exited.load(Ordering::Acquire);
        if evidence.consumed_by.is_none() && consumed.try_exists().unwrap() {
            evidence.consumed_by = Some(entered.elapsed());
        }
        let before = entered.elapsed();
        if passed(&db, key) {
            evidence.present_by.get_or_insert(entered.elapsed());
        } else {
            assert!(
                evidence.present_by.is_none(),
                "pass vanished: {key}, {evidence:?}"
            );
            evidence.absent_at = before;
        }
        if (reaped && evidence.present_by.is_some() && evidence.consumed_by.is_some())
            || Instant::now() >= by
        {
            return evidence;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

impl Evidence {
    /// Before spawn bounds CLI start from below. Reap minus the reported
    /// (truncated) wait bounds start from above. Neither dates the last read.
    pub fn classify(
        &self,
        before_spawn: Duration,
        reaped: Duration,
        waited: Duration,
    ) -> &'static str {
        let wait = Duration::from_millis(2500);
        let earliest = before_spawn + wait;
        let latest = reaped.saturating_sub(waited) + wait;
        if self.absent_at >= latest {
            "late: still absent after deadline"
        } else if self.present_by.is_some_and(|at| at < earliest) {
            "published before deadline; on timeout possible missed read (last read unobserved)"
        } else {
            "uncertain: publication bracket overlaps deadline"
        }
    }
}

#[test]
fn a_straddling_sample_cannot_date_publication_or_the_last_read() {
    let ms = Duration::from_millis;
    let classify = |absent, present| {
        Evidence {
            consumed_by: Some(ms(1970)),
            absent_at: ms(absent),
            present_by: Some(ms(present)),
        }
        .classify(ms(5), ms(2530), ms(2500))
    };
    // The true deadline is between 2505 and 2530 ms after observed entry.
    assert!(classify(2490, 2500).starts_with("published before"));
    assert!(classify(2490, 2540).starts_with("uncertain"));
    assert!(classify(2510, 2540).starts_with("uncertain"));
    assert!(classify(2540, 2550).starts_with("late"));
}
