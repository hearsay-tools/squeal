//! Match counted spans to V8, first by the closest end, then by unambiguous
//! starts. No entry may stand for both a wrapper and its nested function.
use crate::count::CodeRange;
use std::collections::{HashMap, HashSet};

type Point = (i64, i64);
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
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
    fn foreign(self, spans: &[Span], outer: Self) -> bool {
        spans.iter().any(|&s| {
            !self.contains(s) && (outer.contains(s) || s.start > outer.start && s.contains(self))
        })
    }
}
#[derive(Clone, Copy)]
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
pub(super) fn matched(spans: &[Span], entries: &[Hit]) -> Vec<Option<Hit>> {
    let mut by_end = HashMap::<i64, Vec<usize>>::new();
    for (j, h) in entries.iter().enumerate() {
        by_end.entry(h.span.end.0).or_default().push(j);
    }
    let mut pairs = Vec::new();
    for (i, &s) in spans.iter().enumerate() {
        for &j in by_end.get(&s.end.0).into_iter().flatten() {
            let e = entries[j].span;
            let end = e.end.1.abs_diff(s.end.1);
            let line = s.start.0 - e.start.0;
            if end > 2 || !(0..=1).contains(&line) || s.foreign(spans, e) {
                continue;
            }
            let after = line == 0 && e.start.1 > s.start.1;
            pairs.push(((end, after, line, s.start.1.abs_diff(e.start.1)), i, j));
        }
    }
    pairs.sort_unstable(); // Function and entry indexes preserve the stable TS tie break.
    let mut out = vec![None; spans.len()];
    let mut used = HashSet::new();
    for (_, i, j) in pairs {
        if out[i].is_none() && used.insert(j) {
            out[i] = Some(entries[j]);
        }
    }
    while out.iter().any(Option::is_none) {
        let taken: HashSet<_> = out.iter().flatten().map(|h| h.span).collect();
        let mut options = Vec::new();
        let mut counts = HashMap::new();
        for (i, &s) in spans.iter().enumerate().filter(|(i, _)| out[*i].is_none()) {
            let mut candidates = HashSet::new();
            for &j in by_end.get(&s.end.0).into_iter().flatten() {
                let e = entries[j].span;
                if e.end >= s.end
                    || e.start > s.start
                    || s.start.0 - e.start.0 > 1
                    || e.end < s.start
                    || taken.contains(&e)
                    || s.foreign(spans, e)
                {
                    continue;
                }
                if spans.iter().enumerate().any(|(k, &other)| {
                    k != i
                        && out[k].is_none()
                        && s.contains(other)
                        && other.start <= e.end
                        && e.end <= other.end
                }) {
                    continue;
                }
                if candidates.insert(e) {
                    *counts.entry(e).or_insert(0) += 1;
                }
            }
            if candidates.len() == 1 {
                options.push((i, *candidates.iter().next().unwrap()));
            }
        }
        let mut more = false;
        for (i, e) in options {
            if counts[&e] == 1 {
                out[i] = entries.iter().find(|h| h.span == e).copied();
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    out
}
