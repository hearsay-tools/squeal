//! Prepared side-store evidence for hook delivery (032-89).
//! Each read ends before the next store opens. See NOTES.md for the submission fence.
mod budget;
mod code;
mod lint;
mod patch;
mod progress;
pub use progress::Progress;
mod stop;

use budget::Budget;
pub(crate) use lint::open_files;
pub(crate) use stop::Guarded;
use stop::Seed;
pub use stop::{StopEvidence, StopSides};

pub(crate) use code::read_code;
pub use code::{Alongside, Code, Complexity, prepare_code, seed_code};
pub(crate) use lint::seed_lint_with;
pub use lint::{Lint, LintCheck, prepare_lint, seed_lint};
pub use patch::{Patch, Side, cleanup};

/// The display command arrives at prepare, not lifecycle open. Never search
/// for a placeholder in user text (e.g. a lint failure or runner name).
#[derive(Clone, Debug, PartialEq)]
pub struct RegistrationLine {
    pub before: String,
    pub after: Option<String>,
    pub in_progress: bool,
}

impl RegistrationLine {
    fn plain(before: String, in_progress: bool) -> Self {
        Self {
            before,
            after: None,
            in_progress,
        }
    }
    pub fn render(self, command: &str) -> String {
        match self.after {
            Some(after) => format!("{}{command}{after}", self.before),
            None => self.before,
        }
    }
}

use rusqlite::{Connection, Result};
use squeal_hooks::Generation;
use squeal_json::Value;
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
        self.since.is_none_or(|r| own(r, revision))
    }
}

fn own(r: &Registration, revision: i64) -> bool {
    let n = revision as f64;
    n > r.since && !r.gaps.iter().any(|&(a, b)| n > a && n <= b)
}

fn meta(db: &Connection, key: &str) -> Result<Option<String>> {
    Budget::ordinary().meta(db, key)
}

fn json(db: &Connection, key: &str) -> Result<Value> {
    Budget::ordinary().json(db, key)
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
