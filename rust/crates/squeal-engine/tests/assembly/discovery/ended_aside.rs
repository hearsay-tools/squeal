//! 032-1384. A run that no edit cut ends while the edit's listing goes on, and the
//! next edit ends that listing. The run still waits for a whole listing. Under edits
//! that come faster than one, no edit's own test ran until they stopped.
use super::busy::{now, ready};
use super::cut_aside::{Seen, did, start_files};
use super::*;
use squeal_engine::outcomes::{Check, Known, Provenance, State};
use squeal_scheduler::{Grant, Kind};
use squeal_store::repos::TestFileRef;

/// An edit of `y.mjs` reaches more tests than a first part has room for.
/// `end`: what `slow` does at last.
fn start(name: &str, end: &str) -> (Scratch, WorktreeEngine) {
    start_from(name, end, |_| Seed::default())
}
fn start_from(
    name: &str,
    end: &str,
    seed: impl FnOnce(&Scratch) -> Seed,
) -> (Scratch, WorktreeEngine) {
    let (t, mut e) = start_files(name, seed);
    t.write("slow-input.mjs", "export default 1;");
    let slow = fs::read_to_string(t.0.join("repo/slow.test.mjs")).unwrap();
    let slow = slow.replace("async()=>{", "async()=>{appendFileSync('../did-slow','x');");
    let slow = slow.replace("10));}", &format!("10));{end}}}"));
    let head =
        "import './slow-input.mjs';import './y.mjs';import {appendFileSync} from 'node:fs';\n";
    t.write("slow.test.mjs", &format!("{head}{slow}"));
    ready(&mut e);
    (t, e)
}

/// `slow` runs, nobody waits for its answer, and no edit cuts it.
fn running(t: &Scratch, e: &mut WorktreeEngine, edit: u32) -> Seen {
    let mut seen = Seen::new();
    seen.change(t, e, "y.mjs", &format!("export default {edit};"));
    // Four of the tests go first. The whole list and the others follow.
    seen.until(e, |seen, _| {
        t.0.join("entered").exists() && seen.parts.last() == Some(&false)
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Edit);
    seen.forget();
    seen
}

/// It ends after an edit has begun a listing, and that listing has not ended
/// when this returns.
fn ends(t: &Scratch, e: &mut WorktreeEngine, seen: &mut Seen, leaf: u32) {
    seen.change(t, e, "leaf.mjs", &format!("export default {leaf};"));
    assert!(seen.parts.is_empty(), "{:?}", seen.parts);
    fs::remove_file(t.0.join("gate")).unwrap();
    // Nobody steps the engine, so it hears of the end and the edit together.
    std::thread::sleep(Duration::from_millis(1_500));
}

fn ended(name: &str) -> (Scratch, WorktreeEngine, Seen) {
    let (t, mut e) = start(name, "");
    let mut seen = running(&t, &mut e, 2);
    ends(&t, &mut e, &mut seen, 2);
    (t, e, seen)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_has_its_own_part_beside_a_run_that_ended_before_it() {
    let (t, mut e, mut seen) = ended("ended-part");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    assert!(
        seen.parts.is_empty(),
        "the listing had ended: {:?}",
        seen.parts
    );
    seen.until(&mut e, |seen, _| !seen.parts.is_empty());
    assert_eq!(
        seen.parts,
        [true],
        "the edit's own test waits for all others"
    );
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    let wholes = |name: &str| seen.of(name).map(|(wholes, _)| wholes).collect::<Vec<_>>();
    // The edit's own result comes before the whole list, and the run's after.
    assert_eq!(wholes("leaf")[0], 0);
    assert_eq!(wholes("slow"), [1]);
    e.shutdown().unwrap();
}

/// 032-1377. Nothing else goes on, and somebody asks for the edit's own test by name.
/// It is the first part, and runs before the rest is listed as if nobody had asked.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_named_test_of_a_first_part_does_not_wait_for_the_rest() {
    for named in [true, false] {
        let (t, mut e, mut seen) = ended(&format!("ended-named-{named}"));
        seen.until(&mut e, |seen, e| {
            let c = e.control();
            seen.runs("slow") > 0 && c.ready && !c.running
        });
        seen.forget();
        if named {
            e.set_asked(true);
            e.raise(&["leaf.test.mjs".into()]);
        }
        seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        seen.until(&mut e, |seen, _| !seen.parts.is_empty());
        // As often, the machine's pool has not answered yet when it is asked.
        let unanswered = Grant {
            wait: true,
            ..Grant::local(0)
        };
        for _ in 0..3 {
            let at = now();
            e.step_with(at, 1_000 + at as i64, |_| Some(unanswered), |_| {})
                .unwrap();
        }
        seen.until(&mut e, |seen, _| seen.parts.last() == Some(&false));
        assert_eq!(seen.parts, [true, false], "{named}");
        let (wholes, _) = seen.of("leaf").next().expect("the rest was listed first");
        assert_eq!(wholes, 0, "{named}");
        e.shutdown().unwrap();
    }
}

/// The run read `slow-input.mjs`, and the edit changes it: its result is old. Also
/// when the next edit takes that back and the key is the same again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_reaches_the_ended_run_bars_its_result() {
    for back in [false, true] {
        let (t, mut e, mut seen) = ended(&format!("ended-barred-{back}"));
        if back {
            // The published part knows nothing of `slow`, and `slow` is none of the
            // four tests that go first for `y.mjs`.
            seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
            seen.until(&mut e, |seen, _| !seen.parts.is_empty());
            seen.change(&t, &mut e, "y.mjs", "export default 3;");
            seen.change(&t, &mut e, "y.mjs", "export default 2;");
            assert!(!seen.parts.contains(&false), "{:?}", seen.parts);
        } else {
            t.write("slow-input.mjs", "export default 2;");
            seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        }
        seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        assert_eq!(did(&t, "slow"), 2, "the saved result is of a second run");
        assert_eq!(seen.runs("slow"), 1);
        e.shutdown().unwrap();
    }
}

