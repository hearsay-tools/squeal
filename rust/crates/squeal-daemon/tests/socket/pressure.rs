use super::protocol::{raw, request};
use super::*;
use squeal_json::array;
use std::io::Write;

struct Heavy;
impl Handler for Heavy {
    fn handle(&self, req: Request, _: Instant) -> Reply {
        match req {
            Request::Status { files: true, .. } => Ok(object! {"files"=>"x".repeat(1024*1024)}),
            Request::Status { files: false, .. } => Ok(object! {"ready"=>true}),
            Request::Stats => Ok(object! {"stats"=>"s".repeat(2*1024*1024)}),
            _ => Err(Refusal::Invalid),
        }
    }
}

#[test]
fn silent_and_partial_senders_and_stalled_readers_do_not_starve_ping_or_status() {
    let (_tmp, scratch, lock) = fixture();
    let server = Server::bind(&scratch, &lock, Arc::new(Heavy)).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    assert_eq!(
        call(&scratch, &owner, &Request::Stats, soon()).unwrap(),
        Err(Refusal::TooLarge)
    );
    let mut slow = Vec::new();
    for _ in 0..80 {
        let mut s = raw(&scratch);
        s.write_all(&[0, 4, 0, 0, 1]).unwrap();
        slow.push(s);
    }
    for _ in 0..4 {
        let mut s = raw(&scratch);
        s.write_all(&request(
            3,
            VERSION,
            scratch.clone_id(),
            server.incarnation(),
            10000,
            array!["/main", "cd".repeat(16)],
        ))
        .unwrap();
        slow.push(s);
    }
    assert_eq!(ping(&scratch, soon()).unwrap(), owner);
    assert_eq!(
        call(
            &scratch,
            &owner,
            &Request::Status {
                registration: "cd".repeat(16),
                root: "/main".into(),
                files: false
            },
            soon()
        )
        .unwrap(),
        Ok(object! {"ready"=>true})
    );
    let start = Instant::now();
    server.close().unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn invalid_or_oversized_settings_and_expired_calls_fail_before_lookup() {
    let (_tmp, scratch, _lock) = fixture();
    let owner = Pong {
        version: VERSION.into(),
        clone_id: scratch.clone_id().into(),
        incarnation: "ff".repeat(16),
        lifecycle: Lifecycle::Ready,
    };
    let register = |settings| {
        call(
            &scratch,
            &owner,
            &Request::Register {
                settings,
                replace: None,
            },
            soon(),
        )
        .unwrap_err()
    };
    let mut huge = settings_for("/primary");
    huge.env.insert("X".into(), "x".repeat(256 * 1024).into());
    assert_eq!(register(huge).kind(), std::io::ErrorKind::InvalidInput);
    let mut invalid = settings_for("/primary");
    invalid.env.insert("A=B".into(), "secret".into());
    assert_eq!(register(invalid).kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(
        call(&scratch, &owner, &Request::Stats, Instant::now())
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::TimedOut
    );
}

#[test]
fn saturated_refreshes_fail_fast_without_taking_the_status_or_shutdown_lanes() {
    use std::sync::{Condvar, Mutex};
    struct Blocked {
        started: mpsc::SyncSender<()>,
        stop: Mutex<bool>,
        wake: Condvar,
    }
    impl Handler for Blocked {
        fn handle(&self, req: Request, end: Instant) -> Reply {
            match req {
                Request::Refresh { .. } => {
                    self.started.try_send(()).unwrap();
                    let (stop, _) = self
                        .wake
                        .wait_timeout_while(
                            self.stop.lock().unwrap(),
                            end.saturating_duration_since(Instant::now()),
                            |stop| !*stop,
                        )
                        .unwrap();
                    assert!(*stop);
                    Err(Refusal::Unavailable)
                }
                Request::Status { .. } => Ok(object! {"ready"=>false}),
                Request::Shutdown => {
                    *self.stop.lock().unwrap() = true;
                    self.wake.notify_all();
                    Ok(object! {})
                }
                _ => Err(Refusal::Invalid),
            }
        }
    }
    let (_tmp, scratch, lock) = fixture();
    let (tx, rx) = mpsc::sync_channel(8);
    let server = Server::bind(
        &scratch,
        &lock,
        Arc::new(Blocked {
            started: tx,
            stop: Mutex::new(false),
            wake: Condvar::new(),
        }),
    )
    .unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let refresh = Request::Refresh {
        registration: "cd".repeat(16),
        root: "/root".into(),
        files: false,
    };
    thread::scope(|scope| {
        let pending: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    call(
                        &scratch,
                        &owner,
                        &refresh,
                        Instant::now() + Duration::from_secs(5),
                    )
                })
            })
            .collect();
        for _ in 0..8 {
            rx.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        let ask = |req: &Request| call(&scratch, &owner, req, soon()).unwrap();
        assert_eq!(ask(&refresh), Err(Refusal::Busy));
        let root = _tmp.path().canonicalize().unwrap();
        assert_eq!(ask(&hooks::cancel(&root)), Err(Refusal::Busy));
        assert_eq!(
            ask(&Request::HookLifecycle {
                root,
                hook: hooks::end()
            }),
            Err(Refusal::Busy)
        );
        assert_eq!(ping(&scratch, soon()).unwrap(), owner);
        assert_eq!(
            ask(&Request::Status {
                registration: "cd".repeat(16),
                root: "/root".into(),
                files: false
            }),
            Ok(object! {"ready"=>false})
        );
        ask(&Request::Shutdown).unwrap();
        assert_eq!(server.lifecycle(), Lifecycle::Stopping);
        server.ready();
        assert_eq!(server.lifecycle(), Lifecycle::Stopping);
        for job in pending {
            assert_eq!(job.join().unwrap().unwrap(), Err(Refusal::Unavailable));
        }
    });
    server.close().unwrap();
}

#[test]
fn a_slow_header_is_expired_by_the_desk_even_without_followup_clients() {
    use std::io::Read;
    let (_tmp, scratch, lock) = fixture();
    let server = Server::bind(&scratch, &lock, Arc::new(Heavy)).unwrap();
    server.ready();
    let mut partial = raw(&scratch);
    partial.write_all(&[0, 0]).unwrap();
    assert_eq!(partial.read(&mut [0]).unwrap(), 0);
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    server.close().unwrap();
}
