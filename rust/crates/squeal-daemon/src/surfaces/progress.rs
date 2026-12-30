//! Compact owner observations use the same committed rows as the hook cuts.
//! They never certify currency before the publishing writer has replied.
use rusqlite::{Connection, Result};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub revision: Option<i64>,
    pub pending: bool,
    pub problem: bool,
    pub fail: i64,
    pub unknown: i64,
    pub wake_at: Option<i64>,
    /// Failure counts by measure: complexity, CRAP and uncovered.
    pub measures: Option<[i64; 3]>,
}

impl Progress {
    pub(crate) fn code(db: &Connection, worktree: &str) -> Result<Self> {
        db.query_row(
            "SELECT count(*) FILTER(WHERE outcome='fail' AND measure='complexity'),
                    count(*) FILTER(WHERE outcome='fail' AND measure='crap'),
                    count(*) FILTER(WHERE outcome='fail' AND measure='uncovered'),
                    count(*) FILTER(WHERE outcome='unknown'),
                    count(*) FILTER(WHERE outcome='pending')>0
             FROM states WHERE worktree_id=? AND outcome!='pass'",
            [worktree],
            |r| {
                let measures = [r.get(0)?, r.get(1)?, r.get(2)?];
                Ok(Self {
                    fail: measures.iter().sum(),
                    measures: Some(measures),
                    unknown: r.get(3)?,
                    pending: r.get(4)?,
                    ..Self::default()
                })
            },
        )
    }
    pub(crate) fn lint(db: &Connection, worktree: &str) -> Result<Self> {
        db.query_row(
            "SELECT count(*) FILTER(WHERE outcome='fail' AND stale=0),
                    count(*) FILTER(WHERE outcome='unknown'),
                    count(*) FILTER(WHERE outcome='pending' OR stale!=0)>0
             FROM states WHERE worktree_id=?",
            [worktree],
            |r| {
                Ok(Self {
                    fail: r.get(0)?,
                    unknown: r.get(1)?,
                    pending: r.get(2)?,
                    ..Self::default()
                })
            },
        )
    }
}
