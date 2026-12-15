use super::{
    guest::{answer, fast, login, record, writes},
    mock::Mock,
};
use squeal_remote::provider::{MachineGone, ReleaseReason, RemoteMachineProvider};
use std::path::Path;

#[test]
fn sleep_forms_and_task_polling() {
    for (kind, sleep, action, form) in [
        ("qemu", "hibernate", "suspend", "todisk=1"),
        ("qemu", "pause", "suspend", "todisk=0"),
        ("qemu", "stop", "stop", ""),
        ("qemu", "shutdown", "shutdown", "timeout=30&forceStop=1"),
        ("lxc", "stop", "stop", ""),
        ("lxc", "shutdown", "shutdown", "timeout=30"),
    ] {
        let p = Mock::new(answer);
        let env = p.env();
        let mut c = p.config();
        c.insert("guestType", kind);
        c.insert("sleep", sleep);
        let mut m = fast().reattach(&record(&p, &env, kind), &c, &env);
        assert!(p.received().is_empty());
        m.sleep().unwrap();
        assert_eq!(writes(&p).len(), 1);
        assert!(writes(&p)[0].contains(&format!("/{kind}/100/status/{action} ")));
        assert_eq!(writes(&p)[0].split_once("\r\n\r\n").unwrap().1, form);
        assert!(p.received().last().unwrap().contains("/tasks/"));
    }
}

#[test]
fn wake_resumes_or_starts_and_refreshes_ssh_only_when_changed() {
    for (kind, status, action) in [
        (
            "qemu",
            r#"{"status":"running","qmpstatus":"paused"}"#,
            "resume",
        ),
        (
            "qemu",
            r#"{"status":"stopped","lock":"suspended"}"#,
            "start",
        ),
        ("lxc", r#"{"status":"stopped"}"#, "start"),
        ("lxc", r#"{"status":"running"}"#, ""),
    ] {
        let p = Mock::new(move |r| {
            if r.contains("/current ") {
                Mock::ok(status)
            } else {
                answer(r)
            }
        });
        let env = login(&p);
        let mut c = p.config();
        c.insert("guestType", kind);
        let mut m = fast().reattach(&record(&p, &env, kind), &c, &env);
        let target = m.wake(None).unwrap().unwrap();
        assert!(target.destination.ends_with("@10.0.0.5"));
        assert_eq!(m.ssh(), &target);
        assert!(m.wake(None).unwrap().is_none());
        if action.is_empty() {
            assert!(writes(&p).is_empty())
        } else {
            assert!(writes(&p)[0].contains(&format!("/status/{action} ")));
        }
    }
}

#[test]
fn proven_absence_is_gone_on_sleep_and_wake_but_release_only_forgets_keys() {
    let p = Mock::new(|r| {
        if r.contains("/pools/") {
            Mock::ok(r#"{"members":[]}"#)
        } else {
            Mock::reply("403 forbidden", "")
        }
    });
    let env = p.env();
    let mut m = fast().reattach(&record(&p, &env, "qemu"), &p.config(), &env);
    assert!(m.wake(None).unwrap_err().is::<MachineGone>());
    assert!(m.sleep().unwrap_err().is::<MachineGone>());
    m.release(ReleaseReason::Idle, None).unwrap();
    let path = m.state().unwrap()["knownHostsPath"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(Path::new(&path).exists());
    m.release(ReleaseReason::Unused, None).unwrap();
    assert!(!Path::new(&path).exists());
    assert!(writes(&p).is_empty());
}
