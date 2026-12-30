//! 032-1191: the stop's protection must span retirement, not begin after it.
mod start;
use super::{
    busy_store::{Writing, owner},
    leaving::{Owner, STATS, send},
    overlap::{active, stop_meets},
    *,
};
use squeal_daemon::launch::{self, Registration, Target};
use std::{os::unix::net::UnixStream, process::Child, thread};

fn launch_stop(r: &Repo, hold: bool) -> Child {
    let mut stop = r.cli();
    stop.arg("stop");
    if hold {
        stop.arg("--until-start");
    }
    stop.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}
fn finish(mut stop: Child) -> Output {
    let end = Instant::now() + Duration::from_secs(5);
    while stop.try_wait().unwrap().is_none() {
        if Instant::now() >= end {
            stop.kill().unwrap();
            panic!("stop still waiting: {:?}", stop.wait_with_output().unwrap());
        }
        thread::sleep(Duration::from_millis(10));
    }
    stop.wait_with_output().unwrap()
}
fn absent(r: &Repo, sibling: bool) -> bool {
    let Some(server) = owner(r) else {
        return !sibling;
    };
    let Ok(Ok(stats)) = socket::call(
        &r.layout().unwrap(),
        &server,
        &Request::Stats,
        Instant::now() + Duration::from_secs(1),
    ) else {
        return false;
    };
    matches!(
        launch::target_state(&stats, &server.incarnation, &r.id),
        Ok(Target::Settled(Registration::Absent))
    ) && (!sibling || stats["roots"].as_array().unwrap().len() == 1)
}
fn siblings(r: &Repo) {
    r.git(&["add", "."]);
    r.git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "init",
    ]);
    r.git(&["worktree", "add", "--detach", "-q", "../sibling", "HEAD"]);
    r.run(&["start", "../sibling"], 0);
}
fn sibling_registration(r: &Repo) -> String {
    let id = squeal_store::layout::worktree_id_for(&r.root.with_file_name("sibling")).unwrap();
    let server = owner(r).unwrap();
    let end = Instant::now() + Duration::from_secs(2);
    let stats = socket::call(&r.layout().unwrap(), &server, &Request::Stats, end)
        .unwrap()
        .unwrap();
    launch::registration(&stats, &server.incarnation, &id)
        .unwrap()
        .unwrap()
}
fn during(sibling: bool) {
    let r = Repo::new();
    if sibling {
        siblings(&r);
    }
    r.run(&["start"], 0);
    let registration = sibling.then(|| sibling_registration(&r));
    r.hook("SessionStart");
    // Keep the durable mark out of reach while real hooks meet the gap.
    let lock = Writing::to(&r, &format!("locks/{}.sqlite.stopped.lock", r.id));
    let mut stop = launch_stop(&r, true);
    let end = Instant::now() + Duration::from_secs(5);
    while !absent(&r, sibling) {
        assert!(Instant::now() < end, "not retired");
        thread::sleep(Duration::from_millis(10));
    }
    let began = Instant::now();
    thread::scope(|s| {
        for (i, (session, event)) in [
            ("s", "PostToolUse"),
            ("next", "SessionStart"),
            ("s", "PostToolUse"),
        ]
        .into_iter()
        .enumerate()
        {
            thread::sleep(
                (began + Duration::from_millis(i as u64 * 200))
                    .saturating_duration_since(Instant::now()),
            );
            let r = &r;
            s.spawn(move || r.hook_of(session, event));
        }
        thread::sleep(Duration::from_millis(200));
        assert!(stop.try_wait().unwrap().is_none());
        drop(lock);
    });
    let out = finish(stop);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("stays stopped until"));
    assert!(absent(&r, sibling));
    r.hook("PostToolUse");
    assert!(absent(&r, sibling));
    assert_eq!(registration, sibling.then(|| sibling_registration(&r)));
    r.run(&["start"], 0);
    assert!(!absent(&r, sibling));
}
#[test]
fn hooks_during_the_last_stop() {
    during(false);
}
#[test]
fn hooks_during_a_stop_with_a_sibling() {
    during(true);
}

