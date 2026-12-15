use super::{Tls, TunnelOptions, client, env, head, serve, upgrade};
use squeal_remote::providers::agent37::websocket::encode_frame;
use std::{
    io::{Read, Write},
    net::Shutdown,
    time::{Duration, Instant},
};

#[test]
fn large_masked_data_survives_tcp_splits_then_a_clean_bounded_diagnostic() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    let (port, job) = serve(move |s| {
        let mut s = tls.wrap(s);
        upgrade(&mut s, &[]);
        let data = encode_frame(2, &vec![73; (1 << 20) + 3]).unwrap();
        for chunk in data.chunks(8191) {
            s.write_all(chunk).unwrap();
        }
        let reason = format!("  bad\r\nline\0\x1b[31m {}", "x".repeat(300));
        let mut p = 4000u16.to_be_bytes().to_vec();
        p.extend(reason.as_bytes());
        s.write_all(&encode_frame(8, &p).unwrap()).unwrap();
        s.read_exact(&mut [0; 8]).unwrap();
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
    let mut data = Vec::new();
    ssh.read_to_end(&mut data).unwrap();
    assert_eq!(data.len(), (1 << 20) + 3);
    assert!(data.iter().all(|&b| b == 73));
    let note = t.wait().unwrap().unwrap();
    let reason = note
        .strip_prefix("tunnel to localhost: server closed WebSocket (code 4000: ")
        .unwrap()
        .strip_suffix(')')
        .unwrap();
    assert_eq!(reason.len(), 120);
    assert!(reason.starts_with("bad line [31m x"));
    job.join().unwrap();
}
#[test]
fn bounds_the_upgrade_and_silent_close_even_without_a_peer_reply() {
    let dir = tempfile::tempdir().unwrap();
    let ca = dir.path().join("ca");
    let tls = Tls::new(&ca);
    for upgraded in [true, false] {
        let server = tls.clone();
        let (port, job) = serve(move |s| {
            let mut s = server.wrap(s);
            if upgraded {
                upgrade(&mut s, &[130, 1, b'x']);
                s.read_exact(&mut [0; 8]).unwrap();
            } else {
                head(&mut s);
                s.write_all(&[b'x'; 65536]).unwrap();
            }
            assert!(!matches!(s.read(&mut [0]), Ok(1)));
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
        opts.close_timeout = Duration::from_millis(100);
        let (mut t, mut ssh) = client(opts, &e);
        if upgraded {
            ssh.read_exact(&mut [0]).unwrap();
            ssh.shutdown(Shutdown::Write).unwrap();
            let start = Instant::now();
            assert_eq!(t.wait().unwrap(), None);
            assert!(start.elapsed() < Duration::from_secs(3));
        } else {
            assert!(
                t.wait()
                    .unwrap_err()
                    .to_string()
                    .contains("no end to the upgrade answer")
            );
        }
        job.join().unwrap();
    }
}
