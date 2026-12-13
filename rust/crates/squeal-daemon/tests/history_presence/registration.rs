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
fn wrong_guard_timeout_and_unsupported_facts_cannot_authorize_history() {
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
    let writers = Writers::open(&s).unwrap();
    let id = worktree_id(root.to_str().unwrap());
    write(&writers, move |tx| {
        tx.execute(
            "INSERT INTO meta(key,value) VALUES (?, '{}')",
            [format!("daemon-rest:{id}")],
        )
    });
    assert!(History::private(&s, &root, &guard, 12, end()).is_err());
    writers.close().unwrap();
}
