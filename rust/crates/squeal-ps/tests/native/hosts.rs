use super::{TempDir, common, fixture, process, snapshot};
use squeal_ps::PsSource;
use squeal_ps::model::processes::attribute;
use squeal_ps::model::types::ProcessOwner;

#[test]
fn local_and_ssh_hosts_and_workers_belong_only_to_their_native_parent() {
    let tmp = TempDir::new("children");
    let base = tmp.path();
    let (source, _) = fixture(base);
    process(
        base,
        1,
        0,
        "squeal",
        &["squeal", "--serve-live", "/repo/.git"],
    );
    process(
        base,
        2,
        1,
        "node",
        &["node", "/dist/cli/runner-host.mjs", "--runner", "vitest"],
    );
    process(
        base,
        3,
        1,
        "ssh",
        &[
            "ssh",
            "test-host",
            "node cli.mjs runner-host /work --runner jest --tree",
        ],
    );
    process(
        base,
        4,
        2,
        "node",
        &["node", "/vitest/dist/workers/forks.js"],
    );
    process(base, 5, 4, "worker", &["worker"]);
    process(
        base,
        6,
        1,
        "pytest",
        &["pytest", "--basetemp=/tmp/t", "test.py"],
    );
    process(base, 7, 1, "git", &["git", "status"]);
    process(base, 8, 0, "node", &["node", "--test", "unrelated.js"]);
    process(
        base,
        9,
        0,
        "node",
        &["node", "squeal.mjs", "daemon", "/other"],
    );
    process(base, 10, 9, "node", &["node", "--test", "unmarked.js"]);
    let table = source.process_table(None, None).unwrap();
    let owners = [(1., true), (9., false)].map(|(pid, native)| ProcessOwner {
        pid,
        native,
        token: None,
        tiers: vec![],
    });
    let result = attribute(&source, &table, &owners);
    let hosts = result.hosts.unwrap();
    assert_eq!(hosts.len(), 2);
    assert!(hosts.iter().all(|h| h.daemon_pid == 1.));
    assert!(
        hosts
            .iter()
            .any(|h| h.pid == 2. && h.runner.as_deref() == Some("vitest") && h.target.is_none())
    );
    assert!(hosts.iter().any(|h| h.pid == 3.
        && h.target.as_deref() == Some("test-host")
        && h.runner.as_deref() == Some("jest")));
    let [vitest, pytest] = result.processes.as_slice() else {
        panic!("{:?}", result.processes)
    };
    assert_eq!(
        (vitest.pid, vitest.daemon_pid, vitest.runner.as_deref()),
        (4., 1., Some("vitest"))
    );
    assert_eq!(vitest.descendants, [5.]);
    assert_eq!(
        (pytest.pid, pytest.daemon_pid, pytest.runner.as_deref()),
        (6., 1., Some("pytest"))
    );
}

#[test]
fn darwin_native_ssh_hosts_include_nice_and_count_only_host_memory() {
    let tmp = TempDir::new("remote");
    let (linux, places) = fixture(tmp.path());
    let ssh = "ssh -T -o BatchMode=yes -o ControlMaster=auto";
    let base = "node --disable-warning=ExperimentalWarning '/cli path/main.mjs' runner-host '/work tree' --runner jest --tree";
    let identity = |path: &str| format!("ssh -T -o BatchMode=yes -i {path} -o IdentitiesOnly=yes");
    let key = identity("/tmp/Native - Home/id_rsa");
    let exec_key = identity("/tmp/my exec key");
    let if_key = identity("/tmp/my if key");
    let direct = format!("{ssh} test-host exec {base}");
    let nice = format!(
        "if command -v nice >/dev/null 2>&1; then exec nice -n 7 {base} --nice 7; else exec {base} --nice 7; fi"
    );
    let control = format!("{ssh} other echo {base}");
    let source = common::darwin::native_with_children(
        places.uid,
        "squeal --serve-live /repo/.git",
        None,
        &[
            &direct,
            &format!("{ssh} nice-host {nice}"),
            &format!("{key} dev@box exec {base}"),
            &format!("{key} dev@box {nice}"),
            &format!("{exec_key} dev@box exec {base}"),
            &format!("{exec_key} dev@box {nice}"),
            &format!("{if_key} dev@box exec {base}"),
            &format!("{if_key} dev@box {nice}"),
            &format!(
                "ssh -T -o BatchMode=yes -o UserKnownHostsFile=my exec hosts -i my key -o IdentitiesOnly=yes proxmox exec {base}"
            ),
            &control,
            &format!("{key} other echo exec {base}"),
            &format!("{key} other echo {nice}"),
            &format!("ssh -T -o BatchMode=yes -i key other echo exec {base}"),
            &format!("ssh -T -o BatchMode=yes -i key other echo -p 123 hello exec {base}"),
            &format!("ssh -T -o BatchMode=yes -i key other echo -n hello exec {base}"),
            &format!(
                "ssh -T -o BatchMode=yes -i key other echo -o ControlMaster=auto hello exec {base}"
            ),
            &format!("ssh -T -o BatchMode=yes -F config other echo -p 123 hello exec {base}"),
            &format!("{key} other echo runner-host --runner jest --tree"),
            &format!("{ssh} other echo exec {base}"),
            "ssh -T -o BatchMode=yes other exec node --version",
        ],
    );
    let snap = snapshot(&source, &places);
    let row = &snap.repositories[0].daemons[0];
    let hosts = row.hosts.as_ref().expect("SSH hosts");
    assert_eq!(
        hosts
            .iter()
            .map(|h| (h.pid, h.target.as_deref()))
            .collect::<Vec<_>>(),
        [
            (43., Some("test-host")),
            (44., Some("nice-host")),
            (45., Some("dev@box")),
            (46., Some("dev@box")),
            (47., Some("dev@box")),
            (48., Some("dev@box")),
            (49., Some("dev@box")),
            (50., Some("dev@box")),
            (51., Some("proxmox")),
        ]
    );
    for host in hosts {
        assert_eq!(host.runner.as_deref(), Some("jest"));
        assert_eq!(host.cost.private_bytes, Some(512. * 1024.));
    }
    assert_eq!(snap.squeal.private_bytes, Some((1024. + 9. * 512.) * 1024.));
    process(
        tmp.path(),
        43,
        42,
        "ssh",
        &direct.split(' ').collect::<Vec<_>>(),
    );
    let table = linux.process_table(None, None).unwrap();
    let owner = ProcessOwner {
        pid: 42.,
        native: true,
        token: None,
        tiers: vec![],
    };
    assert!(attribute(&linux, &table, &[owner]).hosts.is_none());
}
