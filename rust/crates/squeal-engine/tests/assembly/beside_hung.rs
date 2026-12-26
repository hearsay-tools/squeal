//! 032-777: a file that hangs does not leave its lane four files at a time.
use super::discovery::busy::now;
use super::lanes::{FAIL, PASS, Watched, both, file, hold, ran, release};
use super::*;
use squeal_scheduler::{Kind, Tier};

/// Longer than a file may run without a result before its lane goes on.
const LATER: u64 = 61_000;

/// Two full batches of Vitest files; `f00`, of the first, does not end.
fn stuck(name: &str) -> (Scratch, Watched) {
    let t = both(name, r#","runner":{"backlogTierSize":10}"#);
    for n in 0..20 {
        file(&t, &format!("f{n:02}.spec.mjs"));
    }
    hold(&t, &["f00"]);
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut w = Watched::new(e);
    // Told of nine ends: one file is left.
    w.until("the first batch", |w| {
        ran(&t).len() == 10 && w.e.tails().map(|(_, left)| left).eq([1])
    });
    (t, w)
}
fn later(
    w: &mut Watched,
    after: u64,
    what: &str,
    mut done: impl FnMut(&Watched) -> bool,
) -> Vec<Tier> {
    let mut tiers: Vec<Tier> = vec![];
    let end = Instant::now() + Duration::from_secs(30);
    while !done(w) {
        w.batches.extend(pump(&mut w.e, now() + after));
        for tier in w.e.active_tiers() {
            if tiers.iter().all(|t| t.id != tier.id) {
                tiers.push(tier.clone());
            }
        }
        assert!(
            Instant::now() < end,
            "{what}: {:?}\n{:?}",
            w.e.status(),
            w.batches
        );
        std::thread::sleep(Duration::from_millis(3));
    }
    tiers
}
fn settled(w: &Watched) -> bool {
    let c = w.e.control();
    c.ready && !c.running && w.e.status().files.iter().all(|f| f.current)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_next_full_batch_runs_and_counts_beside_a_file_that_hangs() {
    let (t, mut w) = stuck("beside-hung");
    let second = |w: &Watched| (10..20).all(|n| w.said(&format!("f{n}.spec.mjs")) == [PASS]);
    let tiers = later(&mut w, LATER, "the second batch", second);
    assert_eq!(tiers.len(), 2, "{tiers:?}");
    assert_eq!((tiers[1].kind, tiers[1].files.len()), (Kind::Backlog, 10));
    assert!(w.said("f00.spec.mjs").is_empty(), "it still runs");
    release(&t, "f00");
    later(&mut w, 2 * LATER, "settled", settled);
    assert_eq!(w.said("f00.spec.mjs"), [PASS]);
    assert_eq!(ran(&t).len(), 20, "each file ran once");
    w.once();
    w.e.shutdown().unwrap();
}

/// The edit cuts both runs, and nothing is lost or counted twice.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_meanwhile_waits_for_neither_run() {
    let (t, mut w) = stuck("beside-hung-edit");
    let slow: Vec<_> = (10..20).map(|n| format!("f{n}")).collect();
    hold(&t, &slow.iter().map(String::as_str).collect::<Vec<_>>());
    later(&mut w, LATER, "both", |w| {
        w.e.active_tiers().count() == 2 && ran(&t).len() > 10 && w.e.control().ready
    });
    let both: Vec<_> = w.e.active_tiers().map(|t| t.id).collect();
    t.write("f15.mjs", "export default 2;");
    later(&mut w, LATER, "the cut", |w| {
        w.e.active_tiers().all(|t| !both.contains(&t.id))
    });
    for name in &slow {
        release(&t, name);
    }
    later(&mut w, LATER, "the edit", |w| {
        w.said("f15.spec.mjs").last() == Some(&FAIL)
    });
    assert!(
        w.said("f00.spec.mjs")
            .iter()
            .all(|s| s.0 != Decision::Accepted)
    );
    release(&t, "f00");
    later(&mut w, 2 * LATER, "settled", settled);
    w.once();
    w.e.shutdown().unwrap();
}
