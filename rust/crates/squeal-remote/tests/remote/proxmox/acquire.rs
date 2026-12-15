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
