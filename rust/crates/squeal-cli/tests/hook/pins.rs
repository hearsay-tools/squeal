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

#[test]
fn no_replay_or_prepare_after_lost_open_or_changed_owner() {
    for lost in [false, true] {
        let f = Fixture::new();
        let guard = ServerGuard::acquire(&f.scratch).unwrap();
        Writers::open(&f.scratch).unwrap().close().unwrap();
        let path = f.scratch.socket().unwrap();
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let child = f.spawn("codex", "session-start", event(&f.root, "startup"));
        let old = "1".repeat(32);
        drop(peer(&listener, &f, &old)); // lifecycle probe
        let mut open = peer(&listener, &f, &old);
        let mut len = [0; 4];
        open.read_exact(&mut len).unwrap();
        let mut packet = vec![0; u32::from_be_bytes(len) as usize];
        open.read_exact(&mut packet).unwrap();
        assert_eq!(packet[0], 11);
        if !lost {
            let answer = object! {"hook"=>array![1,"opened",format!("g{old}")]};
            send(&mut open, array![1, &old, true, answer]);
        }
        drop(open);
        let successor = "2".repeat(32);
        let mut ensure = peer(&listener, &f, if lost { &old } else { &successor });
        assert_eq!(ensure.read(&mut len).unwrap(), 0);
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
