mod review_proof {
//! Independent fault ordering through the engine and real peer processes.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn tries(t: &Scratch) -> usize {
    fs::read_to_string(t.0.join("ssh-tries")).unwrap_or_default().lines().count()
}
fn advance(w: &mut Watched, until: impl Fn(&Watched) -> bool, seconds: u64) -> bool {
    let by = Instant::now() + Duration::from_secs(seconds);
    while !until(w) && Instant::now() < by {
        w.batches.extend(pump(&mut w.e, crate::discovery::busy::now()));
        std::thread::sleep(Duration::from_millis(3));
    }
    until(w)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn review_dropped_lanes() {
    let rounds = std::env::var("REVIEW_ROUNDS").unwrap().parse::<usize>().unwrap();
    let case = std::env::var("REVIEW_CASE").unwrap();
    let mut broken = 0;
    for round in 0..rounds {
        let names = ["a.test.mjs", "b.test.mjs", "v.spec.mjs"];
        let (t, mut w) = remote("review1060", &names);
        let seeded = advance(&mut w, |_| held(&t).len() == 3, 20);
        assert!(seeded, "healthy seed failed");
        let first = held(&t);
        let node = first.iter().find(|(_, f)| f == names[0]).unwrap().0.clone();
        let vitest = first.iter().find(|(_, f)| f == names[2]).unwrap().0.clone();
        assert_ne!(node, vitest);
        let own = first.iter().filter(|(p, _)| p == &node).count();
        assert_eq!(own, 2);
        let before = tries(&t);
        fs::write(t.0.join("hold-ssh"), "").unwrap();
        kill(&node);
        let reconnecting = advance(&mut w, |_| tries(&t) > before, 10);
        if case == "two-lanes" {
            kill(&vitest);
            let by = Instant::now() + Duration::from_millis(250);
            advance(&mut w, |_| Instant::now() >= by, 2);
        }
        fs::remove_file(t.0.join("hold-ssh")).unwrap();
        for path in names { release(&t, path); }
        let began = Instant::now();
        let recovered = advance(&mut w, |w| names.iter().all(|p| w.said(p).contains(&PASS)), 10);
        let seconds = began.elapsed().as_secs_f64();
        let mut results = BTreeMap::new();
        for name in names { results.insert(name, w.said(name).iter().filter(|s| **s == PASS).count()); }
        let seqs: BTreeSet<_> = w.batches.iter().map(|b| b.seq).collect();
        let duplicate_batches = w.batches.len() - seqs.len();
        let duplicate_files = results.values().filter(|n| **n > 1).count();
        let all_calls = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
        let status = format!("{:?}", w.e.status());
        println!("REVIEW_ROW={}", object!{
            "case"=>case.clone(), "round"=>round as i64, "seeded"=>seeded,
            "reconnecting_before_second_drop"=>reconnecting, "recovered"=>recovered,
            "seconds"=>seconds, "accepted"=>format!("{results:?}"),
            "duplicate_batches"=>duplicate_batches as i64, "duplicate_files"=>duplicate_files as i64,
            "calls"=>all_calls, "status"=>status, "batches"=>format!("{:?}",w.batches)
        });
        broken += usize::from(!recovered || duplicate_batches > 0 || duplicate_files > 0);
        w.e.shutdown().unwrap();
    }
    assert_eq!(broken, 0, "{broken} rows did not recover exactly once");
}

}
