use super::*;
use squeal_json::{Value, array};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn raw(s: &Scratch) -> UnixStream {
    let mut stream = UnixStream::connect(s.socket().unwrap()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let hello = read(&mut stream);
    assert_eq!(hello[1], VERSION);
    assert_eq!(hello[2], s.clone_id());
    stream
}

pub(super) fn read(s: &mut impl Read) -> Value {
    let mut header = [0; 4];
    s.read_exact(&mut header).unwrap();
    let size = u32::from_be_bytes(header) as usize;
    assert!(size <= 2 * 1024 * 1024);
    let mut data = vec![0; size];
    s.read_exact(&mut data).unwrap();
    squeal_json::parse(std::str::from_utf8(&data).unwrap()).unwrap()
}

fn framed(body: &[u8]) -> Vec<u8> {
    let mut data = (body.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(body);
    data
}

pub(super) fn request(
    tag: u8,
    version: &str,
    id: &str,
    token: &str,
    budget: i64,
    params: Value,
) -> Vec<u8> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let mut data = vec![tag];
    data.extend(
        squeal_json::to_string(&array![1, version, id, token, now + budget, params]).as_bytes(),
    );
    framed(&data)
}

#[track_caller]
pub(super) fn closed(s: &mut UnixStream) {
    let mut first = [0];
    match s.read(&mut first) {
        Ok(0) => {}
        Ok(_) => panic!(
            "expected EOF, received {}",
            squeal_json::to_string(&read(&mut first.as_slice().chain(s)))
        ),
        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
        Err(e) => panic!("expected EOF: {e}"),
    }
}

struct Count(AtomicUsize);
impl Handler for Count {
    fn handle(&self, _: Request, _: Instant) -> Reply {
        self.0.fetch_add(1, SeqCst);
        Ok(object! {})
    }
}

#[test]
fn malformed_and_misrouted_requests_never_get_to_the_handler() {
    let (_tmp, scratch, lock) = fixture();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let start = || {
        let server = Server::bind(&scratch, &lock, count.clone()).unwrap();
        server.ready();
        server
    };
    let reject = |server: Server<'_>, bad: Vec<u8>| {
        let mut s = raw(&scratch);
        s.write_all(&bad).unwrap();
        closed(&mut s);
        // EOF can precede worker exit. Drain even the one-slot shutdown lane
        // before probing another packet, and use the fresh incarnation below.
        server.close().unwrap();
        assert_eq!(count.0.load(SeqCst), 0);
    };
    for bad in [
        0_u32.to_be_bytes().to_vec(),
        u32::MAX.to_be_bytes().to_vec(),
        framed(b"\x07["),
        framed(b"\x07\xff"),
        framed(&[b'['; 3000]),
    ] {
        reject(start(), bad);
    }
    let id = scratch.clone_id();
    // Exact expiry edges belong to message::limits. A day in the future
    // cannot age into the 120 s window during the 2 s receive deadline.
    for (version, clone, budget) in [
        ("older", id, 3000),
        (VERSION, "different", 3000),
        (VERSION, id, -1),
        (VERSION, id, 86_400_000),
    ] {
        let server = start();
        let bad = request(8, version, clone, server.incarnation(), budget, Value::Null);
        reject(server, bad);
    }
    let reg = "ab".repeat(16);
    for (tag, args) in [
        (8, object! {"sql"=>"no"}),
        (0, Value::Null),
        (6, array!["/root"]),
        (6, array!["/root", "g".repeat(32)]),
        (1, array!["/a", "/h", "/g", "/n", "/b", array![], true]),
        (2, array!["relative", &reg]),
        (2, array!["/a\0b", &reg]),
        (
            1,
            array![
                "/a",
                "/h",
                "/g",
                "/n",
                "/b",
                array![array!["K", "a"], array!["K", "b"]],
                Value::Null
            ],
        ),
        (
            1,
            array![
                "/a",
                "/h",
                "/g",
                "/n",
                "/b",
                array![array!["K=", "private"]],
                Value::Null
            ],
        ),
        (
            5,
            array!["/root", &reg, array![array!["", "../outside"]], 100],
        ),
        (5, array!["/root", &reg, array![array!["", "a"]], 0]),
        (5, array!["/root", &reg, array![array!["", "a"]], 0.5]),
        (5, array!["/root", &reg, array![array!["", "a"]], 120001]),
        (
            5,
            array!["/root", &reg, array![array!["", "a"]], 4294967297_i64],
        ),
        (5, array!["/root", &reg, array![], 1]),
        (5, array!["/root", &reg, array![array!["", ""]], 1]),
        (5, array!["/root", &reg, vec![array!["", "a"]; 1025], 100]),
    ] {
        let server = start();
        let bad = request(tag, VERSION, id, server.incarnation(), 3000, args);
        reject(server, bad);
    }
    let server = start();
    let inc = server.incarnation();
    let mut partial = raw(&scratch);
    let ok = request(7, VERSION, id, inc, 3000, Value::Null);
    partial.write_all(&ok[..3]).unwrap();
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    partial.write_all(&ok[3..]).unwrap();
    assert_eq!(read(&mut partial), array![1, inc, true, object! {}]);
    assert_eq!(count.0.load(SeqCst), 1);
    server.close().unwrap();
}

