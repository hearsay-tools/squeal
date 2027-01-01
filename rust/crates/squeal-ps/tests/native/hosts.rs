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

/// 032-990: a process that left its parent still says whose it is.
#[test]
#[cfg(target_os = "linux")]
fn a_marked_process_belongs_to_the_native_daemon_of_its_mark() {
    let tmp = TempDir::new("marked");
    let base = tmp.path();
    let (source, _) = fixture(base);
    let serve = ["squeal", "--serve-live", "/repo/.git"];
    process(base, 12, 0, "squeal", &serve);
    let marks = [
        (20, "native-12-77-0123456789abcdef.1:vitest"),
        (21, "native-12-77-0123456789abcdef:jest#abc-3"),
        (22, "native-13-77-0123456789abcdef:jest#abc-4"),
    ];
    for (pid, mark) in marks {
        process(base, pid, 0, "node", &["node", "server.js"]);
        let environ = format!("A=b\0SQUEAL_DAEMON_CHILD={mark}\0");
        std::fs::write(base.join(format!("proc/{pid}/environ")), environ).unwrap();
    }
    let table = source.process_table(None, None).unwrap();
    let owner = ProcessOwner {
        pid: 12.,
        native: true,
        token: None,
        tiers: vec![],
    };
    let result = attribute(&source, &table, &[owner]);
    let [host, run] = result.processes.as_slice() else {
        panic!("{:?}", result.processes)
    };
    assert!(host.escaped && host.daemon_pid == 12. && run.daemon_pid == 12.);
    assert_eq!(
        (host.lane.as_deref(), &host.run_id),
        (Some("vitest"), &None)
    );
    assert_eq!(run.run_id.as_deref(), Some("abc-3"));
    // Its daemon is gone, so nothing ends it any more.
    assert_eq!(result.unowned.len(), 1);
    assert_eq!(result.unowned[0].pid, 22.);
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
            &format!(
                "ssh -T -o BatchMode=yes -F config other echo -o ControlMaster=auto hello exec {base}"
            ),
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

#[test]
fn darwin_multiplexed_ssh_hosts_keep_spaced_paths_and_memory() {
    let tmp = TempDir::new("multiplexed");
    let (_, places) = fixture(tmp.path());
    let multiplex = "-o ControlMaster=auto -o ControlPath=/tmp/squeal-ssh-0123456789abcdef -o ControlPersist=600";
    let alive = "-o ServerAliveInterval=10 -o ServerAliveCountMax=2";
    let base = "node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree";
    let nice = format!(
        "if command -v nice >/dev/null 2>&1; then exec nice -n 7 {base} --nice 7; else exec {base} --nice 7; fi"
    );
    let sample = |middle: &str| {
        let ssh = format!("ssh -T -o BatchMode=yes {middle}");
        let source = common::darwin::native_with_children(
            places.uid,
            "squeal --serve-live /repo/.git",
            None,
            &[&format!("{ssh} exec {base}"), &format!("{ssh} {nice}")],
        );
        snapshot(&source, &places)
    };
    for middle in [
        format!("-i /tmp/my_key {multiplex} dev@box"),
        format!("-i /tmp/my key {multiplex} dev@box"),
        format!("-i /tmp/my key -o IdentitiesOnly=yes {multiplex} dev@box"),
        format!("-i /tmp/my key -o IdentitiesOnly=yes -J jump {multiplex} dev@box"),
        "-i /tmp/my key -o IdentitiesOnly=yes -J jump dev@box".to_owned(),
        format!("-i /tmp/my exec key {multiplex} dev@box"),
        format!("-F /tmp/my config {multiplex} dev@box"),
        format!("{alive} -i /tmp/my exec key {multiplex} dev@box"),
        format!("{alive} -i /tmp/my key -o IdentitiesOnly=yes dev@box"),
        format!("-o UserKnownHostsFile=/tmp/my hosts {alive} -o LogLevel=ERROR dev@box"),
    ] {
        let snap = sample(&middle);
        assert_eq!(snap.squeal.private_bytes, Some(2_097_152.), "{middle}");
        let hosts = snap.repositories[0].daemons[0].hosts.as_ref().unwrap();
        assert_eq!(hosts.iter().map(|h| h.pid).collect::<Vec<_>>(), [43., 44.]);
        for host in hosts {
            assert_eq!(host.runner.as_deref(), Some("jest"));
            assert_eq!(host.target.as_deref(), Some("dev@box"));
            assert_eq!(host.cost.private_bytes, Some(512. * 1024.));
        }
    }
    for middle in [
        format!("-i key other echo {multiplex} -p 123 hello"),
        format!("-F config other echo {multiplex} -p 123 hello"),
        "-i key other echo -o IdentitiesOnly=yes -p 123 hello".to_owned(),
        "-i key other echo -o IdentitiesOnly=yes -J -p hello".to_owned(),
    ] {
        let snap = sample(&middle);
        let hosts = &snap.repositories[0].daemons[0].hosts;
        assert!(hosts.is_none(), "{middle}: {hosts:?}");
        assert_eq!(snap.squeal.private_bytes, Some(1_048_576.), "{middle}");
    }
}

#[test]
fn darwin_ssh_ignores_lookalike_multiplexing_options_in_remote_text() {
    let tmp = TempDir::new("multiplex-lookalikes");
    let (_, places) = fixture(tmp.path());
    let ssh = "ssh -T -o BatchMode=yes -i key other echo -o ControlMaster=auto";
    let base = "node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree";
    for (path, persist) in [
        ("tmp/squeal-ssh-0123456789abcdef", "600"),
        ("/tmp/not-squeal-ssh-0123456789abcdef", "600"),
        ("/tmp/squeal-ssh-0123456789abcde", "600"),
        ("/tmp/squeal-ssh-0123456789abcdeF", "600"),
        ("/tmp/squeal-ssh-0123456789abcdef", ""),
        ("/tmp/squeal-ssh-0123456789abcdef", "600s"),
    ] {
        let command =
            format!("{ssh} -o ControlPath={path} -o ControlPersist={persist} hello exec {base}");
        let source = common::darwin::native_with_children(
            places.uid,
            "squeal --serve-live /repo/.git",
            None,
            &[&command],
        );
        let snap = snapshot(&source, &places);
        assert!(snap.repositories[0].daemons[0].hosts.is_none(), "{command}");
        assert_eq!(snap.squeal.private_bytes, Some(1_048_576.));
    }
}
