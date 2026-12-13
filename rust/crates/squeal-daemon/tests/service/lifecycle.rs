use super::*;
use squeal_daemon::{
    consumers::{Key, Pin},
    context,
    lifecycle::{OpenPrior, OpenTarget},
    socket::{self, Refusal, Request, Settings},
    waiter_lock::{self, State},
    writer,
};
use squeal_hooks::{
    Action, Event, Generation, Harness, Hook, Lifecycle, LifecycleReply, Origin, Prepare,
};
use squeal_json::Value;
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn by() -> Instant {
    Instant::now() + Duration::from_secs(8)
}
fn call(d: &Daemon, request: Request) -> socket::Reply {
    let owner = socket::ping(&d.scratch, by()).unwrap();
    assert_eq!(owner.incarnation, d.server);
    socket::call(&d.scratch, &owner, &request, by()).unwrap()
}
fn settings(root: &Path) -> Settings {
    Settings {
        root: root.into(),
        home: "/tmp".into(),
        git: "/usr/bin/git".into(),
        node: "/usr/bin/true".into(),
        bundle: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        env: [
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
        ]
        .into(),
    }
}
fn start(agent: &str, source: &str) -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: agent.into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some(source.into()),
            },
        },
    }
}
fn key(root: &Path, agent: &str) -> Key {
    Key::new(
        &worktree_id_of_real_path(root.to_str().unwrap()),
        "s",
        agent,
    )
    .unwrap()
}
fn lookup(d: &Daemon, root: &Path, agent: &str) -> Option<Pin> {
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        key(root, agent).resolve(tx)
    })
    .unwrap()
}
fn check(
    scratch: &squeal_daemon::scratch::Scratch,
    settings: &Settings,
    hook: &Hook<Lifecycle>,
    engine: Option<&str>,
) -> Box<socket::OpenCheck> {
    let target = engine.map_or(OpenTarget::Inactive { history: None }, OpenTarget::Engine);
    socket::OpenCheck::new(target, OpenPrior::observe(scratch, settings, hook).unwrap())
}

fn open(d: &Daemon, root: &Path, hook: Hook<Lifecycle>) -> Generation {
    let stats = call(d, Request::Stats).unwrap();
    let worktree = worktree_id_of_real_path(root.to_str().unwrap());
    let engine = stats["roots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["worktree"] == worktree.as_str())
        .map(|r| r["registration"].as_str().unwrap());
    let settings = settings(root);
    let check = check(&d.scratch, &settings, &hook, engine);
    let v = call(
        d,
        Request::HookOpen {
            settings,
            hook,
            check,
        },
    )
    .unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&v).unwrap() else {
        panic!("no generation");
    };
    g
}
fn register(d: &Daemon, root: &Path) -> String {
    call(
        d,
        Request::Register {
            settings: settings(root),
            replace: None,
        },
    )
    .unwrap()["registration"]
        .as_str()
        .unwrap()
        .into()
}
#[test]
fn pre_engine_start_compact_sweep_and_end_including_a_retired_linked_root() {
    let tmp = repo();
    let r = tmp.path().join("repo").canonicalize().unwrap();
    git(&r, &["worktree", "add", "-q", "--detach", "../peer"]);
    let other = r.parent().unwrap().join("peer");
    let d = Daemon::init(&r);
    let plain = |root: &Path, hook| {
        call(
            &d,
            Request::HookLifecycle {
                root: root.into(),
                hook,
            },
        )
    };
    assert_eq!(
        plain(&r, start("main", "startup")),
        Err(Refusal::NotRegistered)
    );
    let first = open(&d, &r, start("main", "startup"));
    seed::assert_first_grace(&d, &r, &first);
    assert!(d.call("stats", &[])["roots"].as_array().unwrap().is_empty());
    let id = register(&d, &r);
    let peer = register(&d, &other);
    let mut bad = settings(&r);
    bad.home = "/tmp/.".into();
    assert_eq!(
        call(
            &d,
            Request::HookOpen {
                check: check(&d.scratch, &bad, &start("main", "resume"), Some(&id)),
                settings: bad,
                hook: start("main", "resume")
            }
        ),
        Err(Refusal::Conflict)
    );
    let child = open(&d, &other, start("child", "startup"));
    let lock = key(&other, "child");
    drop(waiter_lock::acquire(&d.scratch, &lock).unwrap().unwrap());
    let v = plain(&r, start("main", "compact")).unwrap();
    assert!(LifecycleReply::decode(&v).unwrap() == LifecycleReply::Kept(first.clone()));
    assert!(lookup(&d, &other, "child").unwrap().generation() == &child);
    let resumed = open(&d, &r, start("main", "resume"));
    assert!(resumed != first && lookup(&d, &other, "child").is_none());
    assert_eq!(waiter_lock::state(&d.scratch, &lock).unwrap(), State::Free);
    plain(&other, start("child", "startup")).unwrap();
    call(
        &d,
        Request::Unregister {
            root: other.clone(),
            registration: peer.clone(),
        },
    )
    .unwrap();
    let end = |g, harness| {
        plain(
            &r,
            Hook {
                action: Lifecycle::EndSession {
                    generation: Some(g),
                },
                harness,
                ..start("main", "startup")
            },
        )
    };
    assert_eq!(end(first, Harness::ClaudeCode), Err(Refusal::Conflict));
    assert_eq!(end(resumed.clone(), Harness::Codex), Err(Refusal::Conflict));
    assert!(lookup(&d, &other, "child").is_some());
    let ended = end(resumed, Harness::ClaudeCode).unwrap();
    assert!(LifecycleReply::decode(&ended).unwrap() == LifecycleReply::Ended(1));
    assert!(lookup(&d, &other, "child").is_none() && lookup(&d, &r, "main").is_none());
    assert_eq!(
        waiter_lock::state(&d.scratch, &lock).unwrap(),
        State::Absent
    );
    assert_eq!(
        d.call("stats", &[])["roots"][0]["registration"],
        id.as_str()
    );
    let request = Request::Hook {
        root: other,
        registration: peer,
        hook: Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: "child".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: Some(child),
                started_ms: 1,
                process: None,
                command: "sq".into(),
                skill: None,
                event: Event::SubagentStop {
                    active: false,
                    fork: false,
                },
            })),
        },
    };
    assert_eq!(call(&d, request), Err(Refusal::NotRegistered));
    d.shutdown();
}

