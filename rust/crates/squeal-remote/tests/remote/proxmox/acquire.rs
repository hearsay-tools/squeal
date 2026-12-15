use super::{
    guest::{answer, fast, login, record, request, writes},
    mock::Mock,
};
use squeal_remote::provider::{ReleaseReason, RemoteMachineProvider};
use std::fs;

#[test]
fn linked_vm_configure_key_resize_start_bootstrap_and_release() {
    let mut boot = true;
    let p = Mock::new(move |r| {
        if r.contains("network-get-interfaces") && std::mem::take(&mut boot) {
            return Mock::reply("500 agent not running", "");
        }
        answer(r)
    });
    let env = login(&p);
    fs::write(env.home().join("key.pub"), "ssh-ed25519 AAA+/= test@host\n").unwrap();
    let mut c = p.config();
    c.insert("cores", 4);
    c.insert("memoryMb", 4096);
    c.insert("diskGb", 20);
    c.insert("cpu", "host");
    c.insert("sshKeyPath", "~/key");
    c.insert("sshJumpHost", "jump");
    let mut m = fast().acquire(&request(&env), &c).unwrap();
    assert_eq!(m.id(), "proxmox:pve2:qemu:100");
    assert_eq!(m.ssh().destination, "ubuntu@10.0.0.5");
    assert!(
        m.ssh()
            .args
            .ends_with(&["IdentitiesOnly=yes".into(), "-J".into(), "jump".into()])
    );
    assert!(
        m.state().unwrap()["knownHostsPath"]
            .as_str()
            .unwrap()
            .ends_with("squeal/known-hosts/proxmox_pve2_qemu_100")
    );
    assert!(m.capabilities().ephemeral_host_key && m.capabilities().sleep_on_idle);
    assert_eq!(m.git_current(), None);
    m.release(ReleaseReason::WorktreeRemoved, None).unwrap();
    let requests = writes(&p);
    assert_eq!(requests.len(), 6);
    assert!(requests[0].contains("newid=100&name=squeal-"));
    assert!(requests[0].contains(
        "&pool=ci&full=0&description=squeal-managed%3A%20id%3Dproxmox%3Apve2%3Aqemu%3A100%20repo%3D"
    ));
    assert!(requests[1].ends_with("cores=4&memory=4096&cpu=host&ciuser=ubuntu&tags=squeal&sshkeys=ssh-ed25519%2520AAA%252B%252F%253D%2520test%2540host"));
    assert!(requests[2].ends_with("disk=scsi1&size=20G"));
    assert!(requests[3].contains("/status/start "));
    assert!(requests[4].contains("/status/stop "));
    assert!(requests[5].starts_with("DELETE /api2/json/nodes/pve2/qemu/100?purge=1 "));
    assert!(
        !fs::read_to_string(env.home().join("args"))
            .unwrap()
            .contains("FAKEsecret")
    );
}

#[test]
fn full_lxc_by_name_grows_only_smaller_disks() {
    for size in [4, 8, 20] {
        let p = Mock::new(answer);
        let env = login(&p);
        let mut c = p.config();
        c.insert("guestType", "lxc");
        c.insert("template", "tpl");
        c.insert("clone", "full");
        c.insert("storage", "store");
        c.insert("diskGb", size);
        let m = fast().acquire(&request(&env), &c).unwrap();
        assert_eq!(m.ssh().destination, "root@10.0.0.5");
        let calls = writes(&p);
        assert!(calls[0].starts_with("POST /api2/json/nodes/pve2/lxc/900/clone "));
        assert!(calls[0].contains("hostname=squeal-") && calls[0].contains("full=1&storage=store"));
        assert!(!calls[0].contains("tags="));
        assert!(calls[1].starts_with("PUT ") && calls[1].ends_with("\r\n\r\ntags=squeal"));
        assert_eq!(
            calls.iter().any(|r| r.ends_with("disk=rootfs&size=20G")),
            size > 8
        );
    }
}

#[test]
fn claimed_guest_never_deleted_when_wake_fails() {
    let p = Mock::new(|r| {
        if r.contains("/status/current") {
            Mock::reply("401 refused", "")
        } else {
            answer(r)
        }
    });
    let env = p.env();
    let claim = record(&p, &env, "qemu");
    let mut req = request(&env);
    req.claimed = Some(&claim);
    assert!(
        fast()
            .acquire(&req, &p.config())
            .err()
            .unwrap()
            .to_string()
            .contains("401")
    );
    assert!(writes(&p).is_empty());
}

#[test]
fn git_bundle_sent_once_then_reused_and_reattached_on_new_ip() {
    use squeal_remote::{
        provider::record_of,
        providers::{
            bootstrap::{local_git_state, remote_git_state},
            hook::{HookRun, run_hook},
        },
    };
    let mut moved = false;
    let p = Mock::new(move |r| {
        if r.contains("/status/suspend ") {
            moved = true;
        }
        if moved && r.contains("/current ") {
            return Mock::ok(r#"{"status":"stopped","lock":"suspended"}"#);
        }
        if moved && r.contains("network-get-interfaces") {
            return Mock::ok(
                r#"{"result":[{"name":"ens18","ip-addresses":[{"ip-address":"10.0.0.9"}]}]}"#,
            );
        }
        answer(r)
    });
    let env = login(&p);
    let git = |args: &[&str]| {
        let argv = std::iter::once("/usr/bin/git")
            .chain(args.iter().copied())
            .map(str::to_string)
            .collect::<Vec<_>>();
        run_hook(HookRun {
            name: "test git",
            argv: &argv,
            env: &env,
            vars: env.vars(),
            timeout_ms: 5000,
            cancelled: None,
            stdin: &[],
        })
        .unwrap();
    };
    git(&["init", "-q"]);
    git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "first",
        "--allow-empty",
    ]);
    let mut c = p.config();
    c.insert("bootstrap", "git-bundle");
    let logs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = logs.clone();
    let log = move |line: &str| sink.lock().unwrap().push(line.to_owned());
    let mut r = request(&env);
    r.log = std::sync::Arc::new(log);
    let mut first = fast().acquire(&r, &c).unwrap();
    assert!(first.capabilities().has_git_repository);
    assert_eq!(first.git_current(), Some(true));
    let tree = first.places().tree.as_ref().unwrap();
    assert_eq!(
        local_git_state(&env, None).unwrap(),
        remote_git_state(&env, first.ssh(), tree, Default::default(), None).unwrap()
    );
    git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "second",
        "--allow-empty",
    ]);
    crate::assert_git_retry(&mut *first, env.root(), &logs);
    let claim = record_of(&*first, &r, 1, None);
    first.sleep().unwrap();
    r.claimed = Some(&claim);
    let again = fast().acquire(&r, &c).unwrap();
    assert_eq!(again.ssh().destination, "ubuntu@10.0.0.9");
    assert_eq!(again.git_current(), Some(true));
    let logs = logs.lock().unwrap();
    assert_eq!(
        logs.iter()
            .filter(|s| s.contains("git history sent"))
            .count(),
        1
    );
    assert_eq!(
        logs.iter()
            .filter(|s| s.contains("certificate not verified"))
            .count(),
        2
    );
    assert!(logs.last().unwrap().ends_with("reused (stopped before)"));
    let mut reattached = fast().reattach(&claim, &c, &env);
    assert_eq!(reattached.git_current(), Some(false));
    assert_eq!(
        reattached.wake(None).unwrap().unwrap().destination,
        again.ssh().destination
    );
    assert_eq!(reattached.git_current(), Some(true));
    assert_eq!(
        writes(&p).iter().filter(|r| r.contains("/clone ")).count(),
        1
    );
}
