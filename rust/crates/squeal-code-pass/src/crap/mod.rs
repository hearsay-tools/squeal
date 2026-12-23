//! Coverage evidence, scoring and transition rules (spec 015 D9).
mod batch;
mod evidence;
mod memory;
mod signature;
mod snapshot;
pub use batch::Batch;
pub use snapshot::{Cursor, Plan, Snapshot, Work};
mod join;
mod judge;
mod loaders;
mod matching;
mod seed;
mod step;
pub use join::{Joined, join_coverage};
pub use loaders::{Condition, Loader, Names, Pending, Unknown, Walk};
pub use memory::Memory;
pub use step::{Step, StepReport};

pub const FULL_COVERAGE: f64 = 0.95;

/// PHPUnit's full-coverage cutoff and Savoia's CRAP score.
///
/// Spec 032 D14/D15 (`docs/specifications/032-rust-core/status.md`, Wave 9b B4):
/// new judgments follow Node 26's IEEE-754 result, regardless of the host Node.
/// Keep `powf(3.0)` and compare without rounding. At CC 36 and 1/6 coverage,
/// Node 22 gives 786 (PASS at 786), but Node 26 gives 786.0000000000001 (FAIL).
/// Keep stored states until an edit, coverage change or recount rejudges them.
/// A boundary can then cross once, as on a Node 22 to 26 upgrade.
pub fn score(complexity: f64, coverage: f64) -> f64 {
    if coverage >= FULL_COVERAGE {
        return complexity;
    }
    let missed = 1. - coverage.max(0.);
    complexity * complexity * missed.powf(3.0) + complexity
}
