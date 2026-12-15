//! Coverage evidence, scoring and transition rules (spec 015 D9).
mod join;
mod judge;
mod loaders;
mod matching;
mod seed;
mod step;
pub use join::{Joined, join_coverage};
pub use loaders::{Condition, Loader, Pending, Unknown};
pub use step::{Step, StepReport};

pub const FULL_COVERAGE: f64 = 0.95;
/// PHPUnit's full-coverage cutoff and Savoia's CRAP score.
pub fn score(complexity: f64, coverage: f64) -> f64 {
    if coverage >= FULL_COVERAGE {
        return complexity;
    }
    let missed = 1. - coverage.max(0.);
    complexity.powi(2) * missed.powf(3.) + complexity
}
