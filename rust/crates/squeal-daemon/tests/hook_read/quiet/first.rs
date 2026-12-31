//! 032-685: a session that starts before its worktree takes over the results of
//! another one owes a mark for all of them. No hook has time to read so many.
use super::*;
use crate::test_news::cache::{FETCHED, PART};
use squeal_engine::outcomes::Check;
use squeal_hooks::news::{self, CheckId};
use std::collections::BTreeSet;

pub(super) fn mark(bed: &Bed, agent: usize) -> i64 {
    let pin = &bed.agents[agent].consumer;
    bed.r.read(|tx| pin.told_up_to(tx)).unwrap()
}

pub(super) fn newest(bed: &Bed) -> i64 {
    let sql = "SELECT coalesce(max(seq),0) FROM sqlite_sequence WHERE name='state_born'";
    bed.r.read(|tx| tx.query_row(sql, [], |r| r.get(0)))
}

/// 2,500 test files with 20 passes each.
fn takes_over(bed: &Bed) {
    let wt = bed.r.root.clone();
    bed.r.write(move |tx| {
        tx.execute_batch("CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<49999) SELECT i FROM n")?;
        tx.execute("INSERT INTO main.test_file_keys SELECT ?1,'p','t'||i||'.js','K',1,NULL FROM n WHERE i<2500", [&wt])?;
        tx.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) SELECT 1000+i,'test','p','t'||(i%2500)||'.js','case '||i,0,1 FROM n")?;
        tx.execute("INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) SELECT ?1,1000+i,'pass','current' FROM n", [&wt])?;
        tx.execute_batch("DROP TABLE n")
    });
}

/// The first hook that asks sets the mark, though a pass lands after each look,
/// and no hook decodes one of these results.
#[test]
fn the_first_hook_marks_50_000_first_passes_beside_results_that_land() {
    let mut bed = Bed::new();
    bed.answers = true;
    takes_over(&bed);
    let before = [mark(&bed, 0), mark(&bed, 1)];
    for (hook, path) in FILES.iter().enumerate() {
        let agent = hook % 2;
        let owed = newest(&bed);
        FETCHED.take();
        let quiet = bed.ask(&bed.agents[agent], false, false);
        assert_eq!(FETCHED.take(), 0);
        let quiet = quiet.unwrap();
        bed.runs(path, Outcome::Pass);
        let passes = quiet.bundle.marks.as_ref().unwrap();
        assert!(bed.r.read(|tx| passes.guard.holds(tx)));
        assert_eq!(FETCHED.take(), 0);
        bed.settle(agent, quiet.bundle);
        assert_eq!(mark(&bed, agent), owed);
    }
    assert!(before.iter().all(|m| *m + 50_000 <= mark(&bed, 0)));
    bed.r.writers.close().unwrap();
}

/// One hook tells it and sets the mark past all passes around it, after a read
/// of its one file.
#[test]
fn a_failure_among_50_000_first_passes_is_told_with_their_mark() {
    let mut bed = Bed::new();
    bed.answers = true;
    takes_over(&bed);
    bed.runs("a.js", Outcome::Fail);
    assert!(bed.ask(&bed.agents[0], false, false).is_none());
    let owed = newest(&bed);
    FETCHED.take();
    let (told, prepared) = tells(&bed, 0);
    assert_eq!((told.len(), FETCHED.take()), (2, 1));
    assert!(votes(&bed, prepared));
    assert_eq!(mark(&bed, 0), owed);
    // Told once, and its fix is told as one.
    let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
    assert!(quiet.bundle.marks.is_none());
    bed.runs("a.js", Outcome::Pass);
    let (fixes, _) = tells(&bed, 0);
    assert!(fixes.iter().all(|(_, fix)| *fix) && fixes.len() == 2);
    bed.r.writers.close().unwrap();
}

