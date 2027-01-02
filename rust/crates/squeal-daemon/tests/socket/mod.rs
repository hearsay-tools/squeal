#[path = "../socket_owner/fixture.rs"]
mod fixture;

use fixture::{Stub, fixture, initialized, soon};
use squeal_daemon::{VERSION, scratch::Scratch, socket::*};
use squeal_json::object;
use squeal_store::repos::TestFileRef;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

struct Service(mpsc::SyncSender<()>, std::sync::Mutex<mpsc::Receiver<()>>);
impl Handler for Service {
    fn handle(&self, request: Request, deadline: Instant) -> Reply {
        match request {
            Request::Register { settings, replace } => {
                assert!(replace == Some("ab".repeat(16)) && settings == settings_for("/primary/."));
                self.0.send(()).unwrap();
                self.1
                    .lock()
                    .unwrap()
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap();
                Ok(object! {"registered"=>true})
            }
            Request::Status { root, files, .. } | Request::Refresh { root, files, .. } => {
                let mut status = object! {"revision"=>7,"root"=>root.to_str().unwrap()};
                if files {
                    status = object! {"summary"=>status,"files"=>vec!["test.js"]};
                }
                Ok(status)
            }
            Request::Look {
                root, names, waits, ..
            } => Ok(object! {"root"=>root.to_str().unwrap(),"names"=>names,"waits"=>waits}),
            Request::Last {
                root,
                registration,
                names,
            } => {
                assert_eq!(registration, "cd".repeat(16));
                Ok(object! {"last"=>root.to_str().unwrap(),"names"=>names})
            }
            Request::Run {
                root,
                files,
                registration,
                promote_ms,
            } => {
                assert_eq!(files, vec![TestFileRef::new("", "test.js")]);
                assert_eq!(root, PathBuf::from("/peer"));
                assert_eq!(promote_ms, 3000);
                assert_eq!(registration, "cd".repeat(16));
                Ok(object! {"queued"=>1})
            }
            Request::Explicit {
                root,
                registration,
                action,
            } => {
                assert_eq!(root, PathBuf::from("/peer"));
                assert_eq!(registration, "cd".repeat(16));
                let (files, forced) = match action {
                    Explicit::Force(files) => (files, 1),
                    Explicit::Again(files) => (files, 0),
                    _ => panic!("expected files"),
                };
                assert_eq!(files, vec![TestFileRef::new("app", "test.js")]);
                Ok(object! {"forced"=>forced})
            }
            Request::Unregister { .. } => Err(Refusal::NotRegistered),
            Request::Locate(_) => Ok(object! {"located"=>true}),
            Request::Differs(_) => Ok(object! {"differs"=>"KEY"}),
            Request::Resume { .. } => Err(Refusal::Full),
            Request::Stats => Ok(object! {"writer"=>object!{"commits"=>5}}),
            Request::Hook { .. }
            | Request::Remote { .. }
            | Request::Checkpoint { .. }
            | Request::HookLifecycle { .. }
            | Request::HookOpen { .. }
            | Request::Native { .. }
            | Request::Intend { .. }
            | Request::Bind { .. }
            | Request::HistoryHook { .. }
            | Request::PinnedOpen { .. }
            | Request::Abandon => Err(Refusal::Unavailable),
            Request::Shutdown => Ok(object! {}),
        }
    }
}

fn settings_for(root: &str) -> Settings {
    Settings {
        root: root.into(),
        home: "/example".into(),
        git: "/bin/git".into(),
        node: "/bin/node".into(),
        bundle: "/test/bundle.cjs".into(),
        env: [
            ("PATH".into(), "/test".into()),
            ("KEY".into(), "private\nvalue".into()),
        ]
        .into(),
    }
}

