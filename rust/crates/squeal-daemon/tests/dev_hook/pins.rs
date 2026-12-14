//! Take away a reply, or change the greeting *between* operations. A real desk
//! has one immutable incarnation and cannot provide either injected fault.
use super::*;
use std::{
    io::Read,
    os::unix::net::{UnixListener, UnixStream},
    time::{Duration, Instant},
};

fn send(peer: &mut UnixStream, value: Value) {
    let bytes = squeal_json::to_string(&value);
    peer.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
    peer.write_all(bytes.as_bytes()).unwrap();
}
fn peer(listener: &UnixListener, f: &Fixture, server: &str) -> UnixStream {
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        match listener.accept() {
            Ok((mut peer, _)) => {
                peer.set_nonblocking(false).unwrap();
                peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                send(
                    &mut peer,
                    array![
                        1,
                        squeal_daemon::VERSION,
                        f.scratch.clone_id(),
                        server,
                        "ready"
                    ],
                );
                return peer;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(1))
            }
            _ => panic!("missing connection"),
        }
    }
}

fn read(peer: &mut UnixStream, tag: u8) {
    let mut len = [0; 4];
    peer.read_exact(&mut len).unwrap();
    let n = u32::from_be_bytes(len) as usize;
    assert!(n <= 256 * 1024);
    let mut packet = vec![0; n];
    peer.read_exact(&mut packet).unwrap();
    assert_eq!(packet[0], tag);
}

#[test]
fn no_replay_or_prepare_after_lost_open_or_changed_owner() {
    for fault in ["lost preflight", "refused", "lost open", "successor"] {
        let f = Fixture::new();
        let guard = ServerGuard::acquire(&f.scratch).unwrap();
        Writers::open(&f.scratch).unwrap().close().unwrap();
        let path = f.scratch.socket().unwrap();
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let child = f.spawn("codex", "session-start", event(&f.root, "startup"));
        let old = "1".repeat(32);
        drop(peer(&listener, &f, &old)); // initial probe
        let mut stats = peer(&listener, &f, &old);
        read(&mut stats, 7);
        send(
            &mut stats,
            array![1, &old, true, object! {"server"=>&old,"roots"=>array![]}],
        );
        let mut check = peer(&listener, &f, &old);
        read(&mut check, 12);
        match fault {
            "lost preflight" => drop(check),
            "refused" => send(&mut check, array![1, &old, false, 4]),
            _ => {
                let eligible = object! {"native"=>array!["preflight",true,Value::Null]};
                send(&mut check, array![1, &old, true, eligible]);
                let mut open = peer(&listener, &f, &old);
                read(&mut open, 11);
                if fault == "successor" {
                    let answer = object! {"hook"=>array![1,"opened",format!("g{old}")]};
                    send(&mut open, array![1, &old, true, answer]);
                    let mut join = peer(&listener, &f, &"2".repeat(32));
                    assert_eq!(join.read(&mut [0; 4]).unwrap(), 0);
                }
            }
        }
        silent(child.wait_with_output().unwrap());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert!(!f.marker("launched"));
        fs::remove_file(path).unwrap();
        drop(guard);
    }
}