/// A hook that only counts some files cannot say that each first result is a
/// pass: a mark past an UNKNOWN would make "it no longer passes" of it.
#[test]
fn a_hook_with_more_news_than_it_can_read_leaves_the_mark() {
    for case in [Outcome::Fail, Outcome::Pass] {
        let mut bed = Bed::new();
        bed.answers = true;
        for path in ["a.js", "b.js", "c.js"] {
            let mut known = bed::known(&mut Random::seeded(1));
            for s in &mut known.states {
                let fails = s.check == Check::File || case == Outcome::Fail;
                (s.outcome, s.summary) = (Outcome::Pass, None);
                s.fingerprint = fails.then(|| "print".into());
                if fails {
                    s.outcome = Outcome::Fail;
                }
            }
            bed.record(path, known, true, false);
        }
        bed.runs("d.js", Outcome::Unknown);
        bed.runs("e.js", Outcome::Pass);
        let before = mark(&bed, 0);
        PART.set(1);
        let (told, prepared) = tells(&bed, 0);
        PART.take();
        assert!(!told.is_empty() && told.iter().all(|((path, _), _)| path == "a.js"));
        assert!(votes(&bed, prepared));
        assert_eq!(mark(&bed, 0), before);
        // The others were counted, and the rest is no news.
        let (told, prepared) = tells(&bed, 0);
        assert!(told.is_empty() && votes(&bed, prepared));
        assert_eq!(mark(&bed, 0), newest(&bed));
        bed.r.writers.close().unwrap();
    }
}

/// The skip gets its row (032-625) in the write that sets their mark, and one
/// that has become a failure since stops both.
#[test]
fn a_first_skip_among_50_000_first_passes_is_told_with_their_mark() {
    for fails in [true, false] {
        let mut bed = Bed::new();
        bed.answers = true;
        takes_over(&bed);
        bed.runs("a.js", Outcome::Skip);
        let (before, owed) = (mark(&bed, 0), newest(&bed));
        FETCHED.take();
        let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
        assert_eq!(FETCHED.take(), 1);
        if fails {
            bed.runs("a.js", Outcome::Fail);
        }
        let marks = quiet.bundle.marks.as_ref().unwrap();
        assert_eq!(bed.r.read(|tx| marks.guard.holds(tx)), !fails);
        bed.settle(0, quiet.bundle);
        assert_eq!(mark(&bed, 0), if fails { before } else { owed });
        if !fails {
            let quiet = bed.ask(&bed.agents[0], false, false).unwrap();
            assert!(quiet.bundle.marks.is_none());
            bed.runs("a.js", Outcome::Fail);
        }
        let (told, prepared) = tells(&bed, 0);
        assert!(told.iter().all(|(_, fix)| !fix) && told.len() == 2);
        assert!(votes(&bed, prepared));
        assert!(mark(&bed, 0) >= owed);
        bed.r.writers.close().unwrap();
    }
}

/// A session that starts after the take-over was told of it at its start.
#[test]
fn a_later_session_owes_no_mark() {
    let mut bed = Bed::new();
    bed.answers = true;
    takes_over(&bed);
    bed.start("late", true);
    let quiet = bed.ask(&bed.agents[2], false, false).unwrap();
    assert!(quiet.bundle.marks.is_none());
    bed.r.writers.close().unwrap();
}

pub(super) type Name = (String, String);

/// The failures and the fixes (`true`) that the ordinary hook of an agent tells.
pub(super) fn tells(bed: &Bed, agent: usize) -> (BTreeSet<(Name, bool)>, test_news::Prepared) {
    let (pin, at) = (&bed.agents[agent].consumer, bed.at);
    let read = |tx: &Transaction<'_>| {
        let roots = TempRoots::new::<&str>(&[]);
        let read = test_news::cache::told(tx, pin, at, None, false)?;
        let plan = news::plan(&read.snapshot(&roots), None);
        let mut told = BTreeSet::new();
        for e in &plan.entries {
            let (path, case) = match e.check {
                CheckId::Test {
                    test_path,
                    full_name,
                    ..
                } => (test_path, full_name.to_string()),
                CheckId::File { test_path, .. } => (test_path, String::new()),
                CheckId::Setup { .. } => unreachable!(),
            };
            let fix = match e.kind {
                news::Kind::FailToPass => true,
                news::Kind::PassToFail | news::Kind::FirstSeenFail | news::Kind::FailChanged => {
                    false
                }
                other => panic!("{other:?}"),
            };
            assert!(told.insert(((path.to_string(), case), fix)));
        }
        let patch = plan.patch;
        Ok((told, read.prepare(patch)?))
    };
    writer::snapshot(&bed.r.scratch, StoreKind::Main, read).unwrap()
}

/// Whether the tells of a read are stored: not where another result landed.
pub(super) fn votes(bed: &Bed, p: test_news::Prepared) -> bool {
    bed.r.write(move |tx| {
        Ok(p.guard.holds(tx)?
            && match p.advance {
                Some(at) => p.view.commit_complete(tx, &p.updates, &[], at)?,
                None => p.view.commit(tx, &p.updates, &[])?,
            })
    })
}
