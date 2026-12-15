//! Exercise both entry points against the real provider registry, only on loopback.
use super::*;
use squeal_remote::{
    lease::{Liveness, Why},
    pool_router::prune_pools,
    presence::machine_scope,
    provider::MachineStatus,
    prune::{Outcome, PruneOptions},
    prune_unused::PruneCause,
    settings::{load_remote_settings, pools_settings_path},
};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

fn serve(steps: Vec<(&'static str, &'static str)>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let worker = thread::spawn(move || {
        for (request, body) in steps {
            let mut socket = None;
            let end = std::time::Instant::now() + Duration::from_secs(8);
            while socket.is_none() && std::time::Instant::now() < end {
                socket = listener.accept().ok();
                thread::sleep(Duration::from_millis(1));
            }
            let (mut stream, _) = socket.expect(request);
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut head = vec![];
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
                assert!(head.len() < 65536)
            }
            let head = String::from_utf8(head).unwrap();
            assert_eq!(head.lines().next().unwrap(), format!("{request} HTTP/1.1"));
            let n = head
                .lines()
                .find_map(|s| s.strip_prefix("Content-Length: "))
                .map_or(0, |s| s.parse::<usize>().unwrap());
            assert!(n < 65536);
            stream.read_exact(&mut vec![0; n]).unwrap();
            let status = if body == "missing" { 404 } else { 200 };
            write!(
                stream,
                "HTTP/1.1 {status} mock\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (url, worker)
}
fn setup(d: &Path, url: &str) -> Arc<WorktreeEnv> {
    let mut child = Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(d.join("ssh"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"#!/bin/sh\necho remote-node\n")
        .unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if std::time::Instant::now() >= end {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("fixture script writer timed out")
        };
        thread::sleep(Duration::from_millis(2))
    }
    let e = Arc::new(
        WorktreeEnv::new(
            d.into(),
            d.into(),
            d.into(),
            "/usr/bin/git".into(),
            None,
            [
                ("HOME".into(), d.into()),
                ("PATH".into(), d.into()),
                ("AGENT37_API_KEY".into(), "fixture".into()),
            ]
            .into(),
        )
        .unwrap(),
    );
    let path = pools_settings_path(&e);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let config = squeal_json::object! {"apiBaseUrl"=>url,"bootstrap"=>"tree-sync"};
    let pool = squeal_json::object! {"provider"=>"agent37","providerConfig"=>config,"keepHours"=>1};
    let pools = squeal_json::object! {"cloud"=>pool.clone(),"other"=>pool};
    fs::write(
        path,
        squeal_json::to_string(&squeal_json::object! {"pools"=>pools}),
    )
    .unwrap();
    e
}
fn open(e: &Arc<WorktreeEnv>) -> Arc<SharedMachine> {
    let settings = load_remote_settings(e);
    assert!(settings.problems.is_empty(), "{:?}", settings.problems);
    let mut o = ShareOptions::new(
        e.clone(),
        settings.pools["cloud"].lane().unwrap().clone(),
        "repo",
        "a",
        "v22",
    );
    o.pool = Some("cloud".into());
    o.now = Arc::new(|| 1);
    share_machine(o).unwrap()
}
const FIRST: &str = r#"{"id":"first","status":"running"}"#;
const SECOND: &str = r#"{"id":"second","status":"running"}"#;
const SLEEPING: &str = r#"{"id":"first","status":"sleeping"}"#;
const CREATE: &str = "POST /v1/instances";
const READ: &str = "GET /v1/instances/first";
const NEXT: (&str, &str) = (
    "GET /v1/instances/second",
    r#"{"id":"second","status":"sleeping"}"#,
);
#[test]
fn manual_and_start_prune_delete_only_the_aged_pool_then_create_again() {
    for scope in [None, Some(machine_scope())] {
        let d = tempfile::tempdir().unwrap();
        let (url, worker) = serve(vec![
            (CREATE, FIRST),
            (READ, SLEEPING),
            ("DELETE /v1/instances/first", ""),
            (CREATE, SECOND),
            NEXT,
        ]);
        let e = setup(d.path(), &url);
        let s = open(&e);
        let id = s.reach().unwrap().machine_id;
        s.release().unwrap();
        let opts = PruneOptions {
            now: Some(7_200_001),
            scope,
            daemon_live: Some(&|_| Liveness::Absent),
            ..Default::default()
        };
        let result = prune_pools(e.clone(), opts, |_, _| {}).unwrap();
        assert!(
            matches!(
                result.outcomes.as_slice(),
                [(
                    _,
                    Outcome::Released(PruneCause::Evicted { why: Why::Age, .. })
                )]
            ),
            "{result:?}"
        );
        assert!(cloud::rows(d.path()).is_empty());
        let again = open(&e);
        assert_ne!(again.reach().unwrap().machine_id, id);
        again.release().unwrap();
        worker.join().unwrap();
    }
}
#[test]
fn deleting_is_not_reused_and_a_missing_claim_is_replaced() {
    for deleting in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let mut steps = vec![(CREATE, FIRST), (READ, SLEEPING)];
        if !deleting {
            steps.push((READ, "missing"))
        }
        steps.extend([(CREATE, SECOND), NEXT]);
        let (url, worker) = serve(steps);
        let e = setup(d.path(), &url);
        let s = open(&e);
        s.reach().unwrap();
        s.release().unwrap();
        if deleting {
            Registry::new(&registry_path(&e))
                .change(|rows| rows[0].status = MachineStatus::Deleting)
                .unwrap()
        }
        let again = open(&e);
        assert_eq!(again.reach().unwrap().machine_id, "agent37:eu:vm:second");
        again.release().unwrap();
        assert_eq!(cloud::rows(d.path()).len(), if deleting { 2 } else { 1 });
        worker.join().unwrap();
    }
}
#[test]
fn keep_caps_are_per_pool_and_orphans_are_reported_but_kept() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let e = env(d);
    let path = pools_settings_path(&e);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path,r#"{"pools":{"a":{"provider":"command","providerConfig":{"acquire":["/bin/false"]},"keep":1},"b":{"provider":"command","providerConfig":{"acquire":["/bin/false"]},"keep":1}}}"#).unwrap();
    let s = cloud::start(cloud::managed(d, "wt"));
    s.reach().unwrap();
    s.release().unwrap();
    let db = registry_path(&e);
    Registry::new(&db)
        .change(|rows| {
            let base = rows.pop().unwrap();
            for (i, pool) in ["a", "a", "b", "b", "orphan"].iter().enumerate() {
                let mut m = base.clone();
                m.pool = Some((*pool).into());
                m.id = format!("cmd:{i}").into();
                m.detached_at = Some(i as f64);
                rows.push(m);
            }
        })
        .unwrap();
    let result = prune_pools(
        e,
        PruneOptions {
            now: Some(10),
            ..Default::default()
        },
        |_, _| {},
    )
    .unwrap();
    assert_eq!(result.evicted, 2, "{result:?}");
    assert!(
        result
            .outcomes
            .iter()
            .any(|(_, o)| matches!(o,Outcome::Kept(s) if s.to_string().contains("orphaned")))
    );
    assert_eq!(
        cloud::rows(d)
            .iter()
            .map(|m| m.id.to_string())
            .collect::<Vec<_>>(),
        ["cmd:1", "cmd:3", "cmd:4"]
    );
}
