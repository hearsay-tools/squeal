//! 032-623: a first pass that the hook marks by itself, and an UNKNOWN after it.
use super::*;
use squeal_hooks::news::{self, Kind};

const A: &str = "a.js";

/// Whether `a` can have news for the first agent, and what a hook without an
/// engine makes of it: None is left to the whole read, else if it has passes.
fn asked(bed: &Bed) -> Option<bool> {
    bed.ask(&bed.agents[0], false, false)
        .map(|q| q.bundle.passes.is_some())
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
    assert_eq!(asked(&bed), Some(true));
    let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
    bed.settle(0, quiet.bundle);
    assert!(mark(&bed) > before);
    assert_eq!(asked(&bed), Some(false));
    bed
}

/// An UNKNOWN after a told pass is news, so it is never left out here. That it
/// was told, or that its vote was lost, changes nothing of the next pass.
#[test]
fn an_unknown_between_two_passes_is_told_and_the_pass_after_it_is_silent() {
    for vote in [true, false] {
        let mut bed = passed();
        bed.runs(A, Outcome::Unknown);
        assert_eq!(asked(&bed), None);
        let pass = Some(news::Outcome::Pass);
        assert_eq!(tells(&mut bed, vote), [(Kind::ToUnknown, pass); 2]);
        assert_eq!(asked(&bed), vote.then_some(false));
        bed.runs(A, Outcome::Pass);
        assert_eq!(asked(&bed), Some(false), "vote: {vote}");
        bed.runs(A, Outcome::Fail);
        assert_eq!(asked(&bed), None);
        // The file and its case.
        assert_eq!(tells(&mut bed, true).len(), 2);
        assert_eq!(asked(&bed), Some(false));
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
        assert!(quiet.bundle.passes.is_some());
        let before = mark(&bed);
        bed.runs(A, outcome);
        bed.settle(0, quiet.bundle);
        assert_eq!(mark(&bed), before);
        let seen = "SELECT max(last_seen_at) FROM consumers";
        let seen: i64 = bed.r.read(|tx| tx.query_row(seen, [], |r| r.get(0)));
        assert_eq!(seen, bed.at);
        assert_eq!(asked(&bed), None);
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
