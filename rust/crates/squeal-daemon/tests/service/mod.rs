#![cfg(all(feature = "daemon-allocator", feature = "dev-harness"))]
mod bench;
mod fixture;
use fixture::*;
use std::fs;

#[test]
fn conditional_registration_rejects_delayed_unregistration_inside_one_lifetime() {
    let tmp = repo();
    let other = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    let d = Daemon::init(&path);
    let foreign = other.path().join("repo").canonicalize().unwrap();
    assert_eq!(
        d.register(foreign.to_str().unwrap(), None, false)["error"],
        "Invalid"
    );
    assert_eq!(
        d.register(&format!("{root}/."), None, false)["error"],
        "Invalid"
    );
    let a = d.register(root, None, false);
    let old = a["registration"].as_str().unwrap();
    assert_eq!(a, d.register(root, None, false));
    assert_eq!(
        d.call("status", &[&format!("{root}/."), old])["error"],
        "NotRegistered"
    );
    assert_eq!(d.register(root, None, true)["error"], "Conflict");
    let b = d.register(root, Some(old), true);
    let current = b["registration"].as_str().unwrap();
    assert_ne!(old, current);
    assert_eq!(d.register(root, Some(old), false)["error"], "Conflict");
    for op in ["unregister", "status", "refresh"] {
        assert_eq!(d.call(op, &[root, old])["error"], "Conflict");
    }
    assert_eq!(
        d.call("request", &[root, old, "10", "app", "x.test.mjs"])["error"],
        "Conflict"
    );
    assert_eq!(b, d.register(root, None, true));
    assert_eq!(
        d.call("unregister", &[root, current])["registration"],
        current
    );
    assert_eq!(
        d.register(root, Some(current), false)["error"],
        "NotRegistered"
    );
    d.shutdown();
}

#[test]
fn crash_leaves_a_valid_stale_socket_but_not_shutdown_authority() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let old = d.server.clone();
    let socket = d.scratch.socket().unwrap();
    let scratch = d.scratch.clone();
    let parent = socket.with_file_name(format!("owners-{}", scratch.clone_id()));
    drop(d);
    assert!(socket.exists());
    let abandoned = parent.join("registration-1234567890abcdef1234567890abcdef");
    {
        use std::os::unix::fs::{DirBuilderExt, symlink};
        let _guard = squeal_daemon::launch::ServerGuard::acquire(&scratch).unwrap();
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&abandoned)
            .unwrap();
        symlink(&root, abandoned.join("escape")).unwrap();
    }
    let next = Daemon::start(&root);
    assert!(!abandoned.exists());
    assert!(root.join("tracked").is_file());
    assert_ne!(old, next.server);
    assert!(
        client(&root, "shutdown", &[&old], "")
            .get("error")
            .is_some()
    );
    let stats = next.call("stats", &[]);
    assert_eq!(stats["allocator"]["dirtyDecayMs"], 1000);
    assert_eq!(
        stats["allocator"]["backgroundThread"].as_bool(),
        Some(cfg!(target_os = "linux"))
    );
    wait(|| {
        next.call("stats", &[])["allocator"]["purges"]
            .as_i64()
            .unwrap()
            > 0
    });
    let idle = next.call("stats", &[]);
    assert_eq!(idle["allocator"]["purges"], 1);
    for key in ["main", "code", "lint"] {
        let writer = &idle["writers"][key];
        assert_eq!(writer["shrinks"], 1);
        assert_eq!(writer["idle"].as_bool(), Some(true));
        for count in ["waitUs", "busyUs", "busyAttempts", "failures", "commits"] {
            assert_eq!(writer[count], 0);
        }
    }
    next.shutdown();
    assert!(!parent.exists());
}

