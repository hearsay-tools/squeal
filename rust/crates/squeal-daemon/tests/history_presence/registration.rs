use super::*;
use squeal_daemon::{
    consumers::{Key, Slot},
    context::{self, External},
    hook_registration::{self, Inputs, before_engine},
    lifecycle::{Offline, Owner},
    writer::snapshot,
};
use squeal_hooks::{Harness, Hook, Lifecycle, Origin};
use squeal_keys::volatile::VtPattern;
use squeal_text::daemon::Daemon;

#[test]
fn actual_registration_hands_grace_to_this_consumer_but_cannot_overrule_a_raw_stop() {
    let (_dir, s, root) = fixture();
    let settings = settings(&root);
    let guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let name = root.to_str().unwrap().to_string();
    let id = write(&writers, move |tx| {
        ledger::register(tx, &name, &format!("{name}/.git"), true, 1)
    });
    let key = Key::new(&id, "s", "main").unwrap();
    let owner = Owner::new(&s, &writers, context::forget);
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    };
    let observe = |at| History::private(&s, &root, &guard, at, end()).unwrap();
    let history = observe(10);
    before_engine(&s, &settings, |env| {
        let inputs = Inputs {
            scratch: &s,
            env,
            presence: history.seed().unwrap(),
        };
        hook_registration::handle(&owner, &mut Offline, &root, &hook, 10, Some(inputs), end())
    })
    .unwrap();
    let path = mark(&s, &root, r#"{"at":11,"tree":null,"untilStart":true}"#);
    for now in [11, 10_010, 10_011] {
        let history = observe(now);
        let live = history.after(now, Ensure::Skipped, false).unwrap();
        before_engine(&s, &settings, |env| {
            let ext =
                External::acquire(&s, env, now, None, live, VtPattern::Node24_21, end()).unwrap();
            snapshot(&s, StoreKind::Main, |tx| {
                let pin = key.resolve(tx)?.unwrap();
                assert_eq!(
                    pin.read(tx, Slot::Liveness)?.stored().unwrap()["startingSince"].as_i64(),
                    Some(10)
                );
                let status = ext.status(tx, &pin, None)?;
                assert_eq!(status.raw["daemon"]["stopped"].as_bool(), Some(true));
                let Some(Daemon::Down(header)) = status.header.daemon else {
                    panic!()
                };
                assert_eq!(header.starting_since, (now <= 10_010).then_some(10.));
                assert!(header.start_mark.is_none());
                assert_eq!(header.stopped, now > 10_010);
                Ok(())
            })
            .unwrap();
            Ok(())
        })
        .unwrap();
        history.recheck(now).unwrap();
    }
    fs::remove_file(path).unwrap();
    writers.close().unwrap();
}

#[test]
fn scoped_preflight_refuses_incomplete_evidence_before_changing_a_file() {
    let (_dir, s, root) = fixture();
    let settings = settings(&root);
    {
        let _guard = ServerGuard::acquire(&s).unwrap();
        let writers = Writers::open(&s).unwrap();
        let name = root.to_str().unwrap().to_owned();
        write(&writers, move |tx| {
            ledger::register(tx, &name, &format!("{name}/.git"), true, 1)?;
            tx.execute("UPDATE worktrees SET daemon_started_at=2", [])
        });
        writers.close().unwrap();
    }
    let path = mark(&s, &root, r#"{"at":5,"tree":"old"}"#);
    let git = squeal_daemon::hook_presence::Git {
        scratch: &s,
        settings: &settings,
    };
    let result = git.preflight(10, end(), |_| panic!());
    let held = fs::read_to_string(&path).ok();
    if held.is_some() {
        fs::remove_file(path).unwrap();
    }
    assert!(result.is_err());
    assert_eq!(held.as_deref(), Some(r#"{"at":5,"tree":"old"}"#));
}

#[test]
fn wrong_guard_and_stalled_socket_cannot_authorize_history() {
    use std::os::unix::net::UnixListener;
    let (_dir, s, root) = fixture();
    let (_other_dir, other, _) = fixture();
    let foreign = ServerGuard::acquire(&other).unwrap();
    assert!(History::private(&s, &root, &foreign, 11, end()).is_err());
    let guard = ServerGuard::acquire(&s).unwrap();
    let history = History::private(&s, &root, &guard, 11, end()).unwrap();
    let path = s.socket().unwrap();
    let stalled = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(history.after(12, Ensure::Unavailable, true).is_err());
    drop(stalled);
    fs::remove_file(path).unwrap();
}

#[test]
fn legacy_metadata_and_stale_worktree_socket_allow_private_and_peer_history() {
    let (_dir, s, root) = fixture();
    let guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let name = root.to_str().unwrap().to_owned();
    write(&writers, move |tx| {
        let id = ledger::register(tx, &name, &format!("{name}/.git"), true, 1)?;
        tx.execute(
            "UPDATE worktrees SET daemon_socket=?,daemon_version='0.1.812',daemon_started_at=2,
             daemon_heartbeat_at=4,daemon_heartbeat_interval_ms=3",
            [format!("/tmp/squeal-1001/squeal-{id}.sock")],
        )?;
        for prefix in [
            "daemon-exit:",
            "daemon-rest:",
            "daemon-handoff:",
            "daemon-handoff-short:",
            "feed-delivered:",
            "notes.",
        ] {
            tx.execute(
                "INSERT INTO meta(key,value) VALUES (?, '{}')",
                [format!("{prefix}{id}")],
            )?;
        }
        Ok(())
    });
    let observe = |at| History::private(&s, &root, &guard, at, end());
    let peer = |_: &Scratch, _: &Path| Ok(());
    for history in [
        observe(11).unwrap(),
        History::peer(&s, &root, &peer, 11, end()).unwrap(),
    ] {
        assert_eq!(history.decision(), Decision::Open);
        history.seed().unwrap();
    }
    let fresh = observe(10).unwrap();
    assert_eq!(fresh.decision(), Decision::Fresh);
    assert_eq!(
        fresh.seed().err().unwrap().kind(),
        io::ErrorKind::WouldBlock
    );
    assert!(observe(3).is_err());
    for change in [
        "daemon_socket=''",
        "daemon_socket='a'||char(0)||'b'",
        "common_dir='/wrong'",
        "root='/wrong'",
    ] {
        let name = root.to_str().unwrap().to_owned();
        write(&writers, move |tx| {
            tx.execute(
                "UPDATE worktrees SET common_dir=?, daemon_socket='/legacy'",
                [format!("{name}/.git")],
            )?;
            tx.execute(&format!("UPDATE worktrees SET {change}"), [])
        });
        assert!(observe(11).is_err(), "{change}");
    }
    writers.close().unwrap();
}
