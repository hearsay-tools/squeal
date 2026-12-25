//! One pool for every daemon of the user on this computer.
use super::*;

/// Three clones that start at the same moment, each with two node:test files. The most files that ran together. No file ends before every
/// clone runs one or was refused, so a clone past the limit cannot come too
/// late to count. A refused clone looks again after 2 s, as stable does.
fn three(slots: usize, separate: bool) -> usize {
    let host = Host::new(slots);
    let log = host.log();
    let hold = log.with_extension("hold");
    fs::write(&hold, "").unwrap();
    let clones: Vec<(&str, Clone, Daemon)> = ["a", "b", "c"]
        .into_iter()
        .map(|name| {
            let mut clone = host.clone(&timed(&log, name, 2, 250));
            if separate {
                let own = host.path().join(name);
                fs::create_dir(&own).unwrap();
                clone.set("XDG_RUNTIME_DIR", own.to_str().unwrap());
            }
            let d = Daemon::init(&clone.root);
            (name, clone, d)
        })
        .collect();
    // All ask at the same moment, and again at each release.
    std::thread::scope(|s| {
        for (_, clone, d) in &clones {
            s.spawn(move || clone.register(d, None));
        }
    });
    // One clock for both barriers.
    let by = Instant::now() + Duration::from_secs(20);
    crate::poll::until(by, 50, || {
        let ran = text(&log);
        (clones.iter()).all(|(n, c, d)| ran.contains(&format!("S {n}")) || c.waits(d).is_some())
    });
    fs::remove_file(&hold).unwrap();
    crate::poll::until(by, 10, || ends(&log) == 6);
    for (_, _, d) in clones {
        d.shutdown();
    }
    peak(&log)
}

#[test]
#[ignore = "requires paired Node executables"]
fn three_clones_together_never_run_more_than_the_shared_slots() {
    assert_eq!(three(2, false), 2);
}

#[test]
#[ignore = "requires paired Node executables"]
fn three_clones_that_all_want_the_last_slot_run_one_at_a_time() {
    assert_eq!(three(1, false), 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn three_clones_with_their_own_pool_directories_run_more() {
    // The counter sees an overlap when nothing prevents it: each clone runs
    // its two files side by side in a pool of its own (032-602).
    assert_eq!(three(2, true), 6);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_full_pool_shows_the_wait_and_never_holds_up_an_edit() {
    let host = Host::new(2);
    let log = host.log();
    let mut stable = host.stable(2);
    stable.say("acquire 2 1 checkpoint");
    assert_eq!(stable.expect("grant"), "grant 2");
    let a = host.clone(&timed(&log, "a", 3, 50));
    let d = Daemon::init(&a.root);
    // Status names the wait of a file that the store has as queued: so far
    // that is what an earlier owner left (032-397 has the others).
    let first = a.register(&d, None);
    let id = first["registration"].as_str().unwrap();
    wait(|| a.waits(&d).is_some());
    let root = a.root.to_str().unwrap();
    assert!(d.call("unregister", &[root, id]).get("error").is_none());
    assert!(a.waits(&d).is_none(), "the wait ends with its owner");
    let reg = a.register(&d, None);
    let id = reg["registration"].as_str().unwrap();
    wait(|| a.waits(&d).is_some());
    let said = a.said(&d);
    let why = "the host is busy (Squeal's daemons hold 2 of 2 test slots)";
    assert!(said.contains("waiting for CPU since "), "{said}");
    assert!(said.contains(why), "{said}");
    let lanes = a.waits(&d).unwrap();
    let wait_ = &lanes["node-test"];
    assert_eq!(wait_["hostSlots"], 2, "{lanes:?}");
    assert_eq!(wait_["grants"], 2);
    assert_eq!(starts(&log), 0, "stable's slots are stable's");
    // The user's edit does not wait for a slot.
    let at = Instant::now();
    fs::write(a.root.join("1.test.mjs"), logged(&log, "edit", 50)).unwrap();
    wait(|| text(&log).contains("S edit"));
    assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(starts(&log), 1, "only the edit");
    // Stable is killed: its slots are free at once, its mark may stay.
    stable.kill();
    wait(|| ends(&log) == 3);
    wait(|| a.waits(&d).is_none());
    assert_eq!(a.status(&d, id)["registration"], reg["registration"]);
    d.shutdown();
}

#[test]
#[ignore = "requires paired Node executables"]
fn stable_waits_for_a_rust_daemons_slots_and_gets_them_when_it_is_killed() {
    let host = Host::new(1);
    let log = host.log();
    let a = host.clone(&timed(&log, "a", 1, 8_000));
    let d = Daemon::init(&a.root);
    a.register(&d, None);
    wait(|| starts(&log) == 1);
    let mut stable = host.stable(1);
    stable.say("acquire 1 1 checkpoint");
    assert_eq!(stable.expect("grant"), "grant 0");
    d.kill();
    stable.say("acquire 1 1 checkpoint");
    assert_eq!(stable.expect("grant"), "grant 1");
    stable.finish();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_clone_that_stops_or_changes_its_settings_frees_its_slots_for_a_waiting_one() {
    let host = Host::new(1);
    let log = host.log();
    let mut a = host.clone(&timed(&log, "a", 1, 60_000));
    let b = host.clone(&timed(&log, "b", 2, 50));
    let (da, db) = (Daemon::init(&a.root), Daemon::init(&b.root));
    let old = a.register(&da, None);
    wait(|| starts(&log) == 1);
    b.register(&db, None);
    wait(|| b.waits(&db).is_some());
    assert_eq!(starts(&log), 1);
    // `a` starts again with two slots, and holds one of them.
    a.set("XDG_CONFIG_HOME", &host.slots("two", 2));
    let id = old["registration"].as_str().unwrap();
    let new = a.register(&da, Some(id));
    assert_ne!(new["registration"].as_str(), Some(id));
    // `b` still counts with one slot: it runs only when that one is free.
    let id = new["registration"].as_str().unwrap();
    let root = a.root.to_str().unwrap();
    assert!(da.call("unregister", &[root, id]).get("error").is_none());
    wait(|| text(&log).matches("E b").count() == 2);
    da.shutdown();
    db.shutdown();
}