/// Without another edit: the one that came during the run has its part as soon
/// as the run ends, and not after a second whole listing.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_run_has_its_own_part_when_the_run_ends() {
    let (t, mut e, mut seen) = ended("ended-during");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!(seen.parts, [true, false]);
    let wholes = |name: &str| seen.of(name).map(|(wholes, _)| wholes).collect::<Vec<_>>();
    assert_eq!((wholes("leaf")[0], wholes("slow")), (0, vec![1]));
    assert_eq!(did(&t, "slow"), 1);
    e.shutdown().unwrap();
}

/// A cut run is given up after about three edits. One that has ended has all its
/// results, and the whole list after the last edit saves them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ended_run_outlasts_many_edits_and_does_not_run_again() {
    let (t, mut e, mut seen) = ended("ended-many");
    for edit in 3..12 {
        let lists = seen.parts.len();
        seen.change(&t, &mut e, "leaf.mjs", &format!("export default {edit};"));
        seen.until(&mut e, |seen, _| seen.parts.len() > lists);
    }
    assert!(seen.parts.iter().all(|part| *part), "{:?}", seen.parts);
    assert_eq!(seen.runs("slow"), 0);
    seen.until(&mut e, |seen, e| {
        seen.runs("slow") > 0 && e.control().ready && !e.control().running
    });
    assert_eq!((seen.runs("slow"), did(&t, "slow")), (1, 1));
    e.shutdown().unwrap();
}

/// It lets edits go first for so long. Then an edit has to wait for one whole
/// list, and the run is judged.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ended_run_gets_its_turn_after_a_while() {
    let (t, mut e, mut seen) = ended("ended-turn");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    seen.until(&mut e, |seen, e| {
        seen.parts == [true] && seen.runs("leaf") > 0 && !e.control().executing
    });
    seen.later = 31_000;
    seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!(seen.parts, [true, false]);
    assert_eq!((seen.runs("slow"), did(&t, "slow")), (1, 1));
    seen.until(&mut e, |seen, _| seen.runs("leaf") > 1);
    let (_, leaf) = seen.of("leaf").last().unwrap();
    assert_eq!(leaf.states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}

/// An edit ends the whole list whose turn it was, and goes first again. After
/// another while the run has its turn once more.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ended_run_gets_another_turn_after_the_first_was_ended() {
    let (t, mut e, mut seen) = ended("ended-turns");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    let own = |seen: &Seen, e: &WorktreeEngine, parts: &[bool]| {
        seen.parts == parts && seen.runs("leaf") >= parts.len() && !e.control().executing
    };
    seen.until(&mut e, |seen, e| own(seen, e, &[true]));
    seen.later = 31_000;
    seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
    // The list of everything has begun, and this ends it.
    seen.change(&t, &mut e, "leaf.mjs", "export default 4;");
    seen.until(&mut e, |seen, e| own(seen, e, &[true, true]));
    // Of the same while: an edit does not begin it anew.
    seen.later = 50_000;
    seen.change(&t, &mut e, "leaf.mjs", "export default 5;");
    seen.until(&mut e, |seen, e| own(seen, e, &[true; 3]));
    seen.later = 62_000;
    seen.change(&t, &mut e, "leaf.mjs", "export default 6;");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!(seen.parts, [true, true, true, false]);
    assert_eq!((seen.runs("slow"), did(&t, "slow")), (1, 1));
    e.shutdown().unwrap();
}