#[test]
fn crash_after_lost_open_preserves_the_debt_not_the_server_pin() {
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
        time::{SystemTime, UNIX_EPOCH},
    };
    let tmp = repo();
    let r = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&r);
    register(&d, &r);
    let pin = socket::ping(&d.scratch, by()).unwrap();
    let mut stream = UnixStream::connect(d.scratch.socket().unwrap()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let mut len = [0; 4];
    stream.read_exact(&mut len).unwrap();
    let mut greeting = vec![0; u32::from_be_bytes(len) as usize];
    stream.read_exact(&mut greeting).unwrap();
    let hello = squeal_json::parse(std::str::from_utf8(&greeting).unwrap()).unwrap();
    assert_eq!(hello[3], pin.incarnation.as_str());
    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
        + 8_000;
    let args = squeal_json::array![
        r.to_str().unwrap(),
        start("main", "resume").encode().unwrap()
    ];
    let packet: Value = squeal_json::array![
        1,
        &pin.version,
        &pin.clone_id,
        &pin.incarnation,
        expires,
        args
    ];
    let bytes = squeal_json::to_string(&packet);
    stream
        .write_all(&((bytes.len() + 1) as u32).to_be_bytes())
        .unwrap();
    stream.write_all(&[10]).unwrap();
    stream.write_all(bytes.as_bytes()).unwrap();
    drop(stream);
    wait(|| {
        lookup(&d, &r, "main").is_some()
            && d.call("stats", &[])["writers"]["main"]["active"].as_bool() == Some(false)
    });
    let old = lookup(&d, &r, "main").unwrap();
    wait(|| {
        writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
            squeal_daemon::lifecycle::lines(tx, &old, "sq")
        })
        .is_ok()
    });
    drop(d);
    let next = Daemon::start(&r);
    let stale = Request::HookLifecycle {
        root: r.clone(),
        hook: Hook {
            action: Lifecycle::EndSession { generation: None },
            ..start("main", "resume")
        },
    };
    assert!(socket::call(&next.scratch, &pin, &stale, by()).is_err());
    let value = call(
        &next,
        Request::HookOpen {
            check: check(
                &next.scratch,
                &settings(&r),
                &start("main", "compact"),
                None,
            ),
            settings: settings(&r),
            hook: start("main", "compact"),
        },
    )
    .unwrap();
    assert!(
        LifecycleReply::decode(&value).unwrap() == LifecycleReply::Kept(old.generation().clone())
    );
    writer::snapshot(&next.scratch, StoreKind::Main, |tx| {
        assert!(!context::owed(tx, &old)?.unwrap().primer);
        Ok(())
    })
    .unwrap();
    next.shutdown();
}

#[path = "native.rs"]
mod native;

#[path = "lifecycle_seed_peer.rs"]
mod seed;
