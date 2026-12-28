//! 032-1091: the gateway of a machine that has just started answers before it reaches the machine.
use super::{super::servers::accept, Tls, TunnelOptions, client, env, head, upgrade};
use squeal_remote::provider::RemoteTunnel;
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Refuses with each status in turn, tells `asked` after each, then opens when `opens`. Fails when
/// another connection comes after the last word.
fn gateway(
    dir: &Path,
    statuses: Vec<u16>,
    opens: bool,
    asked: mpsc::Sender<()>,
) -> (TunnelOptions, JoinHandle<()>) {
    let tls = Tls::new(&dir.join("ca"));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut opts = TunnelOptions::new("localhost");
    opts.port = listener.local_addr().unwrap().port();
    let job = thread::spawn(move || {
        for status in statuses {
            let mut s = tls.wrap(accept(&listener));
            head(&mut s);
            write!(s, "HTTP/1.1 {status} private\r\n\r\n").unwrap();
            s.flush().unwrap();
            let _ = asked.send(());
        }
        if opens {
            let mut s = tls.wrap(accept(&listener));
            upgrade(&mut s, &[130, 2, b'o', b'k']);
            let _ = s.read(&mut [0; 64]);
        }
        // Nobody asks again after the last word.
        thread::sleep(Duration::from_millis(700));
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err(), "one connection too many");
    });
    (opts, job)
}
fn worktree(dir: &Path) -> squeal_worktree::WorktreeEnv {
    env(
        dir,
        &[
            ("AGENT37_API_KEY", "private"),
            ("NODE_EXTRA_CA_CERTS", dir.join("ca").to_str().unwrap()),
        ],
    )
}

#[test]
fn a_gateway_that_does_not_reach_the_machine_yet_is_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let (asked, _seen) = mpsc::channel();
    let (opts, job) = gateway(dir.path(), vec![502, 503, 504], true, asked);
    let (mut t, mut ssh) = client(opts, &worktree(dir.path()));
    ssh.write_all(b"SSH-2.0-early").unwrap();
    let mut got = [0; 2];
    ssh.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"ok");
    t.close().unwrap();
    job.join().unwrap();
}
#[test]
fn every_other_refusal_ends_the_connection_at_once() {
    for status in [400, 401, 403, 404, 429, 500] {
        let dir = tempfile::tempdir().unwrap();
        let (asked, _seen) = mpsc::channel();
        let (opts, job) = gateway(dir.path(), vec![status], false, asked);
        let (mut t, _ssh) = client(opts, &worktree(dir.path()));
        assert_eq!(
            t.wait().unwrap_err().to_string(),
            format!("tunnel to localhost: refused: HTTP {status}")
        );
        job.join().unwrap();
    }
}
#[test]
fn the_wait_ends_with_the_time_for_one_connection_and_says_what_it_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let (asked, _seen) = mpsc::channel();
    let (mut opts, job) = gateway(dir.path(), vec![502, 502], false, asked);
    opts.connect_timeout = Duration::from_millis(900);
    let start = Instant::now();
    let (mut t, _ssh) = client(opts, &worktree(dir.path()));
    assert_eq!(
        t.wait().unwrap_err().to_string(),
        "tunnel to localhost: refused: HTTP 502 until the time was up"
    );
    assert!(start.elapsed() >= Duration::from_millis(900));
    assert!(start.elapsed() < Duration::from_secs(5));
    job.join().unwrap();
}
#[test]
fn a_close_or_the_end_of_ssh_ends_the_wait_at_once() {
    for by_ssh in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (asked, seen) = mpsc::channel();
        let (opts, job) = gateway(dir.path(), vec![502], false, asked);
        let (mut t, ssh) = client(opts, &worktree(dir.path()));
        seen.recv_timeout(Duration::from_secs(5)).unwrap();
        let start = Instant::now();
        if by_ssh {
            drop(ssh);
            assert_eq!(t.wait().unwrap(), None);
        }
        t.close().unwrap();
        assert!(start.elapsed() < Duration::from_millis(400));
        job.join().unwrap();
    }
}
