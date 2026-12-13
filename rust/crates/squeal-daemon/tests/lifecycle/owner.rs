use super::*;
use squeal_daemon::{
    launch::{self, Launch},
    socket::{self, Handler, Request, Server},
};
use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

fn serve(
    owner: &Owner,
    root: PathBuf,
    hook: Hook<Lifecycle>,
    end: Instant,
) -> Result<LifecycleReply, Refusal> {
    let registered = owner
        .open(
            &root,
            Open::Request(&hook),
            Header,
            sides(),
            &mut lifecycle::Offline,
            end,
        )?
        .unwrap();
    Ok(LifecycleReply::Opened(
        registered.opened.consumer.generation().clone(),
    ))
}

// A real desk and writers, no engines. Stall just the first response after SQL.
struct Desk {
    owner: Owner,
    calls: AtomicUsize,
    release: Mutex<mpsc::Receiver<()>>,
}
impl Handler for Desk {
    fn handle(&self, request: Request, end: Instant) -> socket::Reply {
        let Request::HookLifecycle { root, hook } = request else {
            return Err(Refusal::Invalid);
        };
        let result = serve(&self.owner, root, hook, end)?;
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            self.release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }
        Ok(result.encode()?)
    }
}

fn init(scratch: &Scratch, root: &Path) {
    let _guard = ServerGuard::acquire(scratch).unwrap();
    let writers = Writers::open(scratch).unwrap();
    let id = worktree_id_of_real_path(root.to_str().unwrap());
    write(&writers, StoreKind::Main, move |tx| {
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,1,NULL,0,'watch','[]')",
            [&id],
        )?;
        Ok(())
    });
    writers.close().unwrap();
}

pub(super) fn acquire(scratch: &Scratch) -> ServerGuard {
    // A concurrent test's git fork may retain the file only through exec.
    let by = deadline();
    loop {
        match ServerGuard::acquire(scratch) {
            Ok(g) => return g,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < by => {
                thread::sleep(Duration::from_millis(1))
            }
            Err(e) => panic!("{e}"),
        }
    }
}

#[test]
fn offline_resume_precedes_stalled_ensure_and_only_a_real_owner_can_be_joined() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    init(&scratch, &root);
    let (entered, observe) = mpsc::channel();
    let (allow, wait) = mpsc::channel();
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            let receive = move || wait.recv_timeout(Duration::from_secs(5)).unwrap();
            let response = lifecycle::call(
                &scratch,
                &root,
                start("resume"),
                deadline(),
                forget,
                |owner, root, hook, end| {
                    entered.send("offline").unwrap();
                    receive();
                    serve(owner, root, hook, end)
                },
            );
            let joined = launch::ensure(
                &scratch,
                &Launch::new(Path::new("/never-launch")),
                deadline(),
                |scratch, end| {
                    entered.send("ensure").unwrap();
                    receive();
                    socket::ping(scratch, end)
                },
            )
            .unwrap();
            assert!(joined.launched.is_none());
            (joined.incarnation, response)
        });
        assert_eq!(
            observe.recv_timeout(Duration::from_secs(5)).unwrap(),
            "offline"
        );
        assert!(!scratch.socket().unwrap().exists());
        assert_eq!(
            ServerGuard::acquire(&scratch).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let busy = lifecycle::call(
            &scratch,
            &root,
            start("startup"),
            Instant::now() + Duration::from_millis(40),
            forget,
            |_, _, _, _| panic!("second pool"),
        );
        assert!(matches!(busy, Err(e) if e.kind() == io::ErrorKind::TimedOut));
        let competitor = launch::ensure(
            &scratch,
            &Launch::new(Path::new("/never-launch")),
            Instant::now() + Duration::from_millis(40),
            socket::ping,
        );
        assert_eq!(competitor.unwrap_err().kind(), io::ErrorKind::TimedOut);
        allow.send(()).unwrap();
        assert_eq!(
            observe.recv_timeout(Duration::from_secs(5)).unwrap(),
            "ensure"
        );
        let guard = acquire(&scratch);
        let prior = writer::snapshot(&scratch, StoreKind::Main, |tx| {
            let pin = key(&root, "s", "main").resolve(tx)?.unwrap();
            assert_eq!(pin.read(tx, Slot::RegistrationOwed)?.primer(), Some(false));
            assert_eq!(
                pin.read(tx, Slot::Revision)?.stored().unwrap().as_i64(),
                Some(1)
            );
            assert!(lifecycle::lines(tx, &pin, "current")?.code.is_some());
            Ok(pin)
        })
        .unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let (_send, release) = mpsc::channel();
        let desk = Arc::new(Desk {
            owner: Owner::new(&scratch, &writers, forget),
            calls: AtomicUsize::new(0),
            release: Mutex::new(release),
        });
        let server = Server::bind(&scratch, guard.lifetime_file(), desk.clone()).unwrap();
        server.ready();
        allow.send(()).unwrap();
        let (joined, response) = first.join().unwrap();
        assert_eq!(joined, server.incarnation());
        assert!(matches!(response, Ok(Ok(LifecycleReply::Opened(g))) if &g == prior.generation()));
        let repeat = |pin: &Pin| {
            desk.owner.open(
                &root,
                Open::Repeat(pin),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
        };
        let next = repeat(&prior).unwrap().unwrap().opened.consumer;
        assert!(prior != next);
        assert!(matches!(repeat(&prior), Err(Refusal::Conflict)));
        let handed = next.clone();
        write(&writers, StoreKind::Main, move |tx| {
            let owed = handed.read(tx, Slot::RegistrationOwed)?;
            assert_eq!(owed.primer(), Some(false));
            assert!(consumers::apply(tx, &[owed.clear()])?);
            lifecycle::forget_lines(tx, &handed)?;
            forget(tx, &handed)
        });
        assert!(repeat(&next).unwrap().is_none());
        assert!(repeat(&next).unwrap().is_none());
        server.close().unwrap();
        writers.close().unwrap();
    });
}

