//! Exhaustive search without position indexes. Compare the chosen entry index,
//! not just its hit: even equal spans must keep the original stable tie order.
use super::*;

fn foreign(all: &[Span], s: Span, e: Span) -> bool {
    all.iter().any(|&other| {
        !s.contains(other) && (e.contains(other) || other.start > e.start && other.contains(s))
    })
}

// The two passes of 81a980abab. Walk in input order and use a stable sort
// by score alone. Resolve short ends by eliminating all non-unique options.
fn exhaustive(all: &[Span], entries: &[Hit]) -> Vec<Option<usize>> {
    let mut pairs = Vec::new();
    for (i, &s) in all.iter().enumerate() {
        for (j, h) in entries.iter().enumerate() {
            let e = h.span;
            let line = s.start.0 - e.start.0;
            let end = s.end.1.abs_diff(e.end.1);
            if s.end.0 == e.end.0 && end <= 2 && (0..=1).contains(&line) && !foreign(all, s, e) {
                let score = (end, e.start > s.start, line, e.start.1.abs_diff(s.start.1));
                pairs.push((score, i, j));
            }
        }
    }
    pairs.sort_by_key(|p| p.0);
    let mut out = vec![None; all.len()];
    for (_, i, j) in pairs {
        if out[i].is_none() && !out.contains(&Some(j)) {
            out[i] = Some(j);
        }
    }
    loop {
        let mut choices = vec![Vec::new(); all.len()];
        for (i, &s) in all.iter().enumerate() {
            if out[i].is_some() {
                continue;
            }
            for (j, h) in entries.iter().enumerate() {
                let e = h.span;
                if e.end.0 != s.end.0
                    || e.end >= s.end
                    || e.start > s.start
                    || s.start.0 - e.start.0 > 1
                    || e.end < s.start
                    || entries[..j].iter().any(|prev| prev.span == e)
                    || out.iter().flatten().any(|&k| entries[k].span == e)
                    || foreign(all, s, e)
                    || all.iter().enumerate().any(|(k, &other)| {
                        k != i
                            && out[k].is_none()
                            && s.contains(other)
                            && other.start <= e.end
                            && e.end <= other.end
                    })
                {
                    continue;
                }
                choices[i].push(j);
            }
        }
        let mut more = false;
        for (i, choices_i) in choices.iter().enumerate() {
            if let &[j] = choices_i.as_slice()
                && choices.iter().filter(|c| c.contains(&j)).count() == 1
            {
                out[i] = Some(j);
                more = true;
            }
        }
        if !more {
            return out;
        }
    }
}

fn check(all: &[Span], entries: &[Hit]) {
    let spans = Spans::new(all);
    let matches = matched(&spans, entries);
    assert_eq!(
        matches.joined,
        exhaustive(all, entries),
        "{all:?} {entries:?}"
    );
    for h in entries {
        assert_eq!(
            matches.conflicts.contains(&h.span),
            entries.iter().any(|e| e.span == h.span && e.ran != h.ran)
        );
    }
    for &s in all {
        for (i, &other) in all.iter().enumerate() {
            if s.contains(other) {
                assert!(spans.starting_in(s.start, s.end).contains(&i));
            }
        }
        for h in entries {
            assert_eq!(s.foreign(&spans, h.span), foreign(all, s, h.span));
        }
    }
}

#[test]
fn exact_ties_and_short_end_duplicates_use_input_order() {
    let s = Span {
        start: (1, 4),
        end: (3, 12),
    };
    let hits = |ends: &[i64]| {
        ends.iter()
            .enumerate()
            .map(|(i, &col)| Hit {
                span: Span { end: (3, col), ..s },
                ran: i % 2 == 0,
            })
            .collect::<Vec<_>>()
    };
    // The later end sorts first by input order, not by column.
    let entries = hits(&[14, 10, 14]);
    check(&[s, s], &entries);
    assert_eq!(
        matched(&Spans::new(&[s, s]), &entries).joined,
        [Some(0), Some(1)]
    );
    check(&[s], &hits(&[8, 8]));
    assert_eq!(matched(&Spans::new(&[s]), &hits(&[8, 8])).joined, [Some(0)]);
}

#[test]
fn pruning_preserves_crossings_coincidences_and_reversed_ranges() {
    let points = [(1, 0), (1, 3), (1, 5), (2, 0), (2, 6)];
    let mut spans = Vec::new();
    for start in points {
        for end in points {
            spans.push(Span { start, end });
        }
    }
    // Every ordered pair, including equal, reversed and out-of-order spans.
    for &a in &spans {
        for &b in &spans {
            for &e in &spans {
                let entries = [
                    Hit { span: e, ran: true },
                    Hit {
                        span: b,
                        ran: false,
                    },
                    Hit {
                        span: e,
                        ran: false,
                    },
                ];
                check(&[a, b], &entries);
            }
        }
    }
}
