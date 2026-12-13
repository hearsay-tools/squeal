//! Prepared side-store evidence for hook delivery (032-89).
//! Each read ends before the next store opens. See NOTES.md for the submission fence.
mod code;
mod lint;
mod patch;

pub use code::{Alongside, Code, Complexity, prepare_code, seed_code};
pub use lint::{Lint, LintCheck, prepare_lint, seed_lint};
pub use patch::{Patch, Side, cleanup};

use rusqlite::{Connection, OptionalExtension, Result};
use squeal_hooks::Generation;
use squeal_json::{Value, parse};
use squeal_store::repos::{Consumer, Registration};

/// The main writer owns generation assignment. Never derive it from a clock.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub consumer: Consumer,
    pub generation: Generation,
}

/// At Stop, test or gated news admits both. Commit-only news admits a clean
/// lint summary but does not by itself admit code (delivery.ts:335-344).
#[derive(Clone, Copy)]
pub enum Boundary {
    Tool,
    Stop { ride: bool },
    CommitOnlyStop,
    Waiter,
}

impl Boundary {
    pub fn admits_code(self, lint_news: bool) -> bool {
        !matches!(self, Self::Waiter)
            && (matches!(self, Self::Tool | Self::Stop { ride: true }) || lint_news)
    }
}

/// Registration bounds must already include start scans after registration/resume.
#[derive(Clone, Copy)]
pub struct Read<'a> {
    pub target: &'a Target,
    pub at: i64,
    pub since: Option<&'a Registration>,
    pub boundary: Boundary,
    pub command: &'a str,
    pub blocking: bool,
}

impl Read<'_> {
    fn own(&self, revision: i64) -> bool {
        let n = revision as f64;
        self.since
            .is_none_or(|r| n > r.since && !r.gaps.iter().any(|&(a, b)| n > a && n <= b))
    }
}

fn meta(db: &Connection, key: &str) -> Result<Option<String>> {
    db.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
}

fn json(db: &Connection, key: &str) -> Result<Value> {
    Ok(meta(db, key)?
        .and_then(|s| parse(&s).ok())
        .unwrap_or(Value::Null))
}

fn set(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
        [key, value],
    )?;
    Ok(())
}

fn plural(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

fn list(names: &[String], cap: usize) -> String {
    if names.len() <= cap {
        names.join(", ")
    } else {
        format!("{} and {} more", names[..cap].join(", "), names.len() - cap)
    }
}