#[test]
fn occupied_shutdown_lane_refuses_before_decoding() {
    struct BlockShutdown(mpsc::SyncSender<()>, std::sync::Mutex<mpsc::Receiver<()>>);
    impl Handler for BlockShutdown {
        fn handle(&self, req: Request, end: Instant) -> Reply {
            assert!(matches!(req, Request::Shutdown));
            self.0.try_send(()).unwrap();
            self.1
                .lock()
                .unwrap()
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .unwrap();
            Ok(object! {})
        }
    }
    let (_tmp, scratch, lock) = fixture();
    let (started, entered) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    let handler = Arc::new(BlockShutdown(started, gate.into()));
    let server = Server::bind(&scratch, &lock, handler).unwrap();
    server.ready();
    let inc = server.incarnation();
    let mut first = raw(&scratch);
    first
        .write_all(&request(
            8,
            VERSION,
            scratch.clone_id(),
            inc,
            10_000,
            Value::Null,
        ))
        .unwrap();
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    let mut next = raw(&scratch);
    next.write_all(&framed(b"\x08[")).unwrap();
    assert_eq!(read(&mut next), array![1, inc, false, Refusal::Busy as i64]);
    release.send(()).unwrap();
    assert_eq!(read(&mut first), array![1, inc, true, object! {}]);
    server.close().unwrap();
    assert_eq!(entered.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn selection_limits_are_independent_of_the_encoded_frame_and_deadline() {
    let (_tmp, scratch, lock) = fixture();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let server = Server::bind(&scratch, &lock, count.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let run = |files| {
        call(
            &scratch,
            &owner,
            &Request::Run {
                root: "/root".into(),
                registration: "ab".repeat(16),
                files,
                promote_ms: 120_000,
            },
            Instant::now() + Duration::from_secs(5),
        )
    };
    run(vec![TestFileRef::new("", "a"); 1024]).unwrap().unwrap();

    // The four-byte length prefix is outside the 256 KiB frame. Count the tag,
    // envelope and escaping, not just the unencoded project and path.
    let packet = request(
        5,
        VERSION,
        scratch.clone_id(),
        server.incarnation(),
        5000,
        array!["/root", "ab".repeat(16), array![array!["", "\n"]], 120000],
    );
    let room = 256 * 1024 - (packet.len() - 4);
    let selection = |extra: usize| {
        vec![TestFileRef::new(
            "",
            format!("\n{}", "x".repeat(room + extra)),
        )]
    };
    run(selection(0)).unwrap().unwrap();
    assert_eq!(
        run(selection(1)).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(count.0.load(SeqCst), 2);
    server.close().unwrap();
}

#[test]
fn a_delayed_shutdown_cannot_stop_a_successor() {
    let (_tmp, scratch, lock) = fixture();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let start = || Server::bind(&scratch, &lock, count.clone()).unwrap();
    let first = start();
    first.ready();
    let target = ping(&scratch, soon()).unwrap();
    let packet = request(
        8,
        VERSION,
        scratch.clone_id(),
        &target.incarnation,
        10000,
        Value::Null,
    );
    first.close().unwrap();
    let next = start();
    next.ready();
    assert_eq!(
        call(&scratch, &target, &Request::Shutdown, soon())
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidData
    );
    let mut s = raw(&scratch);
    s.write_all(&packet).unwrap();
    closed(&mut s);
    assert_eq!(count.0.load(SeqCst), 0);
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    next.close().unwrap();
}

/// 032-592: two clients act on one greeting. Only the end of a start may
/// come late, and it never ends a daemon that serves by then.
#[test]
fn the_end_of_a_start_is_refused_once_the_owner_serves() {
    let (_tmp, scratch, lock) = fixture();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let start = || Server::bind(&scratch, &lock, count.clone()).unwrap();
    let ask = |owner: &Pong, op| call(&scratch, owner, &op, soon()).unwrap();
    let life = || ping(&scratch, soon()).unwrap().lifecycle;

    let server = start();
    let starting = ping(&scratch, soon()).unwrap();
    assert_eq!(starting.lifecycle, Lifecycle::Starting);
    assert_eq!(ask(&starting, Request::Shutdown), Err(Refusal::Unavailable));
    assert_eq!(life(), Lifecycle::Starting);
    server.ready();
    assert_eq!(ask(&starting, Request::Abandon), Err(Refusal::Conflict));
    assert_eq!(life(), Lifecycle::Ready);
    server.close().unwrap();

    let server = start();
    let starting = ping(&scratch, soon()).unwrap();
    assert!(ask(&starting, Request::Abandon).is_ok());
    server.ready();
    assert_eq!(life(), Lifecycle::Stopping);
    assert_eq!(count.0.load(SeqCst), 0);
    server.close().unwrap();
}

#[test]
fn wrong_mode_after_interrupted_bind_is_not_stale_authority() {
    let (tmp, scratch, lock) = fixture();
    let path = scratch.socket().unwrap();
    drop(UnixListener::bind(&path).unwrap());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o660)).unwrap();
    assert!(Scratch::open(&tmp.path().canonicalize().unwrap()).is_err());
    assert!(Server::bind(&scratch, &lock, Arc::new(Stub)).is_err());
    assert_eq!(
        fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777,
        0o660
    );
    assert_ne!(
        ping(&scratch, soon()).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn ping_rejects_an_uppercase_incarnation() {
    let (_tmp, scratch, _lock) = fixture();
    let path = scratch.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let greeting = array![1, VERSION, scratch.clone_id(), "AF".repeat(16), "ready"];
    thread::scope(|scope| {
        scope.spawn(|| {
            let (mut peer, _) = listener.accept().unwrap();
            peer.write_all(&framed(squeal_json::to_string(&greeting).as_bytes()))
                .unwrap();
        });
        assert_eq!(
            ping(&scratch, soon()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    });
}

#[test]
fn an_unverified_peer_receives_no_registration_bytes() {
    let (_tmp, scratch, _lock) = fixture();
    let path = scratch.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let token = "ff".repeat(16);
    let id = scratch.clone_id();
    let pong = Pong {
        version: VERSION.into(),
        clone_id: id.into(),
        incarnation: token.clone(),
        lifecycle: Lifecycle::Ready,
    };
    for greeting in [
        array![1, "wrong", id, &token, "ready"],
        array![1, VERSION, "wrong", &token, "ready"],
        array![1, VERSION, id, "short", "ready"],
        array![1, VERSION, id, &token, "bad-phase"],
    ] {
        let fake = thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let (mut s, _) = listener.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                s.write_all(&framed(squeal_json::to_string(&greeting).as_bytes()))
                    .unwrap();
                closed(&mut s);
            });
            let err = call(
                &scratch,
                &pong,
                &Request::Register {
                    settings: settings_for("/primary"),
                    replace: None,
                },
                soon(),
            )
            .unwrap_err();
            worker.join().unwrap();
            err
        });
        assert_eq!(fake.kind(), io::ErrorKind::InvalidData);
        assert!(!format!("{fake:?}").contains("private"));
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn a_probe_has_one_finite_deadline_even_if_the_listener_never_answers() {
    let (_tmp, scratch, _lock) = fixture();
    let path = scratch.socket().unwrap();
    let _silent = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let start = Instant::now();
    assert_eq!(
        ping(&scratch, start + Duration::from_millis(50))
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert!(start.elapsed() < Duration::from_secs(1));
    fs::remove_file(path).unwrap();
    assert_eq!(
        ping(&scratch, Instant::now() + Duration::from_secs(121))
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
}