#[test]
fn settings_compare_literal_session_inputs() {
    let original = settings_for("/tmp");
    assert!(original == original.clone());
    let paths: [fn(&mut Settings) -> &mut PathBuf; 5] = [
        |s: &mut Settings| &mut s.root,
        |s: &mut Settings| &mut s.home,
        |s: &mut Settings| &mut s.git,
        |s: &mut Settings| &mut s.node,
        |s: &mut Settings| &mut s.bundle,
    ];
    for path in paths {
        let mut changed = original.clone();
        path(&mut changed).push(".");
        assert!(original != changed);
    }
    let mut changed = original.clone();
    changed.env.insert("PATH".into(), "/test/.".into());
    assert!(original != changed);
}

#[test]
fn a_blocked_registration_does_not_hold_other_calls_or_ping() {
    let (_tmp, scratch, lock) = fixture();
    let (tx, started) = mpsc::sync_channel(1);
    let (release, rx) = mpsc::sync_channel(1);
    let server = Server::bind(&scratch, &lock, Arc::new(Service(tx, rx.into()))).unwrap();
    let pong = ping(&scratch, soon()).unwrap();
    let ask = |request| call(&scratch, &pong, &request, soon()).unwrap();
    assert_eq!(ask(Request::Stats), Err(Refusal::Unavailable));
    server.ready();
    thread::scope(|s| {
        let pending = s.spawn(|| {
            call(
                &scratch,
                &pong,
                &Request::Register {
                    settings: settings_for("/primary/."),
                    replace: Some("ab".repeat(16)),
                },
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap()
        });
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
        assert_eq!(
            ask(Request::Status {
                registration: "cd".repeat(16),
                root: "/primary".into(),
                files: false
            })
            .unwrap(),
            object! {"revision"=>7,"root"=>"/primary"}
        );
        assert_eq!(
            ask(Request::Refresh {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                files: true,
                rest: false
            })
            .unwrap()["files"][0],
            "test.js"
        );
        let names = vec!["a/x.test.js".to_owned(), "y.test.js".to_owned()];
        for waits in [false, true] {
            let look = Request::Look {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                names: names.clone(),
                waits,
            };
            let told = object! {"root"=>"/peer","names"=>names.clone(),"waits"=>waits};
            assert_eq!(ask(look).unwrap(), told);
        }
        let last = Request::Last {
            registration: "cd".repeat(16),
            root: "/peer".into(),
            names: names.clone(),
        };
        let told = object! {"last"=>"/peer","names"=>names};
        assert_eq!(ask(last).unwrap(), told);
        assert_eq!(
            ask(Request::Explicit {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                action: Explicit::Force(vec![TestFileRef::new("app", "test.js")]),
            })
            .unwrap()["forced"],
            1
        );
        assert_eq!(
            ask(Request::Explicit {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                action: Explicit::Again(vec![TestFileRef::new("app", "test.js")]),
            })
            .unwrap()["forced"],
            0
        );
        assert_eq!(
            ask(Request::Run {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                files: vec![TestFileRef::new("", "test.js")],
                promote_ms: 3000
            })
            .unwrap()["queued"],
            1
        );
        assert_eq!(ask(Request::Stats).unwrap()["writer"]["commits"], 5);
        assert_eq!(
            ask(Request::Differs(settings_for("/peer"))).unwrap()["differs"],
            "KEY"
        );
        assert_eq!(
            ask(Request::Locate("/peer".into())).unwrap()["located"],
            squeal_json::Value::Bool(true)
        );
        assert_eq!(
            ask(Request::Resume {
                settings: settings_for("/peer")
            }),
            Err(Refusal::Full)
        );
        assert_eq!(
            ask(Request::Unregister {
                registration: "cd".repeat(16),
                root: "/other".into()
            }),
            Err(Refusal::NotRegistered)
        );
        release.send(()).unwrap();
        assert_eq!(
            pending.join().unwrap().unwrap()["registered"],
            squeal_json::Value::Bool(true)
        );
    });
    ask(Request::Shutdown).unwrap();
    assert_eq!(
        ping(&scratch, soon()).unwrap().lifecycle,
        Lifecycle::Stopping
    );
    assert_eq!(ask(Request::Stats), Err(Refusal::Unavailable));
    server.close().unwrap();
}

mod continuation;
mod hooks;
mod native;
mod open;
mod places;
mod pressure;
mod protocol;
