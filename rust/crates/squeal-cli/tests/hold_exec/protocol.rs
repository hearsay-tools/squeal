//! Drop a reply *after* reading the action. Only a pinned status poll may repeat.
use super::Repo;
use squeal_daemon::{VERSION, scratch::Scratch};
use squeal_json::{Value, array, object, parse, to_string};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

fn send(stream: &mut UnixStream, value: Value) {
    let body = to_string(&value);
    stream
        .write_all(&(body.len() as u32).to_be_bytes())
        .unwrap();
    stream.write_all(body.as_bytes()).unwrap();
}

#[test]
fn lost_mutation_and_status_replies_never_replay_begin_or_end() {
    for lose_first in [true, false] {
        let repo = Repo::seeded();
        repo.remote("not-run");
        let layout = Scratch::open_live_in(&repo.root, Some(repo.home.clone())).unwrap();
        let path = layout.socket().unwrap();
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut cli = repo
            .cli()
            .args(["exec", "--", "touch", "should-not-run"])
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        let server = "ab".repeat(16);
        let registration = "cd".repeat(16);
        let wt = squeal_store::layout::worktree_id_for(&repo.root).unwrap();
        let mut calls = Vec::new();
        let mut token = None;
        while cli.try_wait().unwrap().is_none() {
            if Instant::now() >= end {
                let _ = cli.kill();
                panic!("client timed out: {:?}", cli.wait_with_output());
            }
            let mut stream = match listener.accept() {
                Ok((s, _)) => {
                    s.set_nonblocking(false).unwrap();
                    s
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(e) => panic!("{e}"),
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            send(
                &mut stream,
                array![1, VERSION, layout.clone_id(), &server, "ready"],
            );
            let mut len = [0; 4];
            if let Err(e) = stream.read_exact(&mut len) {
                assert_eq!(e.kind(), ErrorKind::UnexpectedEof); // ping
                continue;
            }
            let mut buf = vec![0; u32::from_be_bytes(len) as usize];
            stream.read_exact(&mut buf).unwrap();
            if buf[0] == 7 {
                let roots = array![
                    object! {"worktree"=>&wt,"registration"=>&registration,"phase"=>"active"}
                ];
                send(
                    &mut stream,
                    array![1, &server, true, object! {"server"=>&server,"roots"=>roots}],
                );
                continue;
            }
            assert_eq!(buf[0], 13);
            let packet = parse(std::str::from_utf8(&buf[1..]).unwrap()).unwrap();
            assert_eq!(packet[5][1], registration.as_str());
            let payload = &packet[5][2];
            let name = payload["type"].as_str().unwrap();
            calls.push(name.to_owned());
            let op = name.strip_suffix("-status").unwrap_or(name);
            let id = format!("id:{op}");
            let settled = op != name || op == "exec-reconcile";
            if op != name {
                assert_eq!(payload["requestId"], id.as_str());
                if calls.iter().filter(|s| *s == name).count() == 1 {
                    continue;
                }
            } else if op != "exec-reconcile" {
                let t = payload["token"].clone();
                assert_eq!(token.get_or_insert(t.clone()), &t);
                assert_eq!(repo.entries()[0]["token"], t);
                if lose_first {
                    continue;
                }
            }
            let outcome = match op {
                "exec-reconcile" => object! {"kind"=>"done"},
                _ if !settled => Value::Null,
                "exec-begin" => object! {"placement"=>"refused","reason"=>"lane occupied"},
                "exec-end" => object! {"kind"=>"swept","deleted"=>1},
                _ => panic!("unexpected {op}"),
            };
            let response = object! {"schemaVersion"=>1,"ok"=>true,"type"=>op,"requestId"=>id,"settled"=>settled,"outcome"=>outcome,"error"=>Value::Null};
            send(&mut stream, array![1, &server, true, response]);
        }
        let out = cli.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(125), "{out:?}");
        assert!(!repo.root.join("should-not-run").exists());
        assert!(repo.entries().is_empty());
        if lose_first {
            assert_eq!(
                calls,
                ["exec-reconcile", "exec-begin", "exec-end", "exec-reconcile"],
                "{out:?}"
            );
        } else {
            assert_eq!(
                calls,
                [
                    "exec-reconcile",
                    "exec-begin",
                    "exec-begin-status",
                    "exec-begin-status",
                    "exec-end",
                    "exec-end-status",
                    "exec-end-status",
                    "exec-reconcile"
                ],
                "{out:?}"
            );
            assert!(String::from_utf8_lossy(&out.stderr).contains("lane occupied"));
        }
    }
}
