//! Match counted spans to V8, first by the closest end, then by unambiguous
//! starts. No entry may stand for both a wrapper and its nested function.
use crate::count::CodeRange;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

type Point = (i64, i64);
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(super) struct Span {
    pub start: Point,
    pub end: Point,
}
impl From<CodeRange> for Span {
    fn from(r: CodeRange) -> Self {
        Self {
            start: (r.start_line, r.start_column - 1),
            end: (r.end_line, r.end_column - 2),
        }
    }
}
impl Span {
    pub fn contains(self, b: Self) -> bool {
        self.start <= b.start && b.end <= self.end
    }
    fn foreign(self, spans: &Spans, outer: Self) -> bool {
        // If outer is inside self, it cannot contain a foreign function or
        // start before a function holding self. Otherwise either witness
        // starts in outer, or between outer's start and ours.
        if self.contains(outer) {
            return false;
        }
        spans
            .starting_in(outer.start, outer.end.max(self.start))
            .any(|i| {
                let s = spans.all[i];
                !self.contains(s)
                    && (outer.contains(s) || s.start > outer.start && s.contains(self))
            })
    }
}

/// Tree traversal emits functions in start order. Keep the original indexes
/// (especially for coincident ranges), falling back to a scan for other inputs.
pub(super) struct Spans<'a> {
    pub all: &'a [Span],
    ordered: bool,
}
impl<'a> Spans<'a> {
    pub fn new(all: &'a [Span]) -> Self {
        let ordered = all.is_sorted_by_key(|s| s.start) && all.iter().all(|s| s.start <= s.end);
        Self { all, ordered }
    }
    /// A superset only. A span inside [lo, hi] must start there, provided
    /// start <= end. A reversed counted range defeats that implication.
    /// Never assume that nesting is a tree, or discard equal endpoints.
    pub fn starting_in(&self, lo: Point, hi: Point) -> Range<usize> {
        if !self.ordered || hi < lo {
            return 0..self.all.len();
        }
        self.all.partition_point(|s| s.start < lo)..self.all.partition_point(|s| s.start <= hi)
    }
}
#[derive(Debug, Clone, Copy)]
pub(super) struct Hit {
    pub span: Span,
    pub ran: bool,
}
impl From<&[i64; 5]> for Hit {
    fn from(&[a, b, c, d, hit]: &[i64; 5]) -> Self {
        Self {
            span: Span {
                start: (a, b),
                end: (c, d),
            },
            ran: hit == 1,
        }
    }
}
pub(super) struct Matches {
    /// Original entry indexes, never offsets into the sorted search index.
    pub joined: Vec<Option<usize>>,
    pub conflicts: HashSet<Span>,
}

pub(super) fn matched(spans: &Spans, entries: &[Hit]) -> Matches {
    // Index positions, not hits: tie breaks and enclosing-hit fallback both
    // depend on input order. Equal spans are adjacent, even on one long line.
    let mut by_end: Vec<_> = (0..entries.len()).collect();
    by_end.sort_unstable_by_key(|&j| (entries[j].span.end, entries[j].span.start));
    let mut conflicts = HashSet::new();
    for pair in by_end.windows(2) {
        let (a, b) = (entries[pair[0]], entries[pair[1]]);
        if a.span == b.span && a.ran != b.ran {
            conflicts.insert(a.span);
        }
    }
    // Only propose candidates. Both passes below still enforce the complete
    // match predicates, independently of the index and its traversal order.
    let ending_in = |lo, hi| {
        let from = by_end.partition_point(|&j| entries[j].span.end < lo);
        by_end[from..]
            .iter()
            .copied()
            .take_while(move |&j| entries[j].span.end <= hi)
    };
    let mut pairs = Vec::new();
    for (i, &s) in spans.all.iter().enumerate() {
        let (row, col) = s.end;
        for j in ending_in((row, col.saturating_sub(2)), (row, col.saturating_add(2))) {
            let e = entries[j].span;
            let end = e.end.1.abs_diff(s.end.1);
            let line = s.start.0 - e.start.0;
            if e.end.0 != row || end > 2 || !(0..=1).contains(&line) || s.foreign(spans, e) {
                continue;
            }
            let after = line == 0 && e.start.1 > s.start.1;
            pairs.push(((end, after, line, s.start.1.abs_diff(e.start.1)), i, j));
        }
    }
    pairs.sort_unstable(); // Function and entry indexes preserve the stable TS tie break.
    let mut out = vec![None; spans.all.len()];
    let mut used = vec![false; entries.len()];
    for (_, i, j) in pairs {
        if out[i].is_none() && !used[j] {
            used[j] = true;
            out[i] = Some(j);
        }
    }
    while out.iter().any(Option::is_none) {
        let taken: HashSet<_> = out.iter().flatten().map(|&j| entries[j].span).collect();
        let mut options = Vec::new();
        let mut counts = HashMap::new();
        for (i, &s) in spans
            .all
            .iter()
            .enumerate()
            .filter(|(i, _)| out[*i].is_none())
        {
            let mut candidates = HashMap::new();
            let lo = s.start.max((s.end.0, i64::MIN));
            for j in ending_in(lo, s.end) {
                let e = entries[j].span;
                if e.end.0 != s.end.0
                    || e.end < s.start
                    || e.end >= s.end
                    || e.start > s.start
                    || s.start.0 - e.start.0 > 1
                    || taken.contains(&e)
                    || s.foreign(spans, e)
                {
                    continue;
                }
                if spans.starting_in(s.start, e.end).any(|k| {
                    let other = spans.all[k];
                    k != i
                        && out[k].is_none()
                        && s.contains(other)
                        && other.start <= e.end
                        && e.end <= other.end
                }) {
                    continue;
                }
                // Match the first original entry for a unique span, as a
                // linear find would, independent of the order of candidates.
                let first = candidates.entry(e).or_insert(j);
                *first = (*first).min(j);
            }
            for &e in candidates.keys() {
                *counts.entry(e).or_insert(0) += 1;
            }
            if candidates.len() == 1 {
                options.push((i, *candidates.values().next().unwrap()));
            }
        }
        let mut more = false;
        for (i, j) in options {
            if counts[&entries[j].span] == 1 {
                out[i] = Some(j);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    Matches {
        joined: out,
        conflicts,
    }
}

#[cfg(test)]
mod tests;
