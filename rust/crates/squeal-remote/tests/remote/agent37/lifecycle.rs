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
