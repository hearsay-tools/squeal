//! 011-491 (0.1.812 `keepPredecessorRows`): a dormant remote's tentative
//! start proves nothing about inherited debt. It neither runs nor settles
//! it, keeps it through another interruption, and leaves it to the first
//! real baseline, which runs it once.
use super::*;
use std::sync::Arc;

/// An on-demand remote that cannot start: a wake falls back to local planning.
fn dormant(t: &Scratch, seed: Seed) -> WorktreeEngine {
    fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
    let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
        "target"=>"fake", "runners"=>array!["node-test"], "lanes"=>"all", "start"=>"on-demand",
        "planning"=>"remote", "environmentMode"=>"match-local", "whenLost"=>"local", "diskCheck"=>object!{"enabled"=>false}
    }}};
    fs::write(
        t.0.join(".config/squeal/pools.json"),
        squeal_json::to_string(&settings),
    )
    .unwrap();
    let mut e = restart(t, seed, vec![a()]);
    e.configure_remote(|o| {
        o.start_host = Arc::new(|_| Err("offline".into()));
        o.log = Arc::new(|s| eprintln!("{s}"));
    })
    .unwrap();
    assert!(e.remote().unwrap().dormant());
    e
}

/// A dirty head wakes the remote at once: commit the scratch tree.
fn commit(t: &Scratch) {
    for args in [&["add", "."][..], &["commit", "-qm", "clean"]] {
        let output = Command::new("/usr/bin/git")
            .current_dir(t.0.join("repo"))
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.org"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

/// Until a tentative inventory is published; each capture keeps the debt.
fn tentative(e: &mut WorktreeEngine, key: &str) {
    let mut seen = false;
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        let Some((id, w)) = e.pending() else {
            return seen && e.status().ready;
        };
        assert!(!matches!(w, Write::Results(_)), "a tentative start ran");
        if matches!(w, Write::Inventory(_)) {
            assert!(
                e.tentative_inventory(),
                "a complete inventory while dormant"
            );
            assert!(e.owes(&a(), None) && e.owes(&a(), Some(key)));
            seen = true;
        }
        e.ack(id).unwrap();
        false
    });
    idle(e);
    assert_eq!(
        e.handover().inherited,
        [a()],
        "unresolved debt is handed on"
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn tentative_starts_keep_debt_through_a_second_interruption_to_the_real_baseline() {
    let t = lookup_only();
    // 032-1114: only a manual miss waits for a request before waking.
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"checks":[{"name":"browser","runner":"nodeTest","at":"manual"}],"coverage":{"enabled":false}}"#,
    );
    commit(&t);
    let (seed, key) = snapshot(&t);
    let mut e = dormant(&t, seed.clone());
    tentative(&mut e, &key);
    e.shutdown().unwrap();
    // The second interruption: the row is still `queued`, so the next start owes it.
    let mut e = dormant(&t, seed);
    tentative(&mut e, &key);
    e.wake_remote(true).unwrap();
    first_inventory_owes(&mut e, &key);
    idle(&mut e);
    assert!(e.owes(&a(), Some(&key)));
    e.request(&[a()], 0).unwrap();
    runs_once(&mut e, &key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_automatic_miss_wakes_and_runs_once_even_on_local_fallback() {
    let t = lookup_only();
    commit(&t);
    let (seed, key) = snapshot(&t);
    let mut e = dormant(&t, seed);
    first_inventory_owes(&mut e, &key);
    assert!(!e.tentative_inventory());
    runs_once(&mut e, &key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_failed_dormant_listing_still_wakes_for_an_automatic_miss() {
    let t = lookup_only();
    commit(&t);
    let (seed, key) = snapshot(&t);
    let mut e = dormant(&t, seed);
    let (entered, listed) = std::sync::mpsc::channel();
    e.dormant_walks(move |_| {
        entered.send(()).unwrap();
        Err(std::io::Error::other("walks unavailable"))
    });
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        listed.try_recv().is_ok()
    });
    runs_once(&mut e, &key);
    e.shutdown().unwrap();
}
