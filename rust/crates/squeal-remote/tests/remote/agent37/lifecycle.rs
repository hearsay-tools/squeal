use super::{config, env, executable, request, servers::api};
use squeal_remote::{
    provider::{MachineGone, ReleaseReason, RemoteMachineProvider, record_of},
    providers::agent37::Agent37Provider,
};
use std::sync::atomic::AtomicBool;
const UP: &str = r#"{"id":"vm1","status":"running","mount_path":"/root"}"#;
const DOWN: &str = r#"{"id":"vm1","status":"stopped"}"#;
#[test]
fn create_claim_reattach_sleep_wake_release_and_loss() {
    let dir = tempfile::tempdir().unwrap();
    executable(&dir.path().join("ssh"), "echo remote-node");
    let e = env(
        dir.path(),
        &[("A_KEY", "private"), ("P_ROUTE", "http://a:p@localhost:9")],
    );
    let (url, calls) = api(vec![
        (201, UP),
        (200, DOWN),
        (200, UP),
        (200, UP),
        (200, ""),
        (200, DOWN),
        (200, UP),
        (404, ""),
        (404, ""),
        (200, ""),
        (404, ""),
    ]);
    let mut c = config(&url);
    c.insert("apiKeyEnv", "A_KEY");
    c.insert("proxyEnv", "P_ROUTE");
    c.insert("sshKeyPath", "my key");
    c.insert("tunnelHostTemplate", "edge-{id}.test");
    let mut r = request(&e);
    let m = Agent37Provider.acquire(&r, &c).unwrap();
    assert_eq!(m.id(), "agent37:eu:vm:vm1");
    assert_eq!(m.ssh().destination, "root@vm1.agent37.app");
    let args = m.ssh().args.join(" ");
    assert!(args.contains(
        "remote-tunnel agent37 vm1 --api-key-env A_KEY --host edge-vm1.test --proxy-env P_ROUTE"
    ));
    assert!(!args.contains("private") && !args.contains("a:p"));
    assert!(args.contains("-i my key -o IdentitiesOnly=yes"));
    assert_eq!(m.git_current(), None);
    assert!(m.capabilities().ephemeral_host_key && m.capabilities().sleep_on_idle);
    let mut record = record_of(&*m, &r, 1, None);
    r.claimed = Some(&record);
    r.worktree_id = "other";
    let mut reused = Agent37Provider.acquire(&r, &c).unwrap();
    assert_eq!(reused.state(), m.state());
    assert_eq!(reused.places(), m.places());
    reused.release(ReleaseReason::Idle, None).unwrap();
    let mut again = Agent37Provider.reattach(&record, &c, &e);
    assert_eq!(again.ssh(), m.ssh());
    assert!(again.wake(None).unwrap().is_none());
    assert!(again.wake(None).unwrap_err().is::<MachineGone>());
    again.release(ReleaseReason::DaemonExit, None).unwrap();
    again.release(ReleaseReason::Unused, None).unwrap();
    again.release(ReleaseReason::WorktreeRemoved, None).unwrap();
    let seen = calls.join().unwrap();
    assert!(
        seen.iter()
            .all(|s| s.contains("Authorization: Bearer private\r\n"))
    );
    let body = squeal_json::parse(seen[0].split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body.get("idle_timeout_seconds").unwrap().to_string(), "600");
    assert_eq!(
        body.get("resources").unwrap().to_string(),
        r#"{"cpu":4,"memory":8,"disk":10}"#
    );
    assert!(
        body.get("name")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("squeal-")
    );
    assert_eq!(
        seen.iter()
            .map(|s| s
                .split_once(" HTTP/")
                .unwrap()
                .0
                .replace("/prefix/v1/instances", "@"))
            .collect::<Vec<_>>(),
        [
            "POST @",
            "GET @/vm1",
            "POST @/vm1/start",
            "GET @/vm1",
            "POST @/vm1/sleep",
            "GET @/vm1",
            "POST @/vm1/start",
            "GET @/vm1",
            "GET @/vm1",
            "DELETE @/vm1",
            "DELETE @/vm1"
        ]
    );
    record.state = None;
    assert!(
        Agent37Provider
            .reattach(&record, &c, &e)
            .sleep()
            .unwrap_err()
            .to_string()
            .contains("no Agent37 instance")
    );
}
#[test]
fn no_create_before_exit_and_no_abandoned_instance_on_bootstrap_failure() {
    let dir = tempfile::tempdir().unwrap();
    executable(&dir.path().join("ssh"), "exit 1");
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let mut r = request(&e);
    let (url, calls) = api(vec![(201, UP), (200, "")]);
    let c = config(&url);
    let stop = AtomicBool::new(true);
    r.cancelled = Some(&stop);
    assert!(
        Agent37Provider
            .acquire(&r, &c)
            .err()
            .unwrap()
            .to_string()
            .contains("Agent37 acquire stopped")
    );
    r.cancelled = None;
    assert!(Agent37Provider.acquire(&r, &c).is_err());
    assert!(calls.join().unwrap()[1].starts_with("DELETE /prefix/v1/instances/vm1 "));
}
#[test]
fn create_in_flight_survives_exit_to_obtain_the_id_for_delete() {
    use super::servers::{accept, answer};
    use std::{net::TcpListener, sync::atomic::Ordering};
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    let stop = AtomicBool::new(false);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let c = config(&format!("http://{}", listener.local_addr().unwrap()));
    let mut r = request(&e);
    r.cancelled = Some(&stop);
    let logs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = logs.clone();
    let log = move |line: &str| sink.lock().unwrap().push(line.to_owned());
    r.log = std::sync::Arc::new(log);
    std::thread::scope(|scope| {
        let server = scope.spawn(|| {
            let mut socket = accept(&listener);
            let mut byte = [0];
            assert_eq!(socket.peek(&mut byte).unwrap(), 1);
            stop.store(true, Ordering::Release);
            assert!(answer(&mut socket, 201, UP).starts_with("POST /v1/instances "));
            assert!(
                answer(&mut accept(&listener), 204, "").starts_with("DELETE /v1/instances/vm1 ")
            );
        });
        let error = Agent37Provider.acquire(&r, &c).err().unwrap();
        assert!(error.is::<squeal_remote::providers::bootstrap::BootstrapAborted>());
        server.join().unwrap();
    });
    assert_eq!(
        *logs.lock().unwrap(),
        ["Agent37 instance vm1 created after the daemon's exit began; deleted"]
    );
}
#[test]
fn abort_after_creation_deletes_fresh_but_not_claimed_disk() {
    use std::sync::atomic::Ordering;
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    executable(&dir.path().join("ssh"), "echo remote-node");
    let (url, job) = api(vec![(201, UP), (200, ""), (201, UP), (200, UP)]);
    let c = config(&url);
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let mut r = request(&e);
    r.cancelled = Some(&stop);
    let abort = stop.clone();
    r.log = std::sync::Arc::new(move |_| abort.store(true, Ordering::Release));
    assert!(Agent37Provider.acquire(&r, &c).is_err());
    stop.store(false, Ordering::Release);
    let first = Agent37Provider.acquire(&request(&e), &c).unwrap();
    let record = record_of(&*first, &r, 1, None);
    r.claimed = Some(&record);
    assert!(Agent37Provider.acquire(&r, &c).is_err());
    let calls = job.join().unwrap();
    assert!(calls[1].starts_with("DELETE "));
    assert!(calls[3].starts_with("GET "));
}
#[test]
fn legacy_claim_login_explicit_override_and_replacement_after_loss() {
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    executable(&dir.path().join("ssh"), "echo remote-node");
    let old = r#"{"id":"vm1","status":"running"}"#;
    let (url, job) = api(vec![
        (201, old),
        (200, old),
        (200, UP),
        (404, ""),
        (201, r#"{"id":"new","status":"running"}"#),
    ]);
    let mut c = config(&url);
    c.insert("proxy", false);
    let mut r = request(&e);
    let first = Agent37Provider.acquire(&r, &c).unwrap();
    let mut record = record_of(&*first, &r, 1, None);
    record.state = Some(
        squeal_json::object! {"instanceId"=>"vm1","region"=>"eu","type"=>"vm","bootstrap"=>"tree-sync"},
    );
    r.claimed = Some(&record);
    let kept = Agent37Provider.acquire(&r, &c).unwrap();
    assert_eq!(kept.state(), first.state());
    assert_eq!(kept.ssh().destination, "node@vm1.agent37.app");
    assert!(kept.ssh().args[1].ends_with(" --no-proxy"));
    let mut changed = c.clone();
    changed.insert("sshUser", "ubuntu");
    let m = Agent37Provider.acquire(&r, &changed).unwrap();
    assert_eq!(m.ssh().destination, "ubuntu@vm1.agent37.app");
    c.insert("template", "agent37-ubuntu@2");
    let fresh = Agent37Provider.acquire(&r, &c).unwrap();
    assert_eq!(fresh.ssh().destination, "root@new.agent37.app");
    assert!(job.join().unwrap()[4].starts_with("POST /prefix/v1/instances "));
}
