use super::busy::{alive, backlog, busy, file, now, outcome, ready, settle, starts};
use super::*;

// 032-354 and 032-551 controls: only a local Vitest Batch or Backlog tier
// gets a second instance to list on. Beside an Edit or a Turn tier the same
// instance lists, and a reload during a detached tier keeps the original
// session through its ack.

/// List the edited leaf while the tier `id` still runs, on its own instance.
fn lists_meanwhile(t: &Scratch, e: &mut WorktreeEngine, id: squeal_scheduler::RunId) {
    let rev = e.control().revision;
    t.write("leaf.mjs", "export default 2;");
    settle(e, rev);
    assert!(t.0.join("gate").exists());
    assert_eq!(e.active_tier().map(|t| t.id), Some(id));
    assert_eq!(starts(t).len(), 1, "no second instance");
    assert!(!file(e, "leaf.test.mjs").current);
    fs::remove_file(t.0.join("gate")).unwrap();
}
/// The first result of `path`, which must be accepted.
fn accepted(e: &mut WorktreeEngine, path: &str) -> Outcome {
    loop {
        let batch = outcome(e);
        if let Some(r) = batch.files.iter().find(|r| r.file.path == path) {
            assert_eq!(r.decision, Decision::Accepted, "{batch:?}");
            return r.states[0].outcome;
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_meanwhile_lists_beside_an_edit_tier_on_its_instance() {
    let t = Scratch::new("busy-edit");
    let mut e = busy(&t, t.reg());
    ready(&mut e);
    t.write(
        "slow.test.mjs",
        &format!(
            "{}\n// edited",
            fs::read_to_string(t.0.join("repo/slow.test.mjs")).unwrap()
        ),
    );
    until(|| {
        pump(&mut e, now());
        e.active_tier().is_some() && t.0.join("entered").exists()
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Edit);
    let id = e.active_tier().unwrap().id;
    lists_meanwhile(&t, &mut e, id);
    assert_eq!(accepted(&mut e, "slow.test.mjs"), Outcome::Pass);
    assert_eq!(accepted(&mut e, "leaf.test.mjs"), Outcome::Fail);
    ready(&mut e);
    assert_eq!(starts(&t).len(), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_meanwhile_lists_beside_a_turn_tier_on_its_instance() {
    let t = Scratch::new("busy-turn");
    let mut e = busy(&t, t.reg());
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"runner":{"tierSize":1}}"#,
    );
    ready(&mut e);
    e.hold_until(Some(u64::MAX));
    let slow = file(&e, "slow.test.mjs").file;
    e.request_backlog(&[slow]).unwrap();
    // Five edited tests: four edit tiers, then the backlog's turn.
    let rev = e.control().revision;
    for i in 0..5 {
        t.write(
            &format!("e{i}.test.mjs"),
            "import {it} from 'vitest'; it('e',()=>{});",
        );
    }
    settle(&mut e, rev);
    e.hold_until(None);
    let mut kinds = Vec::new();
    until(|| {
        pump(&mut e, now());
        if let Some(tier) = e.active_tier()
            && kinds.last() != Some(&(tier.id, tier.kind))
        {
            kinds.push((tier.id, tier.kind));
        }
        t.0.join("entered").exists()
    });
    let kinds: Vec<_> = kinds.into_iter().map(|(_, k)| k).collect();
    assert_eq!(kinds.last(), Some(&Kind::Turn), "{kinds:?}");
    assert_eq!(starts(&t).len(), 1);
    let id = e.active_tier().unwrap().id;
    lists_meanwhile(&t, &mut e, id);
    assert_eq!(accepted(&mut e, "slow.test.mjs"), Outcome::Pass);
    ready(&mut e);
    assert_eq!(starts(&t).len(), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_reload_during_a_detached_tier_keeps_its_session_to_ack() {
    let t = Scratch::new("busy-reload");
    let mut e = busy(&t, t.reg());
    let f0 = backlog(&t, &mut e);
    // A path no test reads detaches F0 without cutting it.
    let rev = e.control().revision;
    t.write("notes.txt", "no test reads this");
    settle(&mut e, rev);
    let both = starts(&t);
    assert_eq!(both.len(), 2);
    // A settings change bars F0. The cut goes to F0's own session H0 while
    // the gate still holds it; nothing of it is accepted.
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
    );
    let batch = outcome(&mut e);
    assert!(t.0.join("gate").exists());
    assert_eq!(batch.files.len(), 3, "F0's own batch");
    assert_ne!(batch.end, End::Completed);
    assert_ne!(e.active_tier().map(|t| t.id), Some(f0));
    assert!(
        batch.files.iter().all(|r| r.decision != Decision::Accepted),
        "{:?}",
        batch.files
    );
    // H0 exits after F0's ack. Whether the reload also replaces the
    // listing host is ordinary reload policy; one live instance remains.
    let end = Instant::now() + Duration::from_secs(12);
    loop {
        pump(&mut e, now());
        let live: Vec<_> = starts(&t).into_iter().filter(|p| alive(*p)).collect();
        if !alive(both[0]) && live.len() == 1 {
            break;
        }
        assert!(Instant::now() < end, "live {live:?} of {:?}", starts(&t));
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(starts(&t).len() <= 3);
    assert!(e.control().problem.is_none());
    e.shutdown().unwrap();
}
