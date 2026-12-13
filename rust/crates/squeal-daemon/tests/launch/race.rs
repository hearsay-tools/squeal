use super::{
    process::{assert_reaped, finish, launch, probe, until},
    *,
};
use std::env;

#[test]
fn client() {
    let Some(index) = env::var_os("SQUEAL_TEST_CLIENT_INDEX") else {
        return;
    };
    let root = env::current_dir().unwrap();
    let s = Scratch::open(&root).unwrap();
    let index = index.to_str().unwrap();
    if index == "abandon" {
        let result = ensure(&s, &launch(&root), deadline(), |s, d| {
            if root.join("starts").exists() {
                std::process::exit(17);
            }
            probe(s, d)
        });
        panic!("expected death before guard adoption: {result:?}");
    }
    fs::write(root.join(format!("waiting-{index}")), []).unwrap();
    until(|| root.join("go").exists());
    let ready = ensure(&s, &launch(&root), deadline(), probe).unwrap();
    let result = root.join(format!("result-{index}"));
    fs::write(&result, ready.incarnation).unwrap();
    fs::write(root.join(format!("done-{index}")), []).unwrap();
    until(|| root.join("clients-exit").exists());
}

#[test]
fn concurrent_processes_join_then_restart_after_abrupt_loss_with_all_clients_alive() {
    let (dir, s) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let mut clients: Vec<_> = (0..4)
        .map(|i| {
            Command::new(env::current_exe().unwrap())
                .args(["--exact", "race::client"])
                .env_clear()
                .env("SQUEAL_TEST_CLIENT_INDEX", i.to_string())
                .current_dir(&root)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    until(|| (0..4).all(|i| root.join(format!("waiting-{i}")).exists()));
    fs::write(root.join("go"), []).unwrap();
    until(|| probe(&s, deadline()).is_ok());
    let first = probe(&s, deadline()).unwrap();
    assert_eq!(first.lifecycle, Lifecycle::Starting);
    fs::write(root.join("registered"), []).unwrap();
    until(|| (0..4).all(|i| root.join(format!("done-{i}")).exists()));
    for i in 0..4 {
        assert_eq!(
            fs::read_to_string(root.join(format!("result-{i}"))).unwrap(),
            first.incarnation
        );
    }
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"x");
    fs::write(root.join(&first.incarnation), []).unwrap();
    until(|| ServerGuard::acquire(&s).is_ok());
    assert_reaped(&root);
    assert!(s.socket().unwrap().exists());
    let next = ensure(&s, &launch(&root), deadline(), probe).unwrap();
    assert_ne!(first.incarnation, next.incarnation);
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"xx");
    finish(&root, &s);
    for client in &mut clients {
        assert!(client.try_wait().unwrap().is_none());
    }
    fs::write(root.join("clients-exit"), []).unwrap();
    for mut client in clients {
        until(|| client.try_wait().unwrap().is_some());
        assert!(client.wait().unwrap().success());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn launcher_death_before_guard_adoption_leaves_one_successor() {
    use rustix::process::{Pid, WaitOptions, set_child_subreaper, waitpid};
    // Isolate the Linux subreaper flag and waitpid from every other test.
    if env::var_os("SQUEAL_TEST_SUBREAPER").is_none() {
        let mut supervisor = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "race::launcher_death_before_guard_adoption_leaves_one_successor",
                "--nocapture",
            ])
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("SQUEAL_TEST_SUBREAPER", "1")
            .spawn()
            .unwrap();
        let bound = Instant::now() + Duration::from_secs(12);
        while supervisor.try_wait().unwrap().is_none() {
            assert!(Instant::now() < bound);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(supervisor.wait().unwrap().success());
        return;
    }
    set_child_subreaper(Some(Pid::INIT)).unwrap();
    let (dir, s) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let gate = root.join("before-adoption");
    fs::write(&gate, []).unwrap();
    let mut starter = Command::new(env::current_exe().unwrap())
        .args(["--exact", "race::client"])
        .env_clear()
        .env("SQUEAL_TEST_CLIENT_INDEX", "abandon")
        .current_dir(&root)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    until(|| starter.try_wait().unwrap().is_some());
    assert_eq!(starter.wait().unwrap().code(), Some(17));
    File::open(s.launch_lock().unwrap())
        .unwrap()
        .try_lock()
        .unwrap();
    assert!(!s.socket().unwrap().exists());
    assert_eq!(
        ServerGuard::acquire(&s).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    let err = ensure(
        &s,
        &launch(&root),
        Instant::now() + Duration::from_millis(80),
        probe,
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    fs::write(root.join("registered"), []).unwrap();
    fs::remove_file(gate).unwrap();
    let ready = ensure(&s, &launch(&root), deadline(), probe).unwrap();
    assert!(ready.launched.is_none());
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"x");
    fs::write(root.join("finish"), []).unwrap();
    let pid = Pid::from_raw(
        fs::read_to_string(root.join("server-pid"))
            .unwrap()
            .parse()
            .unwrap(),
    )
    .unwrap();
    until(|| {
        waitpid(Some(pid), WaitOptions::NOHANG)
            .unwrap()
            .is_some_and(|(_, status)| {
                assert_eq!(status.exit_status(), Some(0));
                true
            })
    });
    assert!(ServerGuard::acquire(&s).is_ok());
    assert_reaped(&root);
}
