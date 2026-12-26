//! The shell that stays open in a container that passed every check.
use super::{
    fixture::Fixture,
    verified::{batch, since},
};
use squeal_hosts::container::{ContainerRunner, State};
use squeal_json::Value;
use std::{thread::sleep, time::Duration};

fn fixture() -> Fixture {
    let f = Fixture::new();
    f.allow(true);
    f.write(
        "squeal.config.json",
        r#"{"containers":{"backend":{"image":"demo","workdir":"/app"}}}"#,
    );
    f
}
fn packages(r: &mut ContainerRunner<'_>) -> Value {
    r.preflight("tool").unwrap().key.descriptor["packages"].clone()
}
/// The process that the fake container has as its shell.
fn pid(f: &Fixture) -> String {
    let pid = f.read("shell-pid").trim().to_owned();
    assert!(!pid.is_empty());
    pid
}
fn ends(pid: &str) {
    for _ in 0..200 {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        if stat.is_empty() || stat.contains(") Z ") {
            return;
        }
        sleep(Duration::from_millis(10));
    }
    panic!("shell {pid} is still there");
}

#[test]
fn one_shell_answers_from_the_second_question_on() {
    let f = fixture();
    let mut r = f.runner();
    let first = packages(&mut r);
    since(&f);
    assert_eq!(packages(&mut r), first);
    // The look that tells which start answered comes after the answer.
    assert_eq!(since(&f), ["exec", "inspect"]);
    let shell = pid(&f);
    assert_eq!(packages(&mut r), first);
    assert_eq!(since(&f), ["inspect"]);
    r.still_selected("tool", None).unwrap();
    assert!(since(&f).is_empty());
    f.write("installed", "libpq=16\n");
    let e = r.still_selected("tool", None).unwrap_err();
    assert_eq!(e.state, State::Rekey);
    assert_ne!(packages(&mut r), first);
    assert_eq!(since(&f), ["inspect"]);
    assert_eq!(pid(&f), shell);
}

#[test]
fn a_container_without_a_shell_that_answers_is_asked_by_commands() {
    for flag in ["no-shell", "mute"] {
        let f = fixture();
        f.write(flag, "");
        let mut r = f.runner();
        let first = packages(&mut r);
        since(&f);
        for n in 0..4 {
            f.write("installed", &format!("libpq={n}\n"));
            assert_ne!(packages(&mut r), first, "{flag}");
            let mut wanted = vec!["exec", "inspect", "exec"];
            // Three that gave no answer are enough.
            if n == 3 {
                wanted.remove(0);
            }
            assert_eq!(since(&f), wanted, "{flag} {n}");
        }
        if flag == "mute" {
            ends(&pid(&f));
        }
        // Another container of this image has none either. It is not tried.
        r.close().unwrap();
        packages(&mut r);
        since(&f);
        packages(&mut r);
        assert_eq!(since(&f), ["inspect", "exec"], "{flag}");
    }
}

/// The answer of before the limit, which comes after it, is about packages of
/// another moment.
#[test]
fn an_answer_that_comes_too_late_is_never_read() {
    let f = fixture();
    let mut r = f.runner();
    let first = packages(&mut r);
    assert_eq!(packages(&mut r), first);
    let shell = pid(&f);
    f.write("late", "");
    let asked = std::thread::scope(|s| {
        s.spawn(|| {
            while f.root().join("late").exists() {
                sleep(Duration::from_millis(5));
            }
            f.write("installed", "libpq=16\n");
        });
        packages(&mut r)
    });
    assert_ne!(asked, first);
    for _ in 0..12 {
        sleep(Duration::from_millis(100));
        assert_eq!(packages(&mut r), asked);
    }
    assert_ne!(pid(&f), shell);
}

#[test]
fn another_start_gets_another_shell() {
    let f = fixture();
    let mut r = f.runner();
    let first = packages(&mut r);
    packages(&mut r);
    let shell = pid(&f);
    since(&f);
    // This fake shell lives on, which no process of a real container can.
    f.write("started", "two\n");
    assert_eq!(packages(&mut r), first);
    assert_eq!(since(&f)[..2], ["inspect", "version"]);
    ends(&shell);
    packages(&mut r);
    assert_ne!(pid(&f), shell);
}

#[test]
fn a_shell_that_was_killed_is_replaced() {
    let f = fixture();
    let mut r = f.runner();
    let first = packages(&mut r);
    packages(&mut r);
    let shell = pid(&f);
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &shell])
        .status();
    assert!(kill.unwrap().success());
    ends(&shell);
    since(&f);
    f.write("installed", "libpq=16\n");
    assert_ne!(packages(&mut r), first);
    assert_eq!(since(&f), ["inspect", "exec"]);
    packages(&mut r);
    assert_eq!(since(&f), ["exec", "inspect"]);
    assert_ne!(pid(&f), shell);
}

#[test]
fn it_ends_with_its_runner_and_with_the_consent() {
    for how in ["drop", "close", "consent", "failed"] {
        let f = fixture();
        let mut r = f.runner();
        packages(&mut r);
        packages(&mut r);
        let shell = pid(&f);
        match how {
            "close" => r.close().unwrap(),
            "consent" => {
                f.allow(false);
                let e = r.preflight("tool").unwrap_err();
                assert_eq!(e.state, State::Unconsented);
            }
            "failed" => {
                f.policy("demo", "dev");
                f.write("live", &f.read("live").replace("running", "exited"));
                r.run_batch(&batch(&f), None).unwrap_err();
            }
            _ => drop(r),
        }
        ends(&shell);
    }
}
