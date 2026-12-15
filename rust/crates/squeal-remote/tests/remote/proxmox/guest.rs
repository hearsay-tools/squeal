use super::mock::Mock;
use squeal_json::{Value, array, object};
use squeal_remote::{
    provider::{MachineRecord, MachineRequest, RemoteMachineProvider},
    providers::{
        bootstrap::BootstrapDeadlines,
        proxmox::{ProxmoxApi, ProxmoxProvider, ProxmoxTiming},
    },
    registry::with_defaults,
};
use squeal_worktree::WorktreeEnv;
use std::{fs, os::unix::fs::PermissionsExt};

pub fn fast() -> impl RemoteMachineProvider {
    ProxmoxProvider::with_timing(ProxmoxTiming {
        call_ms: 3000,
        qemu_ip_ms: 2500,
        lxc_ip_ms: 2500,
        ip_poll_ms: (2, 10),
        ssh_poll_ms: (5, 20),
        clone_jitter_ms: (1, 3),
        retry_jitter_ms: (1, 3),
        task_poll_ms: (2, 15),
        task_limit_ms: 3000,
        bootstrap: BootstrapDeadlines {
            ssh_ms: 3000,
            node_ms: 5000,
            bundle_ms: 10000,
        },
        ..Default::default()
    })
}

pub fn answer(r: &str) -> String {
    let path = r.split_whitespace().nth(1).unwrap();
    let data = if path.contains("/cluster/nextid") {
        path.split_once("?vmid=").map_or("100", |(_, id)| id)
    } else if path.contains("/tasks/") {
        r#"{"status":"stopped","exitstatus":"OK"}"#
    } else if path.contains("/pools/") {
        r#"{"members":[{"type":"qemu","vmid":100},{"type":"lxc","vmid":100}]}"#
    } else if !r.starts_with("GET ") {
        r#""UPID:pve2:test""#
    } else if path.ends_with("/status/current") {
        r#"{"status":"running"}"#
    } else if path.ends_with("/config") {
        r#"{"rootfs":"size=8G","boot":"order=net0;scsi1","net0":"name=eth0","scsi1":"vm,size=8G"}"#
    } else if path.ends_with("/interfaces") {
        r#"[{"name":"eth0","inet":"10.0.0.5/24"}]"#
    } else if path.ends_with("/network-get-interfaces") {
        r#"{"result":[{"name":"ens18","ip-addresses":[{"ip-address":"10.0.0.5"}]}]}"#
    } else if path.ends_with("/lxc") {
        r#"[{"name":"tpl","template":1,"vmid":900}]"#
    } else {
        panic!("unexpected path: {path}")
    };
    Mock::ok(data)
}

pub fn writes(p: &Mock) -> Vec<String> {
    p.received()
        .into_iter()
        .filter(|r| !r.starts_with("GET "))
        .collect()
}

pub fn login(p: &Mock) -> WorktreeEnv {
    let root = p.dir.path();
    fs::create_dir(root.join("remote")).unwrap();
    let script = |name: &str, text: &str| {
        let file = root.join(name);
        fs::write(&file, format!("#!/bin/sh\n{text}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    };
    script("node", "echo v99.1.2");
    script(
        "ssh",
        r#"printf '%s\n' "$@" >> "$HOME/args"
for cmd do :; done
cd "$HOME/remote" || exit 1
HOME=$PWD exec /bin/sh -c "$cmd""#,
    );
    p.vars(&[
        ("PROXMOX_TOKEN_SECRET", "FAKEsecret"),
        ("PATH", &format!("{}:/usr/bin:/bin", root.display())),
        ("XDG_STATE_HOME", root.to_str().unwrap()),
    ])
}

pub fn request(env: &WorktreeEnv) -> MachineRequest<'_> {
    MachineRequest {
        repository_key: "repo1",
        worktree_id: "wt",
        common_dir: env.root(),
        remote_urls: &[],
        node_version: "v99.1.2",
        log: &|_| {},
        env,
        cancelled: None,
        claimed: None,
        pool: None,
        slot_index: None,
    }
}

pub fn record(p: &Mock, env: &WorktreeEnv, kind: &str) -> MachineRecord {
    let mut c = p.config();
    c.insert("guestType", kind);
    let api = ProxmoxApi::new(&c, env).unwrap();
    let guest = api.guest(100).unwrap();
    fs::write(&guest.known_hosts_path, "key").unwrap();
    with_defaults(&object!{
        "id"=>guest.id(),"provider"=>"proxmox","repositoryKey"=>"repo1","worktreeRoot"=>env.root().to_str().unwrap(),"worktreeId"=>"wt",
        "destination"=>"ubuntu@10.0.0.4","sshArgs"=>array![],"places"=>object!{"node"=>"node","cache"=>"cache"},"capabilities"=>object!{},
        "status"=>"sleeping","state"=>guest.value(),"lease"=>Value::Null,"createdAt"=>1,"lastUsedAt"=>2
    }).unwrap()
}
