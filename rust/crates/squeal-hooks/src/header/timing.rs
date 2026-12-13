use super::J;
use std::collections::HashMap;

/// Last file duration and runner width/part at tier size. Default project width 1, part "".
#[derive(Clone, Copy)]
pub struct BoundFile<'a> {
    pub ms: Option<f64>,
    pub width: f64,
    pub part: &'a J,
}

/// Only completed tiers with an observed end contribute to overhead.
pub struct CompletedTier {
    pub started_at: f64,
    pub ended_at: f64,
    pub estimate_ms: f64,
}

#[derive(Clone, Copy)]
pub struct Timings<'a> {
    pub tier_size: usize,
    pub first_delays: &'a [f64],
    pub completed: &'a [CompletedTier],
}
impl Default for Timings<'_> {
    fn default() -> Self {
        Self {
            tier_size: 4,
            first_delays: &[],
            completed: &[],
        }
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.
    } else {
        values[mid]
    }
}

struct Part {
    sum: f64,
    longest: f64,
    count: f64,
    width: f64,
}
fn tier_estimate(tier: &[(f64, BoundFile)]) -> f64 {
    // Preserve Map insertion order, including for floating point addition.
    let mut parts: Vec<Part> = vec![];
    let mut indexes = HashMap::new();
    for (ms, f) in tier {
        let i = *indexes.entry(f.part).or_insert_with(|| {
            parts.push(Part {
                sum: 0.,
                longest: 0.,
                count: 0.,
                width: f64::INFINITY,
            });
            parts.len() - 1
        });
        let p = &mut parts[i];
        p.sum += ms;
        p.longest = p.longest.max(*ms);
        p.count += 1.;
        p.width = p.width.min(f.width.floor().max(1.));
    }
    parts.iter().fold(0., |sum, p| {
        let width = p.count.min(p.width);
        sum + (p.sum / width + (1. - 1. / width) * p.longest)
    })
}
impl Timings<'_> {
    /// The measured bound, before the feed fallback when nothing has been measured.
    pub fn bound_ms(&self, files: &[BoundFile]) -> f64 {
        let start = median(self.first_delays.to_vec()).max(0.);
        let overhead = median(
            self.completed
                .iter()
                .map(|t| t.ended_at - t.started_at - t.estimate_ms)
                .collect(),
        )
        .max(0.);
        let fallback = median(files.iter().filter_map(|f| f.ms).collect());
        let mut ordered: Vec<_> = files
            .iter()
            .map(|f| (f.ms.unwrap_or(fallback), *f))
            .collect();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tiers = ordered
            .chunks(self.tier_size.max(1))
            .fold(0., |sum, t| sum + (overhead + tier_estimate(t)));
        2. * (start + tiers)
    }
}