#[test]
fn live_join_needs_no_engine_and_never_replays_a_lost_reply() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let (send, release) = mpsc::channel();
    let desk = Arc::new(Desk {
        owner: Owner::new(&scratch, &writers, forget),
        calls: AtomicUsize::new(0),
        release: Mutex::new(release),
    });
    let server = Server::bind(&scratch, guard.lifetime_file(), desk.clone()).unwrap();
    let call = |source, by| {
        lifecycle::call(&scratch, &root, start(source), by, forget, |_, _, _, _| {
            panic!("never take over")
        })
    };
    server.ready();
    let lost = call("startup", Instant::now() + Duration::from_secs(1));
    assert!(
        matches!(lost, Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::UnexpectedEof))
    );
    assert_eq!(desk.calls.load(Ordering::SeqCst), 1);
    send.send(()).unwrap();
    let pin = writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let pin = key(&root, "s", "main").resolve(tx)?.unwrap();
        assert_eq!(pin.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        Ok(pin)
    })
    .unwrap();
    assert!(
        matches!(call("compact", deadline()), Ok(Ok(LifecycleReply::Opened(g))) if &g == pin.generation())
    );
    assert_eq!(desk.calls.load(Ordering::SeqCst), 2);
    server.close().unwrap();
    writers.close().unwrap();
}

#[test]
fn neither_unsafe_mode_nor_wrong_greeting_authorizes_a_private_writer() {
    use std::{io::Write, os::unix::net::UnixListener};
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    init(&scratch, &root);
    let _guard = acquire(&scratch);
    let path = scratch.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    let call = || {
        lifecycle::call(
            &scratch,
            &root,
            start("startup"),
            deadline(),
            forget,
            |_, _, _, _| panic!("takeover"),
        )
    };
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(call(), Err(e) if e.kind() == io::ErrorKind::Other));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    thread::scope(|s| {
        let reply = s.spawn(call);
        listener.set_nonblocking(true).unwrap();
        let by = deadline();
        let mut client = loop {
            match listener.accept() {
                Ok((client, _)) => break client,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < by => {
                    thread::sleep(Duration::from_millis(1));
                }
                Err(e) => panic!("{e}"),
            }
        };
        client.write_all(b"\0\0\0\x02[]").unwrap();
        assert!(matches!(reply.join().unwrap(), Err(e) if e.kind() == io::ErrorKind::InvalidData));
    });
    drop(listener);
    fs::remove_file(scratch.socket().unwrap()).unwrap();
}

#[path = "settings.rs"]
mod settings;
