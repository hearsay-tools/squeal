use super::fixture::Fixture;
use squeal_hosts::container::State;

#[test]
fn missing_docker_does_not_fall_back_to_system_path() {
    let f = Fixture::new();
    f.allow(true);
    std::fs::remove_file(f.root().join("bin/docker")).unwrap();
    let e = f.runner().preflight("tool").unwrap_err();
    assert_eq!(e.state, State::DockerUnreachable);
    assert!(e.note.contains("not executable on worktree PATH"));
}

#[test]
fn preflight_refusals_never_leave_the_container_running() {
    for (flag, expected) in [
        ("timeout", State::DockerUnreachable),
        ("missing", State::ImageMissing),
        ("failstart", State::StartFailed),
        ("mismatch", State::MountMismatch),
        ("absent", State::CommandMissing),
        ("bundle", State::MountSourceMissing),
    ] {
        let f = Fixture::new();
        f.allow(true);
        if flag == "bundle" {
            std::fs::remove_dir(f.root().join("bundle")).unwrap()
        } else {
            f.write(flag, "")
        }
        let mut r = f.runner();
        if flag == "timeout" {
            r.probe_timeout_ms = 100;
        }
        let e = r.preflight(flag).unwrap_err();
        assert_eq!(e.state, expected, "{e:?}");
        if flag == "timeout" {
            assert!(e.note.contains("timed out"));
        }
        if flag == "missing" {
            assert_eq!(
                e.note,
                "container backend: no local image demo; Squeal never builds or pulls one, so build it and its tests run"
            );
        }
        if matches!(flag, "bundle" | "missing" | "timeout") {
            assert!(!f.read("calls").lines().any(|l| l.starts_with("run ")));
        }
        assert!(!f.root().join("live").exists(), "{flag}");
        assert_eq!(
            std::fs::read_dir(f.root().join("scratch")).unwrap().count(),
            0
        );
    }
}

#[test]
fn replaces_stopped_changed_or_rebuilt_but_not_healthy() {
    let f = Fixture::new();
    f.allow(true);
    let mut r = f.runner();
    let a = r.preflight("tool").unwrap();
    let b = r.preflight("tool").unwrap();
    let runs = || {
        f.read("calls")
            .lines()
            .filter(|l| l.starts_with("run "))
            .count()
    };
    assert_eq!(runs(), 1);
    assert_eq!(a.launch_stamp, b.launch_stamp);
    let calls = f.read("calls");
    for fragment in [
        "--pull=never",
        "--init",
        "--user=",
        "--label=org.squeal.managed=true",
        "--entrypoint=sleep",
        "--env=HOME=/tmp",
        "--env=MODE=dev",
        "bundle,readonly",
        "target=/app",
        "sha256:abc infinity",
    ] {
        assert!(calls.contains(fragment), "{fragment}");
    }
    f.write("live", &f.read("live").replace("running", "exited"));
    r.preflight("tool").unwrap();
    assert_eq!(runs(), 2);
    f.policy("demo", "other");
    assert_ne!(a.launch_stamp, r.preflight("tool").unwrap().launch_stamp);
    f.write("rebuilt", "");
    assert_eq!(r.preflight("tool").unwrap().image.id, "sha256:xyz");
    assert_eq!(runs(), 4);
    r.close().unwrap();
    assert_eq!(f.read("calls").matches("rm --force -- abcd").count(), 4);
}

#[test]
fn removal_checks_the_managed_label_again_and_skips_foreign_owners() {
    let f = Fixture::new();
    f.allow(true);
    f.write(
        "live",
        "beef\tother\trunning\twork1234\tbackend.process.unit\told\t1\told\n",
    );
    let mut r = f.runner();
    r.preflight("tool").unwrap();
    f.write("unlabelled", "");
    r.close().unwrap();
    let calls = f.read("calls");
    assert!(calls.contains("--filter=label=org.squeal.managed=true --filter=id=abcd"));
    assert!(!calls.contains("--filter=id=beef") && !calls.contains("rm --force"));
}