/// The run waits aside already when somebody waits for its answer. The next edit
/// does not go before that. (A new run cannot be asked for beside a first part.)
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_further_edit_goes_first_once_somebody_waits_for_the_run_aside() {
    for (asked, by_name) in [
        (None, false),
        (Some("leaf.test.mjs"), false),
        (Some("slow.test.mjs"), false),
        (Some("leaf.test.mjs"), true),
        (Some("slow.test.mjs"), true),
    ] {
        let (t, mut e) = start(&format!("ended-later-{asked:?}-{by_name}"), "");
        let mut seen = running(&t, &mut e, 2);
        let waits = asked.map(|name| super::busy::file(&e, name));
        ends(&t, &mut e, &mut seen, 2);
        seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        first_part_ran(&mut seen, &mut e, "leaf");
        match waits {
            Some(known) if by_name => {
                e.set_asked(true);
                e.raise(&[known.file.path]);
            }
            Some(known) => e.await_files(&[(known.file, known.key)]),
            None => (),
        }
        seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
        seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        let parts: &[bool] = match asked {
            Some("slow.test.mjs") => &[true, false],
            _ => &[true, true, false],
        };
        assert_eq!(seen.parts, parts, "{asked:?}");
        assert_eq!(did(&t, "slow"), 1, "{asked:?}");
        e.shutdown().unwrap();
    }
}
fn first_part_ran(seen: &mut Seen, e: &mut WorktreeEngine, name: &str) {
    seen.until(e, |seen, e| {
        seen.parts == [true] && seen.runs(name) > 0 && !e.control().executing
    });
}

/// 032-1377 beside 032-1384. Somebody waits by name for a test far back in the
/// queue, and edits go on. The list whose turn it is judges the ended run and has
/// that test next, before the others that the same edit reached.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_named_test_deep_in_the_list_is_next_after_the_turn_of_an_ended_run() {
    for named in [true, false] {
        // Four of them go first, and the others wait for a list of everything.
        let deep = |t: &Scratch| {
            t.write("deep.mjs", "export default 1;");
            for n in 10..22 {
                let text = "import {it} from 'vitest';import './deep.mjs';it('x',()=>{});";
                t.write(&format!("d{n}.test.mjs"), text);
            }
            Seed::default()
        };
        let (t, mut e) = start_from(&format!("ended-named-{named}"), "", deep);
        let mut seen = running(&t, &mut e, 2);
        ends(&t, &mut e, &mut seen, 2);
        seen.change(&t, &mut e, "deep.mjs", "export default 2;");
        seen.until(&mut e, |seen, e| {
            seen.parts == [true] && !seen.batches().is_empty() && !e.control().executing
        });
        e.set_asked(true);
        if named {
            e.raise(&["d21.test.mjs".into()]);
        }
        seen.later = 31_000;
        seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
        seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        assert_eq!(seen.parts, [true, false], "{named}");
        assert_eq!(did(&t, "slow"), 1, "{named}");
        seen.forget();
        seen.until(&mut e, |seen, _| seen.runs("d21") > 0);
        let ran = seen.batches();
        let next = ran[0].contains(&"d21.test.mjs");
        assert_eq!(next, named, "{ran:?}");
        assert!(seen.parts.is_empty(), "{named}: {:?}", seen.parts);
        e.shutdown().unwrap();
    }
}

/// Somebody waits for the answer of the run, so no edit goes before it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ended_run_that_somebody_waits_for_does_not_let_the_edit_go_first() {
    for asked in [true, false] {
        let (t, mut e) = start(&format!("ended-asked-{asked}"), "");
        let mut seen = running(&t, &mut e, 2);
        let slow = super::busy::file(&e, "slow.test.mjs");
        if asked {
            e.request(&[slow.file], now() + 60_000).unwrap();
        } else {
            e.await_files(&[(slow.file, slow.key)]);
        }
        ends(&t, &mut e, &mut seen, 2);
        seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        assert_eq!(seen.parts, [false], "{asked}");
        assert_eq!(did(&t, "slow"), 1, "{asked}");
        e.shutdown().unwrap();
    }
}

