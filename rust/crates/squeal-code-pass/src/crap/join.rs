//! A function owns its lines except the interiors of nested functions. Only
//! records proving the function ran can contribute covered lines.
use super::matching::{Hit, Span, matched};
use crate::{count::FunctionCount, store::CoverageSource};
use std::collections::HashSet;

#[derive(Debug, PartialEq)]
pub struct Joined {
    pub lines: i64,
    pub covered: i64,
    pub ran: Option<bool>,
    pub run_by: Vec<usize>,
    pub coverage: f64,
}
fn has(bytes: &[u8], line: i64) -> bool {
    let bit = (line - 1) as usize;
    bytes
        .get(bit / 8)
        .is_some_and(|b| b & (1 << (bit % 8)) != 0)
}
struct Record<'a> {
    source: &'a CoverageSource,
    hits: Vec<Hit>,
    joined: Vec<Option<Hit>>,
}
impl Record<'_> {
    fn ran(&self, i: usize, s: Span, lines: &[i64]) -> Option<bool> {
        if let Some(h) = self.joined[i] {
            if self
                .hits
                .iter()
                .any(|other| h.span == other.span && h.ran != other.ran)
            {
                return None;
            }
            return Some(h.ran);
        }
        let mut inner: Option<Hit> = None;
        for &h in &self.hits {
            if h.span.contains(s)
                && inner
                    .is_none_or(|old| old.span.contains(h.span) && (old.span != h.span || h.ran))
            {
                inner = Some(h);
            }
        }
        if inner.is_some_and(|h| !h.ran) {
            return Some(false);
        }
        let mut ran = None;
        for &line in lines {
            if line > s.start.0 && line < s.end.0 && has(&self.source.lines, line) {
                if has(&self.source.covered, line) {
                    return Some(true);
                }
                ran = Some(false);
            }
        }
        ran
    }
}
fn own_lines(i: usize, s: Span, spans: &[Span]) -> Vec<i64> {
    let mut inner = HashSet::new();
    for (j, &other) in spans.iter().enumerate() {
        if i != j && s.contains(other) && !(other.contains(s) && j < i) {
            inner.extend(other.start.0 + 1..other.end.0);
        }
    }
    (s.start.0..=s.end.0)
        .filter(|l| !inner.contains(l))
        .collect()
}
/// `bound` counts every owned line, not just executable ones, when some records are missing.
pub fn join_coverage(
    functions: &[FunctionCount],
    sources: &[&CoverageSource],
    bound: bool,
) -> Vec<Joined> {
    let spans: Vec<_> = functions.iter().map(|f| Span::from(f.range)).collect();
    let records: Vec<_> = sources
        .iter()
        .map(|source| {
            let hits: Vec<_> = source.functions.iter().map(Hit::from).collect();
            Record {
                source,
                joined: matched(&spans, &hits),
                hits,
            }
        })
        .collect();
    spans
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let lines = own_lines(i, s, &spans);
            let mut ran = Some(false);
            let mut run_by = Vec::new();
            for (j, r) in records.iter().enumerate() {
                match r.ran(i, s, &lines) {
                    Some(true) => run_by.push(j),
                    None => ran = None,
                    _ => (),
                }
            }
            if !run_by.is_empty() {
                ran = Some(true);
            }
            let mut covered = 0;
            let mut executable = 0;
            for &line in &lines {
                if records.iter().any(|r| has(&r.source.lines, line)) {
                    executable += 1;
                    if run_by.iter().any(|&j| has(&sources[j].covered, line)) {
                        covered += 1;
                    }
                }
            }
            let lines = if bound {
                lines.len() as i64
            } else {
                executable
            };
            let coverage = if run_by.is_empty() {
                0.
            } else if lines == 0 {
                1.
            } else {
                covered as f64 / lines as f64
            };
            Joined {
                lines,
                covered,
                ran,
                run_by,
                coverage,
            }
        })
        .collect()
}
