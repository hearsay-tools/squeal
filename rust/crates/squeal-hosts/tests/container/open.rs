//! Commands over the shells that stay open in a container.
use super::{
    fixture::Fixture,
    verified::{batch, since},
};
use squeal_hosts::{
    container::{Batch, ContainerRunner, State, mark},
    process::command::HostOutcome,
};
use std::{fs, thread, time::Duration};
#[cfg(target_os = "linux")]
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

/// What the open shells of the fake container find there.
fn fixture() -> Fixture {
    let f = Fixture::new();
    f.allow(true);
    // What runs in a real container does not end with the Docker client.
    f.executable(
        "bin/sh",
        "#!/bin/sh\n[ ! -x /usr/bin/setsid ] || exec /usr/bin/setsid /bin/sh \"$@\"\nexec /bin/sh \"$@\"\n",
    );
    f.executable(
        "bin/tool",
        "#!/bin/sh\n[ ! -f later ] || /bin/mv later started\n: >met\necho \"slot:${SQUEAL_SLOT-}\"\nexec /bin/sh payload.sh tool \"$@\"\n",
    );
    f
}
/// In a container whose shell has answered.
fn asked(f: &Fixture) -> ContainerRunner<'_> {
    let mut r = f.runner();
    r.preflight("tool").unwrap();
    r.preflight("tool").unwrap();
    since(f);
    r
}
fn run(f: &Fixture, word: &str) -> Batch {
    let mut b = batch(f);
    b.args = vec![word.into()];
    b.slots.insert("SQUEAL_SLOT".into(), "2".into());
    b.mark = Some(mark(f.root(), "tool", word));
    b
}

#[test]
fn the_second_run_starts_no_docker_command() {
    let f = fixture();
    let mut r = asked(&f);
    for (n, calls) in [&["inspect", "exec"][..], &["inspect"], &["inspect"]]
        .into_iter()
        .enumerate()
    {
        let beside = r.beside("tool", None).unwrap();
        let (ran, cut) = beside.run_open(&run(&f, "it's"), None).unwrap();
        assert_eq!(ran.outcome, HostOutcome::Pass, "{n}");
        assert_eq!(ran.exit.unwrap().code, Some(0));
        assert!(cut.is_none());
        assert_eq!(since(&f), calls, "{n}");
    }
    assert_eq!(f.read("logs/out"), "slot:2\nout:tool it's\n".repeat(3));
    assert_eq!(f.read("logs/err"), "diagnostic\n".repeat(3));
    let left = fs::read_dir(f.root().join("cache")).unwrap().flatten();
    let left: Vec<_> = left.map(|e| e.file_name()).collect();
    assert!(
        !left
            .iter()
            .any(|n| n.to_string_lossy().starts_with("docker-")),
        "{left:?}"
    );
    r.close().unwrap();
}

#[test]
fn a_failure_has_its_code_and_its_words() {
    let f = fixture();
    let mut r = asked(&f);
    let beside = r.beside("tool", None).unwrap();
    let (ran, _) = beside.run_open(&run(&f, "fail"), None).unwrap();
    assert_eq!(ran.exit.unwrap().code, Some(4));
    let HostOutcome::Fail(why) = ran.outcome else {
        panic!("{:?}", ran.outcome)
    };
    assert!(why.described.summary.to_string().contains("failed here"));
    assert!(
        ran.failure
            .unwrap()
            .to_string()
            .contains("in container backend")
    );
    // A command that is gone is no failed test.
    fs::remove_file(f.root().join("bin/tool")).unwrap();
    let e = beside.run_open(&run(&f, ""), None).err().unwrap();
    assert_eq!(e.state, State::CommandMissing, "{e:?}");
}

