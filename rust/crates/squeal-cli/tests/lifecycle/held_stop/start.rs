//! The daemon can already show a registration while its caller still waits
//! for the Register reply. No `served` entry can exist yet.
use super::{super::leaving::REGISTER, *};

fn launch_start(r: &Repo) -> Child {
    r.cli()
        .arg("start")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn spare_replacement(r: &Repo, owner: &Owner, mut stop: Child) {
    let end = Instant::now() + Duration::from_secs(3);
    let mut retired = false;
    while stop.try_wait().unwrap().is_none() && Instant::now() < end {
        if let Ok((stream, _)) = owner.listener.as_ref().unwrap().accept() {
            stream.set_nonblocking(false).unwrap();
            owner.serve(stream, |tag| {
                if tag == 6 {
                    retired = true;
                    return Some("true,{\"failed\":true}".into());
                }
                assert_eq!(tag, STATS);
                Some(format!("true,{}", active(r, owner, "2")))
            });
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    let out = finish(stop);
    assert!(!retired, "unregistered the replacement: {out:?}");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("started again"));
    assert!(!r.mark().exists());
}

#[test]
fn a_start_is_protected_before_register_returns_even_if_killed() {
    for kill in [false, true] {
        let r = Repo::new();
        let (mut old, stop, mut retirement) = pending(&r, true);
        old.leaves();
        let mut next = Owner::bound(&r, 'b');
        let mut start = launch_start(&r);
        next.answers(STATS, &next.inventory());
        let (mut register, tag) = next.asked();
        assert_eq!(tag, REGISTER);
        if kill {
            start.kill().unwrap();
            start.wait().unwrap();
        }
        send(
            &mut retirement,
            &format!(r#"[1,"{}",true,{{}}]"#, old.token),
        );
        spare_replacement(&r, &next, stop);
        if !kill {
            send(
                &mut register,
                &format!(
                    r#"[1,"{}",true,{{"registration":"{}"}}]"#,
                    next.token,
                    "2".repeat(32)
                ),
            );
            let row = active(&r, &next, "2");
            next.answers(STATS, &row);
            next.answers(2, "{}");
            next.answers(STATS, &row);
        }
        next.leaves();
        let out = finish(start);
        assert_eq!(out.status.success(), !kill, "{out:?}");
    }
}

#[test]
fn a_missing_or_invalid_permit_cannot_authorize_unregister() {
    for bytes in [None, Some(""), Some("?"), Some("11")] {
        let r = Repo::new();
        let (mut old, stop, mut retirement) = pending(&r, true);
        old.leaves();
        let mut next = Owner::bound(&r, 'b');
        let permit = r.mark().with_extension("retry");
        match bytes {
            None => {
                let _ = fs::remove_file(permit);
            }
            Some(text) => fs::write(permit, text).unwrap(),
        }
        send(
            &mut retirement,
            &format!(r#"[1,"{}",true,{{}}]"#, old.token),
        );
        spare_replacement(&r, &next, stop);
        next.leaves();
    }
}

#[test]
fn a_hook_does_not_wait_for_the_retry_lock() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    fs::remove_file(r.mark()).unwrap();
    let permit = fs::File::open(r.mark().with_extension("retry")).unwrap();
    permit.try_lock().unwrap();
    r.hook("SessionStart");
    assert!(!absent(&r, false));
}

/// 032-1191 review: a replacement registered by an explicit start was
/// mistaken for a hook between Register and Status. Race both CLI orders.
#[test]
#[ignore = "60 real process pairs"]
fn an_overlapping_explicit_start_is_not_retired_as_a_hook() {
    let r = Repo::new();
    for first in [false, true] {
        for i in 0..30 {
            r.run(&["start"], 0);
            r.hook("SessionStart");
            let delay = Duration::from_millis(i * 5);
            let (start, stop) = if first {
                let start = launch_start(&r);
                thread::sleep(delay);
                (start, launch_stop(&r, true))
            } else {
                let stop = launch_stop(&r, true);
                thread::sleep(delay);
                (launch_start(&r), stop)
            };
            let started = finish(start);
            let stopped = finish(stop);
            assert!(
                started.status.success(),
                "start first: {first}, {delay:?}: {started:?} {stopped:?}"
            );
            if !stopped.status.success() {
                assert_eq!(stopped.status.code(), Some(1), "{stopped:?}");
                assert!(!r.mark().exists(), "{stopped:?}");
            }
        }
    }
}