/// Pin a real CLI between sending and receiving Unregister, with an owner
/// that can keep serving other worktrees while this one's engine is gone.
fn pending(r: &Repo, hold: bool) -> (Owner, Child, UnixStream) {
    let o = Owner::new(r);
    fs::remove_file(r.mark()).unwrap();
    let stop = launch_stop(r, hold);
    o.answers(STATS, &active(r, &o, "1"));
    let (stream, tag) = o.asked();
    assert_eq!(tag, 6);
    (o, stop, stream)
}
#[test]
fn killing_the_stop_releases_only_its_temporary_hold() {
    let r = Repo::new();
    let (mut o, mut stop, _stream) = pending(&r, true);
    o.leaves();
    r.hook("SessionStart");
    let held = absent(&r, false);
    stop.kill().unwrap();
    stop.wait().unwrap();
    assert!(held, "a hook registered the root while stop waited");
    assert!(!r.mark().exists());
    r.hook("PostToolUse");
    assert!(!absent(&r, false));
}
#[test]
fn slow_retirement_says_what_it_waits_for() {
    let r = Repo::new();
    let (mut o, stop, mut stream) = pending(&r, true);
    thread::sleep(Duration::from_millis(1500));
    o.leaves();
    send(&mut stream, &format!(r#"[1,"{}",true,{{}}]"#, o.token));
    let out = finish(stop);
    assert!(out.status.success(), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("waiting") && err.contains("worktree"),
        "{out:?}"
    );
}
#[test]
fn a_plain_stop_reports_a_new_registration_on_the_same_clone() {
    let r = Repo::new();
    let (mut o, mut stop, mut stream) = pending(&r, false);
    send(&mut stream, &format!(r#"[1,"{}",true,{{}}]"#, o.token));
    let end = Instant::now() + Duration::from_secs(3);
    while stop.try_wait().unwrap().is_none() && Instant::now() < end {
        if let Ok((stream, _)) = o.listener.as_ref().unwrap().accept() {
            stream.set_nonblocking(false).unwrap();
            o.serve(stream, |tag| {
                assert_eq!(tag, STATS);
                Some(format!("true,{}", active(&r, &o, "2")))
            });
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    o.leaves();
    let out = finish(stop);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        err.contains("started again") && err.contains("--until-start"),
        "{out:?}"
    );
    assert!(!r.mark().exists());
}

#[test]
fn a_history_only_sibling_is_not_a_reason_to_wait_for_clone_exit() {
    let r = Repo::new();
    siblings(&r);
    r.run(&["stop", "--until-start"], 0);
    r.hook("SessionStart");
    assert!(absent(&r, true));
    let child = r
        .cli()
        .args(["stop", "--until-start", "../sibling"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let out = finish(child);
    assert!(out.status.success(), "{out:?}");
    assert!(absent(&r, false));
    assert!(r.mark().exists());
}

#[test]
fn a_failed_stop_preserves_the_prior_mark() {
    let r = Repo::new();
    let (mut o, stop, mut stream) = pending(&r, true);
    let prior = r#"{"at":7,"tree":"old"}"#;
    fs::write(r.mark(), prior).unwrap();
    o.leaves();
    send(
        &mut stream,
        &format!(r#"[1,"{}",true,{{"failed":true}}]"#, o.token),
    );
    let out = finish(stop);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(fs::read_to_string(r.mark()).unwrap(), prior);
    fs::remove_file(r.mark()).unwrap();
    r.hook("SessionStart");
    assert!(!absent(&r, false));
}

/// If an already admitted hook beat the hold and that retirement also
/// fails, the old mark survives. A third registration gets no Unregister.
#[test]
fn a_held_stop_gets_only_one_more_retirement() {
    for failed in [false, true] {
        let r = Repo::new();
        let prior = r#"{"at":7,"tree":"old"}"#;
        let mut next = None;
        let (out, took) = stop_meets(&r, &["stop", "--until-start"], |lock| {
            fs::write(r.mark(), prior).unwrap();
            let mut owner = Owner::bound(&r, 'b');
            let row = active(&r, &owner, "2");
            let third = active(&r, &owner, "3");
            next = Some(thread::spawn(move || {
                owner.answers(STATS, &row);
                let (mut stream, tag) = owner.asked();
                assert_eq!(tag, 6);
                send(
                    &mut stream,
                    &format!(r#"[1,"{}",true,{{"failed":{failed}}}]"#, owner.token),
                );
                if !failed {
                    owner.answers(STATS, &third);
                    owner.answers(STATS, &third);
                }
                owner.leaves();
                drop(lock);
            }));
        });
        next.unwrap().join().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(
            out.stdout.is_empty()
                && err.contains("started again")
                && err.contains("end the session")
                && !err.contains("--until-start"),
            "{out:?}"
        );
        assert!(took < Duration::from_secs(5));
        assert_eq!(fs::read_to_string(r.mark()).unwrap(), prior);
    }
}
