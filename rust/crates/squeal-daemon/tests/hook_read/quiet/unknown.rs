//! What a hook marks by itself: a first pass, and an UNKNOWN after it (032-623),
//! a skip, a first UNKNOWN and the end of a told check (032-625).
use super::*;
use squeal_hooks::news::{self, Kind};

const A: &str = "a.js";

/// What a hook of the first agent finds in the store alone. Any other news is
/// left to the whole read.
#[derive(Debug, PartialEq)]
enum Asked {
    Nothing,
    Marks,
    Unknown,
    News,
}

fn asked(bed: &Bed) -> Asked {
    match bed.ask(&bed.agents[0], false, false) {
        None => Asked::News,
        Some(q) if q.unknown => {
            assert!(q.bundle.marks.is_none());
            Asked::Unknown
        }
        Some(q) if q.bundle.marks.is_some() => Asked::Marks,
        Some(_) => Asked::Nothing,
    }
}

/// The changes that the whole read of the store has, told with this vote.
fn tells(bed: &mut Bed, vote: bool) -> Vec<(Kind, Option<news::Outcome>)> {
    let Agent { pin, consumer, .. } = &bed.agents[0];
    let mut bundle = crate::settlement::Bundle::new(consumer);
    bundle.contact = crate::settlement::Contact::Delivered;
    let kinds = bed.r.read(|tx| {
        let roots = TempRoots::new::<&str>(&[]);
        let read = test_news::read(tx, consumer, bed.at, None)?;
        let plan = news::plan(&read.snapshot(&roots), None);
        let kinds = plan.entries.iter().map(|e| (e.kind, e.from)).collect();
        let patch = plan.patch;
        let told = read.prepare(patch)?;
        bundle.tests = Some(crate::settlement::Tests {
            view: told.view,
            updates: told.updates,
            advance: told.advance,
        });
        Ok(kinds)
    });
    let lease = bed.r.book.reserve(pin, end()).unwrap();
    let id = bed.r.book.offer(lease, bundle).unwrap();
    let voted = bed.r.book.verdict(pin, &id, vote, bed.at, end()).unwrap();
    if let Some(settled) = voted {
        bed.agents[0].pin = settled.pin;
    }
    kinds
}

fn mark(bed: &Bed) -> i64 {
    let pin = &bed.agents[0].consumer;
    bed.r.read(|tx| pin.told_up_to(tx)).unwrap()
}

/// A bed whose first agent has marked the pass of `a` by a quiet hook.
fn passed() -> Bed {
    let mut bed = Bed::new();
    bed.answers = true;
    let before = mark(&bed);
    bed.runs(A, Outcome::Pass);
    assert_eq!(asked(&bed), Asked::Marks);
    let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
    bed.settle(0, quiet.bundle);
    assert!(mark(&bed) > before);
    assert_eq!(asked(&bed), Asked::Nothing);
    bed
}

/// An UNKNOWN after a told pass is news, and the hook says so. That it was told,
/// or that its vote was lost, changes nothing of the next pass.
#[test]
fn an_unknown_between_two_passes_is_told_and_the_pass_after_it_is_silent() {
    for vote in [true, false] {
        let mut bed = passed();
        bed.runs(A, Outcome::Unknown);
        assert_eq!(asked(&bed), Asked::Unknown);
        let pass = Some(news::Outcome::Pass);
        assert_eq!(tells(&mut bed, vote), [(Kind::ToUnknown, pass); 2]);
        let owed = if vote { Asked::Nothing } else { Asked::Unknown };
        assert_eq!(asked(&bed), owed);
        bed.runs(A, Outcome::Pass);
        assert_eq!(asked(&bed), Asked::Nothing, "vote: {vote}");
        bed.runs(A, Outcome::Fail);
        assert_eq!(asked(&bed), Asked::News);
        // The file and its case.
        assert_eq!(tells(&mut bed, true).len(), 2);
        assert_eq!(asked(&bed), Asked::Nothing);
        bed.r.writers.close().unwrap();
    }
}

/// The mark would call it a told pass. The rest of the bundle is stored.
#[test]
fn an_unknown_or_a_failure_before_the_mark_leaves_the_mark() {
    for outcome in [Outcome::Unknown, Outcome::Fail] {
        let mut bed = Bed::new();
        bed.answers = true;
        bed.runs(A, Outcome::Pass);
        let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
        assert!(quiet.bundle.marks.is_some());
        let before = mark(&bed);
        bed.runs(A, outcome);
        bed.settle(0, quiet.bundle);
        assert_eq!(mark(&bed), before);
        let seen = "SELECT max(last_seen_at) FROM consumers";
        let seen: i64 = bed.r.read(|tx| tx.query_row(seen, [], |r| r.get(0)));
        assert_eq!(seen, bed.at);
        // Nobody heard of the pass, so an UNKNOWN is no news.
        let next = match outcome {
            Outcome::Fail => Asked::News,
            _ => Asked::Marks,
        };
        assert_eq!(asked(&bed), next);
        bed.r.writers.close().unwrap();
    }
}

/// A write that changes nothing of what was read does not cost the mark.
#[test]
fn another_file_of_a_peer_costs_no_mark() {
    let mut bed = Bed::new();
    bed.answers = true;
    bed.runs(A, Outcome::Pass);
    let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
    let before = mark(&bed);
    bed.r
        .write(|tx| tx.execute("UPDATE worktrees SET registered_at=2 WHERE id='third'", []));
    bed.settle(0, quiet.bundle);
    assert!(mark(&bed) > before);
    bed.r.writers.close().unwrap();
}