/// The edit's own test would keep the run waiting for longer than that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_with_a_long_test_of_its_own_does_not_go_before_an_ended_run() {
    // Also if another edit has gone first already.
    for (ms, second, parts) in [
        (30_001., false, [false].as_slice()),
        (29_000., false, &[true, false]),
        (30_001., true, &[true, false]),
        (29_000., true, &[true, true, false]),
    ] {
        let name = format!("ended-long-{ms}-{second}");
        let mut known = Known {
            key: None,
            run: Provenance {
                worktree: String::new(),
                run_id: "old-1".into(),
                revision: 0,
                commit: None,
                dirty: false,
            },
            recorded_at: 0,
            seen_at: None,
            remote: None,
            states: vec![State {
                check: Check::File,
                outcome: Outcome::Pass,
                duration_ms: Some(ms),
                location: None,
                summary: None,
                fingerprint: None,
            }],
        };
        let seed = |t: &Scratch| {
            let root = t.0.join("repo");
            let worktree = squeal_keys::files::worktree_id(root.to_str().unwrap());
            known.run.worktree = worktree;
            Seed {
                known: vec![(TestFileRef::new("", "leaf.test.mjs"), known)],
                ..Seed::default()
            }
        };
        let (t, mut e) = start_from(&name, "", seed);
        let mut seen = running(&t, &mut e, 2);
        if second {
            let other = fs::read_to_string(t.0.join("repo/other.test.mjs")).unwrap();
            seen.change(&t, &mut e, "other.test.mjs", &format!("{other}\n//"));
            fs::remove_file(t.0.join("gate")).unwrap();
            std::thread::sleep(Duration::from_millis(1_500));
            first_part_ran(&mut seen, &mut e, "other");
        } else {
            ends(&t, &mut e, &mut seen, 2);
        }
        seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        assert_eq!(seen.parts, parts, "{ms} {second}");
        assert_eq!(did(&t, "slow"), 1, "{ms}");
        e.shutdown().unwrap();
    }
}

/// A run that broke has files without a result. They are not kept waiting.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_broke_does_not_let_the_edit_go_first() {
    let (t, mut e) = start("ended-broken", "process.kill(process.pid,'SIGKILL');");
    let mut seen = running(&t, &mut e, 2);
    ends(&t, &mut e, &mut seen, 2);
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    seen.until(&mut e, |seen, _| !seen.parts.is_empty());
    assert_eq!(seen.parts, [false]);
    e.shutdown().unwrap();
}

/// The failure is news once. A later run that fails the same way is none, also
/// when an edit has gone before its result.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_that_was_told_is_not_told_again_by_the_run_aside() {
    let (t, mut e) = start("ended-failed", "throw new Error('bad');");
    let news = |seen: &Seen| {
        let of = seen.of("slow").map(|(_, f)| f.transitions.len());
        of.collect::<Vec<_>>()
    };
    let mut seen = running(&t, &mut e, 2);
    ends(&t, &mut e, &mut seen, 2);
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!((news(&seen), did(&t, "slow")), (vec![1], 1));
    seen.until(&mut e, |_, e| e.control().ready && !e.control().running);
    fs::write(t.0.join("gate"), "").unwrap();
    fs::remove_file(t.0.join("entered")).unwrap();
    let mut seen = running(&t, &mut e, 3);
    ends(&t, &mut e, &mut seen, 4);
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert_eq!(seen.parts, [true, false]);
    assert_eq!((news(&seen), did(&t, "slow")), (vec![0], 2));
    let (_, file) = seen.of("slow").next().unwrap();
    assert_eq!(file.states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

/// A first part whose own run has not ended, and the next edit: both have their
/// part, and the run that waits aside is judged once.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_first_parts_own_run_keeps_the_ended_run() {
    let (t, mut e, mut seen) = ended("ended-second");
    seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
    seen.until(&mut e, |seen, e| {
        seen.parts == [true] && e.active_tier().is_some()
    });
    seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
    seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
    assert!(seen.parts.len() > 2, "{:?}", seen.parts);
    assert_eq!(seen.parts.iter().filter(|part| !**part).count(), 1);
    assert_eq!((seen.runs("slow"), did(&t, "slow")), (1, 1));
    let (_, leaf) = seen.of("leaf").last().unwrap();
    assert_eq!(leaf.states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}

/// The queue has no place for its files while it waits aside.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn new_settings_and_a_stop_lose_no_file_of_the_ended_run() {
    for stop in [true, false] {
        let (t, mut e, mut seen) = ended(&format!("ended-settings-{stop}"));
        seen.change(&t, &mut e, "leaf.mjs", "export default 3;");
        seen.until(&mut e, |seen, _| !seen.parts.is_empty());
        assert_eq!(seen.parts, [true]);
        if stop {
            let owed = e.handover().claimed;
            assert!(owed.iter().any(|c| c.file.path == "slow.test.mjs"));
        } else {
            let settings = r#"{"coverage":{"enabled":false},"runner":{"tierSize":3}}"#;
            seen.change(&t, &mut e, "squeal.config.json", settings);
            seen.until(&mut e, |seen, _| seen.runs("slow") > 0);
        }
        e.shutdown().unwrap();
    }
}
