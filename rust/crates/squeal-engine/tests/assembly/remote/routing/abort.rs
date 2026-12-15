use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn shutdown_during_handshake() {
    abort(false)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn wake_during_handshake() {
    abort(true)
}

fn abort(wake: bool) {
    let t = Scratch::new("abort");
    let root = t.0.join("repo");
    for args in [
        vec!["add", "."],
        vec![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "base",
        ],
    ] {
        assert!(
            Command::new("git")
                .current_dir(&root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    fs::write(t.0.join("block"), "").unwrap();
    let mut e = setup(
        &t,
        object! {"target"=>"box","environmentMode"=>"match-local","start"=>"on-demand","runners"=>"all","lanes"=>"all","listWhenDormant"=>true,"diskCheck"=>object!{"enabled"=>false}},
        single(),
    );
    until(|| {
        pump(&mut e, 0);
        t.0.join("pid").metadata().is_ok_and(|m| m.len() > 0)
    });
    let pid = fs::read_to_string(t.0.join("pid")).unwrap();
    let live = || {
        Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap()
            .status
            .success()
    };
    let lock = fs::File::options()
        .write(true)
        .open(t.0.join("squeal/dormant-listing.lock"))
        .unwrap();
    assert!(live() && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)));
    let start = Instant::now();
    if wake {
        e.wake_remote(true).unwrap();
    } else {
        e.shutdown().unwrap();
    }
    loop {
        let alive = live();
        let locked = lock.try_lock().is_err();
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "alive={alive} locked={locked}"
        );
        if !locked {
            lock.unlock().unwrap();
            if !alive {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
