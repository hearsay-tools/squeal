//! A clone that cannot use the shared pool goes on inside its own limits.
use super::*;

/// Registers the clone's main worktree and two linked ones with its files.
fn three_worktrees(a: &Clone, d: &Daemon) {
    a.commit();
    let linked = ["one", "two"].map(|name| a.linked(name));
    std::thread::scope(|s| {
        s.spawn(|| a.register(d, None));
        for root in &linked {
            s.spawn(move || a.register_at(root, d, None));
        }
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_unusable_pool_directory_is_said_once_and_runs_inside_the_own_limit() {
    let host = Host::new(2);
    let log = host.log();
    let pool = host.path().join("squeal");
    fs::write(&pool, "a file").unwrap();
    let a = host.clone(&timed(&log, "a", 3, 200));
    let d = Daemon::init(&a.root);
    three_worktrees(&a, &d);
    wait(|| ends(&log) == 9);
    assert_eq!(peak(&log), 2, "hostSlots, for all worktrees together");
    wait(|| a.trouble(&d));
    let notes = a.meta(&d, "notes.").unwrap();
    assert_eq!(notes.matches("cannot share test slots").count(), 1);
    assert!(notes.contains(pool.to_str().unwrap()), "{notes}");
    // Repaired: the clone takes real slots again and the note goes.
    fs::remove_file(&pool).unwrap();
    wait(|| !a.trouble(&d));
    d.shutdown();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pool_thread_that_panics_at_every_start_never_ends_the_daemon() {
    let host = Host::new(2);
    let log = host.log();
    let a = host.clone(&timed(&log, "a", 3, 200));
    let d = Daemon::init_broken_host(&a.root, "300");
    let pid = d.pid();
    three_worktrees(&a, &d);
    wait(|| ends(&log) == 9);
    assert_eq!(peak(&log), 2, "hostSlots, for all worktrees together");
    let restarts = || d.call("stats", &[])["capacity"]["restarts"].as_i64();
    wait(|| restarts() >= Some(2));
    let stats = d.call("stats", &[]);
    assert_eq!(stats["pid"], i64::from(pid));
    assert!(a.trouble(&d));
    d.shutdown();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_test_registration_never_uses_this_computers_own_pool() {
    let host = Host::new(2);
    let mut a = host.clone(&[]);
    let d = Daemon::init(&a.root);
    let run = format!("/run/user/{}", rustix::process::getuid().as_raw());
    for real in [run.as_str(), "relative"] {
        a.set("XDG_RUNTIME_DIR", real);
        assert_eq!(a.register(&d, None)["error"], "Failed", "{real}");
    }
    // One that names none gets the scratch's own, gone with the daemon.
    a.env.retain(|(n, _)| n != "XDG_RUNTIME_DIR");
    let reg = a.register(&d, None);
    assert!(reg.get("error").is_none(), "{reg:?}");
    let socket = d.scratch.socket().unwrap();
    let own = socket.with_file_name(format!("pool-{}", d.scratch.clone_id()));
    wait(|| own.join("squeal").is_dir());
    d.shutdown();
    assert!(!own.exists());
}