#[test]
#[ignore = "requires paired Node executables"]
fn requests_refresh_and_idle_are_distinct_per_root() {
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let policy = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}
    }}"#
    );
    fs::write(path.join("squeal.config.json"), policy).unwrap();
    fs::write(
        path.join("x.test.mjs"),
        "import test from 'node:test'; test('sensitive',()=>{throw Error('sensitive')});
        test('passes',()=>{}); test.skip('skips',()=>{});",
    )
    .unwrap();
    git(&path, &["add", "."]);
    let commit = |at: &std::path::Path| {
        let who = ["-c", "user.email=t@example.org", "-c", "user.name=T"];
        git(at, &[&who[..], &["commit", "-qam", "live"]].concat());
    };
    commit(&path);
    git(&path, &["worktree", "add", "-q", "--detach", "../peer"]);
    let peer = path.parent().unwrap().join("peer");
    // Other content, so the peer does not run the root's failure itself.
    let test = fs::read_to_string(peer.join("x.test.mjs")).unwrap();
    fs::write(peer.join("x.test.mjs"), format!("{test}\n// peer")).unwrap();
    commit(&peer);
    for p in [&path, &peer] {
        fs::create_dir(p.join("node_modules")).unwrap();
    }
    let root = path.to_str().unwrap();
    let peer = peer.to_str().unwrap();
    let d = Daemon::init_short_idle(&path);
    let a = d.register(root, None, false);
    let b = d.register(peer, None, true);
    let id = a["registration"].as_str().unwrap();
    let second = b["registration"].as_str().unwrap();
    let compact = d.call("refresh", &[root, id]);
    assert_eq!(compact["fresh"].as_bool(), Some(true));
    assert_eq!(compact["observation"]["fileCount"], 1);
    assert_eq!(compact["files"], squeal_json::Value::Null);
    assert_eq!(compact["hostPids"], squeal_json::Value::Null);
    let snap = d.call("refresh", &[root, id, "files"]);
    assert_eq!(snap["fresh"].as_bool(), Some(true));
    assert_eq!(snap["files"][0]["current"].as_bool(), Some(false));
    assert_eq!(
        d.call("request", &[root, id, "5000", "app", "x.test.mjs"])["registration"],
        id
    );
    wait(|| d.call("status", &[root, id])["observation"]["notifications"].as_i64() == Some(1));
    wait(|| d.call("status", &[root, id])["observation"]["quiet"].as_bool() == Some(true));
    let quiet = d.call("status", &[root, id, "files"]);
    assert_eq!(quiet["fresh"].as_bool(), Some(false));
    assert_eq!(quiet["files"][0]["current"].as_bool(), Some(false));
    assert_eq!(quiet["observation"]["hosts"], 0);
    let live = d.call("refresh", &[root, id, "files"]);
    assert_eq!(live["files"][0]["current"].as_bool(), Some(true));
    let history = &live["files"][0]["known"];
    assert_eq!(history["fail"], 1);
    assert_eq!(history["pass"], 2); // File check and the passing test.
    assert_eq!(history["skip"], 1);
    assert_eq!(history["unknown"], 0);
    assert_eq!(
        squeal_json::to_string(history),
        squeal_json::to_string(&quiet["files"][0]["known"])
    );
    assert_eq!(
        d.call("status", &[peer, second])["observation"]["notifications"],
        0
    );
    d.shutdown();
}

mod lifecycle;

#[test]
fn remote_action_is_pinned_before_and_after_the_call() {
    use squeal_daemon::socket::{Refusal, Request, call, ping};
    use squeal_json::object;
    use std::time::{Duration, Instant};
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let daemon = Daemon::init(&root);
    let first = daemon.register(root.to_str().unwrap(), None, false);
    let id = first["registration"].as_str().unwrap();
    let end = || Instant::now() + Duration::from_secs(5);
    let pong = ping(&daemon.scratch, end()).unwrap();
    let ask = |payload| {
        call(
            &daemon.scratch,
            &pong,
            &Request::Remote {
                registration: id.into(),
                root: root.clone(),
                payload,
            },
            end(),
        )
        .unwrap()
    };
    let action = object! {"type"=>"remote-sleep"};
    let started = ask(action.clone()).unwrap();
    let poll = object! {"type"=>"remote-sleep-status","requestId"=>started["requestId"].clone()};
    wait(|| ask(poll.clone()).unwrap()["outcome"]["kind"] == "none");
    daemon.register(root.to_str().unwrap(), Some(id), true);
    assert_eq!(ask(action), Err(Refusal::Conflict));
    daemon.shutdown();
}
mod analysis;
mod remote_tunnel;
mod shared_pool;
mod warm;
