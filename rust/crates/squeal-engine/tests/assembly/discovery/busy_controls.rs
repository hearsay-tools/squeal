use super::busy::{alive, backlog, busy, file, now, outcome, ready, settle, starts};
use super::*;

// 032-354 controls: only a local Vitest Backlog tier lists beside itself.
// Edit and Turn tiers keep deferring discovery to their end, and a reload
// during a detached tier keeps the original session through its ack.

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_tier_still_defers_discovery() {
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
    t.write("leaf.mjs", "export default 2;");
    let until_quiet = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until_quiet {
        pump(&mut e, now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(starts(&t).len(), 1);
    assert!(!e.control().ready);
    fs::remove_file(t.0.join("gate")).unwrap();
    outcome(&mut e);
    ready(&mut e);
    assert_eq!(starts(&t).len(), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_turn_tier_still_defers_discovery() {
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
    t.write("leaf.mjs", "export default 2;");
    let until_quiet = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until_quiet {
        pump(&mut e, now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(starts(&t).len(), 1);
    assert!(!e.control().ready);
    fs::remove_file(t.0.join("gate")).unwrap();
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