/// Its evidence is frozen first, its processes end, and the container stays.
#[cfg(target_os = "linux")]
#[test]
fn a_cut_run_ends_alone() {
    for how in ["cancelled", "expired"] {
        let f = fixture();
        let mut r = asked(&f);
        let beside = r.beside("tool", None).unwrap();
        let mut b = run(&f, "block");
        if how == "expired" {
            b.timeout_ms = 700;
        }
        let frozen = Arc::new(AtomicBool::new(false));
        let (seen, active) = (frozen.clone(), f.root().join("active"));
        b.before_signal = Some(Box::new(move |_| {
            seen.store(active.exists(), Ordering::Release);
        }));
        let stop = AtomicBool::new(false);
        let (ran, cut) = thread::scope(|threads| {
            threads.spawn(|| {
                let end = Instant::now() + Duration::from_secs(5);
                while !f.root().join("active").exists() && Instant::now() < end {
                    thread::sleep(Duration::from_millis(5));
                }
                stop.store(how == "cancelled", Ordering::Release);
            });
            beside.run_open(&b, Some(&stop)).unwrap()
        });
        assert_eq!(
            (ran.cancelled, ran.expired),
            (how == "cancelled", how == "expired")
        );
        assert!(matches!(ran.outcome, HostOutcome::Error(_)), "{how}");
        assert!(frozen.load(Ordering::Acquire), "{how}");
        r.end(&cut.unwrap()).unwrap();
        let pid = f.read("active").trim().to_owned();
        let left = fs::read_to_string(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        assert!(!left.contains("sleep"), "{how}: {left}");
        assert!(f.root().join("live").exists(), "{how}");
        // The next one has a shell of its own.
        let (next, _) = beside.run_open(&run(&f, "x"), None).unwrap();
        assert_eq!(next.outcome, HostOutcome::Pass, "{how}");
    }
}

#[test]
fn a_run_whose_shell_dies_has_no_outcome_and_an_idle_one_is_replaced() {
    let f = fixture();
    let mut r = asked(&f);
    let beside = r.beside("tool", None).unwrap();
    beside.run_open(&run(&f, "x"), None).unwrap();
    let kill = |pid: &str| {
        let done = std::process::Command::new("kill")
            .args(["-KILL", pid.trim()])
            .status();
        assert!(done.unwrap().success());
    };
    let first = f.read("shell-pid");
    kill(&first);
    thread::sleep(Duration::from_millis(300));
    let (ran, _) = beside.run_open(&run(&f, "x"), None).unwrap();
    assert_eq!(ran.outcome, HostOutcome::Pass);
    assert_ne!(f.read("shell-pid"), first);
    let e = thread::scope(|threads| {
        threads.spawn(|| {
            while f.read("active").is_empty() {
                thread::sleep(Duration::from_millis(5));
            }
            kill(&f.read("shell-pid"));
            // Its command goes with it here, as nothing owns it. Without
            // `setsid` it can have ended with its shell.
            let _ = std::process::Command::new("kill")
                .args(["-KILL", f.read("active").trim()])
                .status();
        });
        beside.run_open(&run(&f, "block"), None).err().unwrap()
    });
    assert_eq!(e.state, State::DockerUnreachable, "{e:?}");
}

/// The look ends here only when the command has begun.
#[test]
fn a_question_is_answered_beside_its_look() {
    let f = fixture();
    let mut r = asked(&f);
    f.write("meet", "");
    let ready = r.selected("tool").unwrap();
    let (now, said) = r.ask(&run(&f, "x"), None).unwrap().unwrap();
    assert_eq!(now.id, ready.id);
    assert_eq!(said, "slot:2\nout:tool x\n");
    assert!(!f.read("calls").contains("alone"));
    assert_eq!(since(&f), ["inspect"]);
}

#[test]
fn a_container_that_moved_during_a_question_has_no_answer() {
    // "later" is a start that comes when the command has begun.
    for change in ["rebuilt", "started", "namesake", "later", "exited", "gone"] {
        let f = fixture();
        let mut r = asked(&f);
        match change {
            "exited" => f.write("live", &f.read("live").replace("running", change)),
            "gone" => fs::remove_file(f.root().join("live")).unwrap(),
            _ => f.write(change, "two\n"),
        }
        if change == "later" {
            f.write("meet", "");
        }
        assert!(r.ask(&run(&f, "x"), None).unwrap().is_none(), "{change}");
        assert!(r.selected("tool").is_none(), "{change}");
        assert!(!f.read("calls").contains("alone"), "{change}");
        since(&f);
        // Everything is checked then.
        let _ = r.preflight("tool");
        assert_eq!(since(&f)[..2], ["version", "image"], "{change}");
    }
}
