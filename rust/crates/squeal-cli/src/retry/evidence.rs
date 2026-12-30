//! Keep missing files, unlisted revisions and keyed files without results distinct.
use super::{Answer, Request, TestFileRef};
use rusqlite::{Connection, OptionalExtension, Result};
use squeal_json::Value;
use squeal_policy::{facts::PolicyFacts, load_policy};
use squeal_text::words::cap;
use std::{os::unix::fs::MetadataExt, path::Path};

fn meta(db: &Connection, name: &str) -> Result<Option<String>> {
    db.query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
        .optional()
}

/// Why an unkeyed test may still be awaiting discovery, as of this store read.
pub(crate) fn unlisted(
    db: &Connection,
    id: &str,
    file: &std::fs::Metadata,
) -> Result<Option<String>> {
    let changed = file.ctime() * 1000 + file.ctime_nsec() / 1_000_000;
    let keyed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM test_file_keys WHERE worktree_id=?)",
        [id],
        |r| r.get(0),
    )?;
    if !keyed {
        return Ok(Some(
            "the daemon has not listed this worktree's test files yet".into(),
        ));
    }
    let rev: i64 = db.query_row(
        "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
        [id],
        |r| r.get(0),
    )?;
    let listed = meta(db, &format!("refined.{id}"))?
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(rev)
        .min(rev);
    let scanned = meta(db, &format!("daemon-bootstrapped:{id}"))?
        .and_then(|s| s.split_whitespace().next()?.parse::<i64>().ok());
    let at: Option<i64> = db
        .query_row(
            "SELECT created_at FROM revisions WHERE worktree_id=? AND number=?",
            (id, listed),
            |r| r.get(0),
        )
        .optional()?;
    Ok(at.max(scanned).filter(|&time| changed > time).map(|_| {
        if rev > listed {
            format!("revision {rev} is not listed yet")
        } else {
            format!("it changed after revision {rev}, the newest the daemon listed")
        }
    }))
}

impl Request<'_> {
    pub(super) fn not_keyed(&self, db: &Connection) -> rusqlite::Result<Answer> {
        let path = self.path;
        let setup: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM known_states s JOIN checks c ON c.id=s.check_id
             WHERE s.worktree_id=? AND c.test_path=? AND c.kind='setup' AND s.outcome='fail')",
            (self.id, path),
            |r| r.get(0),
        )?;
        if setup {
            return Ok((
                1,
                format!(
                    "Not retried: {path} is a global setup, which has no inputs to retry at; its FAIL clears when a run of its project starts, as the next edit or squeal run --all does."
                ),
            ));
        }
        let Ok(meta) = self.root.join(path).metadata() else {
            return Ok((
                1,
                format!("Not retried: {path} does not exist in this worktree."),
            ));
        };
        if meta.is_file()
            && crate::test_names::TestNames::new(
                self.root,
                &Value::Object(load_policy(self.root).policy),
            )
            .may_list(path)
        {
            let why = unlisted(db, self.id, &meta)?;
            if let Some(why) = why {
                return Ok((
                    3,
                    format!(
                        "Not listed yet: {path} has no key because {why}, so it has nothing to retry; a new test file is queued once its revision is listed, without a retry. {} waits for that listing and its result.",
                        self.wait_command()
                    ),
                ));
            }
        }
        Ok((
            1,
            format!("Not retried: {path} is not a test file Squeal has keyed in this worktree."),
        ))
    }
    pub(super) fn unbound(&self, db: &Connection) -> Result<Option<String>> {
        let summary = meta(db, &format!("remote-summary:{}", self.id))?;
        Ok(squeal_sections::remote::dormant_not_run(summary.as_deref())
            .filter(|s| s.contains("waiting for a lease") || s.contains("no pool is free"))
            .map(|s| s.trim_start_matches("not run: ").to_owned()))
    }
    pub(super) fn unknown(&self, db: &Connection, file: &TestFileRef, key: &str) -> Result<String> {
        let facts = meta(db, &format!("unknown-files:{}", self.id))?
            .and_then(|raw| squeal_json::parse(&raw).ok());
        let reason = facts
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .find(|row| row["key"] == key && row["testFile"] == file.json())
            .and_then(|row| row["reason"].as_str());
        let summary: Option<Option<String>> = db
            .query_row(
                "SELECT s.summary FROM known_states s JOIN checks c ON c.id=s.check_id
             WHERE s.worktree_id=? AND c.project=? AND c.test_path=? AND c.kind!='setup'
             ORDER BY s.validity='unknown' DESC LIMIT 1",
                (self.id, &file.project, &file.path),
                |r| r.get(0),
            )
            .optional()?;
        let fallback = match &summary {
            Some(Some(s)) => s,
            Some(None) => "no reason was kept",
            None if load_policy(self.root)
                .policy
                .get("baseline")
                .is_some_and(|p| p["onStart"] == "lookup-only") =>
            {
                "never run at this key: the baseline is lookup-only"
            }
            None => "never run at this key",
        };
        let line = reason
            .unwrap_or(fallback)
            .lines()
            .next()
            .unwrap_or_default()
            .trim();
        Ok(format!("unknown: {}", cap(&line.into(), 300.)))
    }
}

pub(super) struct Lanes {
    policy: PolicyFacts,
    files: Vec<Value>,
}
impl Lanes {
    pub fn read(root: &Path) -> Option<Self> {
        use std::time::{Duration, Instant};
        let live =
            super::Live::connect(root, Instant::now() + Duration::from_secs(2), false).ok()?;
        let state = live.inventory(false).ok()?;
        if state["observation"]["ready"].as_bool() != Some(true) {
            return None;
        }
        Some(Self {
            policy: PolicyFacts::of(root, &load_policy(root)).ok()?,
            files: state["files"].as_array()?.clone(),
        })
    }
    pub fn hold(
        &self,
        file: &TestFileRef,
        key: &str,
    ) -> Option<squeal_text::retry_views::HoldWait> {
        use squeal_text::{retry_views::HoldWait, views::Moment};
        let group = self
            .policy
            .group_of(&file.project, &file.path.encode_utf16().collect::<Vec<_>>());
        group.index?;
        // A lane with running work needs evidence about that run, not the
        // default group text. Never infer a lane from an old store alone.
        if !self.files.iter().any(|r| {
            r["key"] == key
                && r["path"] == file.path.as_str()
                && r["project"] == file.project.as_str()
                && r["phase"] == "settled"
        }) {
            return None;
        }
        Some(HoldWait::Group {
            group: group.name.clone(),
            at: Moment::decode(&Value::String(group.at.clone()), "at").ok()?,
            after: group.after.clone(),
            lane: None,
        })
    }
}
