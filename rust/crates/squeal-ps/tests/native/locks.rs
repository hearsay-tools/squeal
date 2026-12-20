use super::{TempDir, common, discover, fixture, process, snapshot};
use squeal_ps::PsSource;
use std::fs;
use std::os::unix::{fs::symlink, net::UnixListener};
use std::path::Path;

#[test]
fn darwin_staged_listener_needs_the_lock_and_a_published_sibling() {
    let tmp = TempDir::new_in(Path::new("/tmp"), "stage");
    let base = tmp.path();
    let (_, places) = fixture(base);
    let common = base.join("My Repo/.git");
    fs::create_dir_all(common.join("squeal")).unwrap();
    let path = common.join("squeal/daemon-lifetime.lock");
    let lock = fs::File::create(&path).unwrap();
    lock.try_lock().unwrap();
    let alias = base.join("alias");
    symlink(&common, &alias).unwrap();
    let alias = alias.join("squeal/daemon-lifetime.lock");
    let id = squeal_store::layout::clone_id_of(common.to_str().unwrap());
    let runtime = base.join("squeal");
    fs::create_dir(&runtime).unwrap();
    let stage = runtime.join("abcdef0123456789abcdef01");
    let socket = runtime.join(format!("squeal-{id}.sock"));
    let _listener = UnixListener::bind(&stage).unwrap();
    let cmd = format!(
        "/bin/squeal-beta --serve-live-inherited {}",
        common.display()
    );
    let files = |socket: &Path| {
        format!(
            "p42\nf4\ntREG\nn{}\nf5\ntunix\nn{}\n",
            path.display(),
            socket.display()
        )
    };
    let source = |output| common::darwin::native(places.uid, &cmd, output);
    let held = |output| source(output).lifetime_lock_held(42., &alias);
    assert_eq!(held(Some(files(&stage))), None);
    fs::rename(&stage, &socket).unwrap();
    assert_eq!(held(Some(files(&stage))), Some(true));
    assert_eq!(held(Some(files(&socket))), Some(true));
    assert_eq!(
        held(Some(files(&base.join(stage.file_name().unwrap())))),
        None
    );
    assert_eq!(held(Some(files(&runtime.join("bad")))), None);
    assert_eq!(held(Some(files(&stage).replace("tunix", "tREG"))), None);
    assert_eq!(
        held(Some(format!("p42\nf4\ntREG\nn{}\n", path.display()))),
        None
    );
    assert_eq!(held(None), None);
    let ps = source(Some(files(&stage)));
    let table = ps.process_table(None, None).unwrap();
    let found = discover(&ps, &table, &places, None);
    assert_eq!(found.sockets[0].daemon_pid, Some(42.));
    assert_eq!(found.daemons[0].holds_lock, Some(true));
    for root in [".", "My Repo"] {
        for wait in ["", " --await-lock 500"] {
            let cmd = format!("squeal daemon {root}{wait}");
            let source = common::darwin::native(places.uid, &cmd, Some(files(&stage)));
            let snap = snapshot(&source, &places);
            assert!(snap.files.is_empty(), "{cmd}: {:?}", snap.files);
            let repo = &snap.repositories[0];
            assert_eq!(repo.common_dir.as_deref(), common.to_str());
            assert_eq!(repo.daemons[0].pid, 42.);
            assert_eq!(repo.daemons[0].phase, "serving");
        }
    }
    // Even the same PID's evidence cannot turn a wrapper or another
    // clone's operand into the native command.
    for cmd in [
        format!("/usr/bin/env squeal --serve-live {}", common.display()),
        format!("/bin/sh -c squeal --serve-live {}", common.display()),
        format!("bin/My squeal --serve-live {}", common.display()),
        "bin/squeal-beta --serve-live /another/.git".to_owned(),
        "bin/squeal-beta daemon /another".to_owned(),
        "squeal --serve-live relative/.git".to_owned(),
        "squeal --serve-live-inherited relative/.git".to_owned(),
        "node squeal-beta daemon .".to_owned(),
        "/usr/bin/env squeal daemon .".to_owned(),
        "/bin/sh -c squeal daemon .".to_owned(),
    ] {
        let source = common::darwin::native(places.uid, &cmd, Some(files(&stage)));
        let table = source.process_table(None, None).unwrap();
        assert!(
            discover(&source, &table, &places, None).daemons.is_empty(),
            "{cmd}"
        );
    }
    lock.unlock().unwrap();
    let relative = common::darwin::native(places.uid, "squeal daemon .", Some(files(&stage)));
    assert_eq!(snapshot(&relative, &places).squeal.daemons, 0.);
    assert_eq!(held(Some(files(&stage))), Some(false));
    assert!(discover(&ps, &table, &places, None).daemons.is_empty());
    lock.try_lock().unwrap();
}

#[test]
fn relative_foreground_roots_need_positive_descriptor_proof() {
    let tmp = TempDir::new("renamed");
    let base = tmp.path();
    let (source, places) = fixture(base);
    let common = base.join("repo/.git");
    let lock = common.join("squeal/daemon-lifetime.lock");
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    fs::File::create(&lock).unwrap();
    fs::create_dir_all(base.join("proc/1/fd")).unwrap();
    fs::create_dir_all(base.join("proc/1/fdinfo")).unwrap();
    symlink(&lock, base.join("proc/1/fd/4")).unwrap();
    let key = source.file_key(&lock).unwrap();
    let flock = format!("1: FLOCK ADVISORY WRITE 1 {key} 0 EOF");
    fs::write(base.join("proc/locks"), &flock).unwrap();
    let locks = source.locks();
    let info = base.join("proc/1/fdinfo/4");
    for (exe, root) in [("/bin/squeal-beta", "."), ("squeal", "my repo")] {
        process(base, 1, 0, "squeal", &[exe, "daemon", root]);
        let table = source.process_table(None, None).unwrap();
        assert!(discover(&source, &table, &places, None).daemons.is_empty());
        fs::write(&info, "pos:\t0\n").unwrap();
        let open = discover(&source, &table, &places, locks.as_deref());
        assert!(open.daemons.is_empty());
        fs::write(&info, format!("lock:\t{flock}\n")).unwrap();
        let found = discover(&source, &table, &places, None);
        assert_eq!(found.daemons[0].common_dir.as_deref(), common.to_str());
        assert_eq!(found.daemons[0].holds_lock, Some(true));
        fs::remove_file(&info).unwrap();
    }
}