/// A bed whose first agent has told marks only: `a` ended so, once.
fn first(outcome: Outcome) -> (Bed, i64) {
    let mut bed = Bed::new();
    bed.answers = true;
    let before = mark(&bed);
    bed.runs(A, outcome);
    (bed, before)
}

/// Its rows of `a`, as told to the first agent.
fn told(bed: &Bed) -> Vec<String> {
    let id = bed.agents[0].consumer.key().identity().clone();
    bed.r.read(move |tx| {
        let sql = "SELECT v.outcome FROM consumer_views v JOIN checks c ON c.id=v.check_id
             WHERE v.session_id=? AND v.agent_id=? AND c.test_path=?";
        let mut q = tx.prepare(sql)?;
        let rows = q.query_map([&id.session_id, &id.agent_id, A], |r| r.get(0))?;
        rows.collect()
    })
}

/// The next hook of the first agent, which says nothing.
fn hears(bed: &mut Bed) {
    let quiet = bed.ask(&bed.agents[0], false, false).expect("a quiet hook");
    bed.settle(0, quiet.bundle);
}

/// Neither is news, so no message ever marked them, and each hook found them
/// anew. What the check does next is news as after a told one.
#[test]
fn a_first_skip_or_unknown_is_marked_once_and_a_failure_after_it_is_news() {
    for (outcome, name) in [(Outcome::Skip, "skip"), (Outcome::Unknown, "unknown")] {
        let (mut bed, before) = first(outcome);
        assert_eq!(asked(&bed), Asked::Marks);
        hears(&mut bed);
        assert_eq!(told(&bed), [name; 2]);
        // It counts no pass as told.
        assert_eq!(mark(&bed), before);
        assert_eq!(asked(&bed), Asked::Nothing);
        bed.runs(A, Outcome::Fail);
        assert_eq!(asked(&bed), Asked::News);
        assert_eq!(tells(&mut bed, true).len(), 2);
        assert_eq!(asked(&bed), Asked::Nothing);
        bed.r.writers.close().unwrap();
    }
}

#[test]
fn a_result_after_the_read_of_a_skip_leaves_the_mark() {
    for outcome in [Outcome::Pass, Outcome::Fail, Outcome::Unknown] {
        let (mut bed, before) = first(Outcome::Skip);
        let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
        assert!(quiet.bundle.marks.is_some());
        bed.runs(A, outcome);
        bed.settle(0, quiet.bundle);
        assert_eq!(told(&bed), [""; 0]);
        assert_eq!(mark(&bed), before);
        let seen = "SELECT max(last_seen_at) FROM consumers";
        let seen: i64 = bed.r.read(|tx| tx.query_row(seen, [], |r| r.get(0)));
        assert_eq!(seen, bed.at);
        bed.r.writers.close().unwrap();
    }
}

/// The marks of one agent say nothing of what the other has heard.
#[test]
fn a_skip_is_marked_for_one_agent() {
    let (mut bed, _) = first(Outcome::Skip);
    hears(&mut bed);
    let other = bed.ask(&bed.agents[1], false, false).unwrap();
    assert!(other.bundle.marks.is_some());
    assert_eq!(asked(&bed), Asked::Nothing);
    bed.r.writers.close().unwrap();
}

/// Its row went with a message, or with a mark. It comes back as a new check.
#[test]
fn a_told_check_that_is_gone_is_forgotten_once() {
    for outcome in [Outcome::Skip, Outcome::Unknown] {
        let (mut bed, _) = first(outcome);
        hears(&mut bed);
        bed.forget(A);
        assert_eq!(asked(&bed), Asked::Marks);
        hears(&mut bed);
        assert_eq!(told(&bed), [""; 0]);
        assert_eq!(asked(&bed), Asked::Nothing);
        bed.runs(A, Outcome::Fail);
        assert_eq!(asked(&bed), Asked::News);
        bed.r.writers.close().unwrap();
    }
}

/// That it no longer fails is news.
#[test]
fn a_told_failure_that_is_gone_is_told() {
    let (mut bed, _) = first(Outcome::Fail);
    assert_eq!(tells(&mut bed, true).len(), 2);
    bed.forget(A);
    assert_eq!(asked(&bed), Asked::News);
    let fail = Some(news::Outcome::Fail);
    assert_eq!(tells(&mut bed, true), [(Kind::FailRetired, fail); 2]);
    assert_eq!(asked(&bed), Asked::Nothing);
    bed.r.writers.close().unwrap();
}

/// A failure or its fix is told at once, whatever became UNKNOWN beside it. So
/// is what became UNKNOWN beside a mark, and nothing is marked then.
#[test]
fn an_unknown_hides_no_other_news() {
    let mut bed = passed();
    bed.runs(A, Outcome::Unknown);
    bed.runs("b.js", Outcome::Skip);
    let before = mark(&bed);
    assert_eq!(asked(&bed), Asked::Unknown);
    hears(&mut bed);
    assert_eq!(mark(&bed), before);
    assert_eq!(asked(&bed), Asked::Unknown);
    bed.runs("b.js", Outcome::Fail);
    assert_eq!(asked(&bed), Asked::News);
    let kinds = tells(&mut bed, true);
    assert_eq!(kinds.len(), 4);
    assert_eq!(asked(&bed), Asked::Nothing);
    bed.runs(A, Outcome::Pass);
    tells(&mut bed, true);
    bed.runs(A, Outcome::Unknown);
    bed.runs("b.js", Outcome::Pass);
    assert_eq!(asked(&bed), Asked::News);
    bed.r.writers.close().unwrap();
}
