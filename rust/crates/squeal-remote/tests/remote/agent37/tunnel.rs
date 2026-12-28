use super::{
    env,
    servers::{Tls, connect, head, serve},
};
use squeal_remote::{
    provider::RemoteTunnel,
    providers::agent37::{
        TunnelOptions, open_tunnel,
        websocket::{FrameDecoder, accept_of, encode_frame, upgrade_answer},
    },
};
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    time::{Duration, Instant},
};
#[test]
fn rfc_accept_refusals_and_every_length_split() {
    let key = "dGhlIHNhbXBsZSBub25jZQ==";
    assert_eq!(accept_of(key), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    for (status, why) in [
        ("HTTP/1.1 403 sk_reflected", "HTTP 403"),
        ("HTTP/1.1 401private", "not an HTTP response"),
        (
            "HTTP/1.0 101",
            "the server's Sec-WebSocket-Accept does not match",
        ),
    ] {
        let h = format!("{status}\r\nSec-WebSocket-Accept: private\r\n\r\n");
        assert_eq!(upgrade_answer(h.as_bytes(), key).unwrap_err(), why);
    }
    let mut decoder = FrameDecoder::default();
    for n in [0, 1, 125, 126, 65535, 65536, 80425] {
        let data = vec![42; n];
        let bytes = encode_frame(2, &data).unwrap();
        assert_eq!(bytes[0], 0x82);
        assert_ne!(bytes[1] & 128, 0);
        let mut frames = Vec::new();
        for b in bytes.chunks(3) {
            frames.extend(decoder.push(b).unwrap());
        }
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].payload, data);
        assert!(frames[0].fin);
    }
    assert!(
        decoder
            .push(&[0x82, 127, 255, 255, 255, 255, 255, 255, 255, 255])
            .is_err()
    );
}
fn upgrade(s: &mut (impl Read + Write), greeting: &[u8]) -> String {
    let h = head(s);
    let key = h
        .lines()
        .find_map(|s| s.strip_prefix("Sec-WebSocket-Key: "))
        .unwrap();
    assert!(h.starts_with("GET / HTTP/1.1\r\nHost: localhost\r\n"));
    assert_eq!(key.len(), 24);
    let reply = format!(
        "HTTP/1.1 101 ok\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nsEc-WebSocket-Accept: {}\r\n\r\n",
        accept_of(key)
    );
    let mut bytes = reply.into_bytes();
    bytes.extend(greeting);
    s.write_all(&bytes).unwrap();
    s.flush().unwrap();
    h
}
fn client(
    opts: TunnelOptions,
    e: &squeal_worktree::WorktreeEnv,
) -> (squeal_remote::providers::agent37::Agent37Tunnel, TcpStream) {
    let t = open_tunnel(opts, e).unwrap();
    assert_eq!(t.target().destination, "node@127.0.0.1");
    let ssh = TcpStream::connect(t.local_addr()).unwrap();
    ssh.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    ssh.set_write_timeout(Some(Duration::from_secs(8))).unwrap();
    (t, ssh)
}
#[test]
fn proxy_upgrade_early_data_fragmented_lengths_pong_and_clean_end() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    let (port, job) = serve(move |mut s| {
        let h = connect(&mut s);
        assert!(h.starts_with("CONNECT localhost:443 "));
        assert!(h.contains("Proxy-Authorization: Basic dTpw"));
        let mut s = tls.wrap(s);
        let h = upgrade(&mut s, &[2, 1, b'a', 128, 1, b'b', 137, 1, b'?']);
        assert!(h.contains("X-Agent37-Key: placeholder"));
        assert!(!h.contains("Proxy-Authorization"));
        for (n, header) in [
            (256, vec![130, 126, 1, 0]),
            (65536, vec![130, 127, 0, 0, 0, 0, 0, 1, 0, 0]),
        ] {
            for b in header {
                s.write_all(&[b]).unwrap();
            }
            s.write_all(&vec![42; n]).unwrap();
        }
        let mut decoder = FrameDecoder::default();
        let mut b = [0; 512];
        let mut data = Vec::new();
        let mut pong = false;
        loop {
            let n = s.read(&mut b).unwrap();
            assert!(n > 0);
            for frame in decoder.push(&b[..n]).unwrap() {
                match frame.opcode {
                    2 => data.extend(frame.payload),
                    10 => {
                        assert_eq!(frame.payload, b"?");
                        pong = true;
                    }
                    8 => {
                        assert_eq!(frame.payload, 1000u16.to_be_bytes());
                        s.write_all(&[136, 2, 3, 232]).unwrap();
                        return (data, pong);
                    }
                    _ => panic!(),
                }
            }
        }
    });
    let proxy = format!("http://u:p@127.0.0.1:{port}");
    let e = env(
        dir.path(),
        &[
            ("HTTPS_PROXY", &proxy),
            ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
        ],
    );
    let (mut t, mut ssh) = client(TunnelOptions::new("localhost"), &e);
    ssh.write_all(b"early").unwrap();
    let mut got = vec![0; 2 + 256 + 65536];
    ssh.read_exact(&mut got).unwrap();
    assert_eq!(&got[..2], b"ab");
    assert!(got[2..].iter().all(|&b| b == 42));
    ssh.write_all(&vec![7; 70000]).unwrap();
    ssh.shutdown(Shutdown::Write).unwrap();
    assert_eq!(t.wait().unwrap(), None);
    let (data, pong) = job.join().unwrap();
    assert_eq!(&data[..5], b"early");
    assert_eq!(&data[5..], vec![7; 70000]);
    assert!(pong);
}
#[test]
fn peer_close_replies_with_code_only_and_sanitizes_reason_or_drop() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    for (payload, why) in [
        (
            Some(&b"\x03\xe9idle\r\nreset"[..]),
            "server closed WebSocket (code 1001: idle reset)",
        ),
        (
            Some(b"\x03\xe9private"),
            "server closed WebSocket (code 1001)",
        ),
        (Some(b""), "server closed WebSocket (no status code)"),
        (None, "connection closed by peer"),
    ] {
        let server = tls.clone();
        let (port, job) = serve(move |s| {
            let mut s = server.wrap(s);
            let mut bytes = vec![];
            if let Some(p) = payload {
                bytes.extend([136, p.len() as u8]);
                bytes.extend(p);
            }
            let h = upgrade(&mut s, &bytes);
            assert!(h.contains("X-Agent37-Key: private"));
            if let Some(p) = payload {
                let mut data = vec![0; 6 + p.len().min(2)];
                s.read_exact(&mut data).unwrap();
                assert_eq!(data[0], 136);
                assert_ne!(data[1] & 128, 0);
                assert_eq!(
                    FrameDecoder::default().push(&data).unwrap()[0].payload,
                    &p[..p.len().min(2)]
                );
            }
        });
        let e = env(
            dir.path(),
            &[
                ("AGENT37_API_KEY", "private"),
                ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
            ],
        );
        let mut opts = TunnelOptions::new("localhost");
        opts.port = port;
        let (mut t, _ssh) = client(opts, &e);
        assert_eq!(
            t.wait().unwrap(),
            Some(format!("tunnel to localhost: {why}"))
        );
        job.join().unwrap();
    }
}
#[test]
fn refused_upgrade_never_includes_headers_or_peer_reason() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    let (port, job) = serve(move |s| {
        let mut s = tls.wrap(s);
        head(&mut s);
        s.write_all(b"HTTP/1.1 403 injected\r\nX-Echo: private\r\n\r\n")
            .unwrap();
    });
    let e = env(
        dir.path(),
        &[
            ("AGENT37_API_KEY", "private"),
            ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
        ],
    );
    let mut opts = TunnelOptions::new("localhost");
    opts.port = port;
    let (mut t, _ssh) = client(opts, &e);
    assert_eq!(
        t.wait().unwrap_err().to_string(),
        "tunnel to localhost: refused: HTTP 403"
    );
    job.join().unwrap();
}
#[test]
fn explicit_close_or_ssh_eof_interrupt_open_and_join_workers() {
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let mut t = open_tunnel(TunnelOptions::new("localhost"), &e).unwrap();
    t.close().unwrap();
    let deadline = Instant::now() + Duration::from_millis(250);
    while TcpStream::connect(t.local_addr()).is_ok() {
        assert!(Instant::now() < deadline, "listener still accepted");
        std::thread::sleep(Duration::from_millis(5));
    }
    for by_ssh in [true, false] {
        let (tx, rx) = std::sync::mpsc::channel();
        let (port, job) = serve(move |mut s| {
            let mut buf = [0; 8192];
            assert!(s.read(&mut buf).unwrap() > 0);
            tx.send(()).unwrap();
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
            }
        });
        let mut opts = TunnelOptions::new("localhost");
        opts.port = port;
        let (mut tunnel, ssh) = client(opts, &e);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let start = Instant::now();
        if by_ssh {
            drop(ssh);
            assert!(tunnel.wait().unwrap().is_none())
        } else {
            tunnel.close().unwrap();
        }
        tunnel.close().unwrap();
        job.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
#[test]
fn active_close_joins_without_waiting_for_a_close_reply() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    let (port, job) = serve(move |s| {
        let mut s = tls.wrap(s);
        upgrade(&mut s, &[130, 1, b'x']);
        let mut reply = [0; 8];
        s.read_exact(&mut reply).unwrap();
        assert_eq!(reply[0], 136);
    });
    let e = env(
        dir.path(),
        &[
            ("AGENT37_API_KEY", "private"),
            ("NODE_EXTRA_CA_CERTS", ca.to_str().unwrap()),
        ],
    );
    let mut opts = TunnelOptions::new("localhost");
    opts.port = port;
    let (mut t, mut ssh) = client(opts, &e);
    ssh.read_exact(&mut [0]).unwrap();
    let start = Instant::now();
    t.close().unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
    job.join().unwrap();
}
mod limits;
mod not_yet;
