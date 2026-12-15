//! Scratch-only store access for readers. Never create an absent database or migrate a
//! newer one. Keep failure of this independent channel out of test delivery.
use super::*;
use std::{path::Path, time::Duration};

pub enum LintRead<T> {
    Read(T),
    Off,
    Missing,
    Unreadable(String),
    Failed(rusqlite::Error),
}
impl<T> LintRead<T> {
    pub fn read_or_none(self) -> Option<T> {
        if let Self::Read(v) = self {
            Some(v)
        } else {
            None
        }
    }
    /// A missing store has not started yet; unreadable is not equivalent to empty.
    fn closed_as(self, empty: impl FnOnce(Option<String>) -> T) -> Option<T> {
        match self {
            Self::Read(v) => Some(v),
            Self::Missing => Some(empty(None)),
            Self::Unreadable(reason) => Some(empty(Some(reason))),
            _ => None,
        }
    }
}
#[derive(Clone, Copy)]
pub struct LintStoreSource<'a> {
    pub scratch: &'a Path,
    pub enabled: bool,
    pub blocking: bool,
    pub busy_timeout: Duration,
}
impl LintStoreSource<'_> {
    pub fn for_ack(mut self) -> Self {
        self.busy_timeout = self.busy_timeout.max(Duration::from_secs(1));
        self
    }
    pub fn with_lint<T>(&self, work: impl FnOnce(&LintStore) -> Result<T>) -> LintRead<T> {
        use rusqlite::ErrorCode;
        if !self.enabled {
            return LintRead::Off;
        }
        if !self.scratch.join("lint.sqlite").exists() {
            return LintRead::Missing;
        }
        match LintStore::open_with(self.scratch, false, self.busy_timeout) {
            Ok(db) => match work(&db) {
                Ok(v) => LintRead::Read(v),
                Err(e) => LintRead::Failed(e),
            },
            Err(rusqlite::Error::IntegralValueOutOfRange(0, version)) => {
                LintRead::Unreadable(format!(
                    "a newer Squeal made it (schema {version}; this one reads {LINT_SCHEMA_VERSION})"
                ))
            }
            Err(e)
                if matches!(
                    e.sqlite_error_code(),
                    Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                ) =>
            {
                LintRead::Unreadable(format!("the file is damaged (Error: {e})"))
            }
            Err(e) => LintRead::Failed(e),
        }
    }
    pub fn status(
        &self,
        id: &str,
        now: i64,
        since: Option<(Since, &CodeBound)>,
    ) -> Option<LintStatus> {
        self.with_lint(|db| lint_status(db, id, now, since))
            .closed_as(|unreadable| LintStatus {
                since: since.map(|s| s.0),
                linting: unreadable.is_none().then(LintProgress::default),
                reasons: LintReasons {
                    unreadable,
                    ..Default::default()
                },
                ..Default::default()
            })
    }
    pub fn register(&self, c: &Consumer, now: i64) -> Option<LintRegistration> {
        self.with_lint(|db| register_lint(db, c, now))
            .closed_as(|unreadable| LintRegistration {
                linting: unreadable.is_none().then(LintProgress::default),
                reasons: LintReasons {
                    unreadable,
                    ..Default::default()
                },
                ..Default::default()
            })
    }
    pub fn details(&self, id: &str, now: i64, paths: Option<&[String]>) -> Option<Value> {
        self.with_lint(|db| lint_details(db, id, now, paths))
            .closed_as(|unreadable| {
                let mut o = json::version();
                o.insert("files", array![]);
                o.insert("notLinted", array![]);
                o.insert("waiting", paths.unwrap_or_default());
                o.insert("pending", 0_i64);
                o.insert("stale", 0_i64);
                o.insert("unknown", 0_i64);
                o.insert("unknownFiles", array![]);
                if let Some(reason) = unreadable {
                    o.insert("unreadable", reason);
                } else {
                    LintProgress::default().append(&mut o);
                }
                o.into()
            })
    }
    pub fn changed(
        &self,
        id: &str,
        since: Option<(Since, &CodeBound)>,
        paths: Option<&[String]>,
    ) -> Option<Value> {
        self.with_lint(|db| lint_changed(db, id, since, paths))
            .closed_as(|unreadable| {
                let mut o = json::version();
                o.insert("since", json::scope(since.map(|s| s.0)));
                o.insert("entries", array![]);
                if let Some(reason) = unreadable {
                    o.insert("unreadable", reason);
                }
                o.into()
            })
    }
    pub fn stop(&self, id: &str, bound: Option<&CodeBound>) -> Option<Value> {
        if !self.blocking {
            return None;
        }
        self.with_lint(|db| lint_stop(db, id, self.blocking, bound))
            .read_or_none()
            .flatten()
    }
    pub fn acknowledge(&self, c: &Consumer, ack: &LintAck) -> LintRead<bool> {
        self.for_ack().with_lint(|db| acknowledge_lint(db, c, ack))
    }
}
