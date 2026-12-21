//! A third local command against two stable 0.1.812 holders under
//! `hostSlots: 2.0` in a large file: it waits, runs only after a release and
//! leaks nothing. Control: with the setting gone, the same third command
//! runs at once on permit 2 beside the same holders.
use super::fixture::{
    Home, cpus, default_slots, finish_holders, held, large_two_point_zero, permit, release,
    two_stable_holders, within,
};
use std::{
    process::Stdio,
    time::{Duration, Instant},
};

/// Whether this machine tells 2 slots from the default.
fn distinguishes() -> bool {
    let cpus = cpus();
    if cpus < 4 {
        // With 3 CPUs the default is 2 too: the base would wait as well.
        eprintln!("skipped: {cpus} CPUs cannot tell 2 slots from the default");
    }
    cpus >= 4
}

#[test]
fn a_third_local_command_waits_for_a_stable_holder_to_release() {
    if !distinguishes() {
        return;
    }
    let home = Home::new();
    home.write(&large_two_point_zero());
    let mut reap = two_stable_holders(&home);
    let third = home
        .rust()
        .args(["exec", "--", "touch", "ran"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let id = third.id();
    reap.0.push(third);
    let waiting = |m: &squeal_json::Value| m["command"] == "touch ran" && m["grant"] == 0;
    let by = Instant::now() + Duration::from_secs(12);
    while !home.marks().iter().any(waiting) {
        assert!(
            !home.path().join("ran").exists(),
            "ran past two held permits: {:?}",
            home.marks()
        );
        assert!(Instant::now() < by, "no waiter mark: {:?}", home.marks());
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        !home.path().join("ran").exists(),
        "ran past two held permits"
    );
    assert!(!home.pool().join("pool.2.lock").exists() || !held(&home.pool().join("pool.2.lock")));
    release(&reap.1[0]);
    let third = reap.0.pop().unwrap();
    assert_eq!(third.id(), id);
    let out = within(third, Duration::from_secs(20)).expect("third never started");
    assert!(home.path().join("ran").exists(), "{out:?}");
    // Permit 1 of 2: the one the first holder released.
    assert_eq!(permit(&out), (1, 2), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("waiting for a host permit: 2 of 2"),
        "{out:?}"
    );
    finish_holders(reap);
    home.assert_released();
}

/// Control: the holders took their permits under `hostSlots: 2.0`, then the
/// file is removed. The third command reads the default, takes permit 2 at
/// once and never waits, so the wait above is the setting's doing.
#[test]
fn control_without_the_setting_a_third_command_runs_at_once() {
    if !distinguishes() {
        return;
    }
    let home = Home::new();
    home.write(&large_two_point_zero());
    let reap = two_stable_holders(&home);
    std::fs::remove_file(home.config()).unwrap();
    let third = home
        .rust()
        .args(["exec", "--", "touch", "ran"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let out = within(third, Duration::from_secs(10)).expect("third waited without a cap");
    assert!(home.path().join("ran").exists(), "{out:?}");
    // Permit 3: the first free one beside the two still held.
    assert_eq!(permit(&out), (3, default_slots()), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("waiting for a host permit"), "{err}");
    assert!(held(&home.pool().join("pool.0.lock")) && held(&home.pool().join("pool.1.lock")));
    finish_holders(reap);
    home.assert_released();
}
