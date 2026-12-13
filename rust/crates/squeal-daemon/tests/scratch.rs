use rusqlite::Connection;
use squeal_daemon::scratch::Scratch;
use squeal_store::{StoreKind, layout};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    // This host's umask 002 would make even git metadata group writable.
    let output = Command::new("sh")
        .args(["-c", "umask 077; exec git \"$@\"", "git"])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn repo(tmp: &tempfile::TempDir, name: &str) -> PathBuf {
    let root = tmp.path().canonicalize().unwrap().join(name);
    fs::create_dir(&root).unwrap();
    mode(&root, 0o700);
    git(&root, &["init", "-q"]);
    root
}

#[test]
fn a_late_wal_alias_cannot_turn_a_validated_path_into_a_live_write() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, "main");
    let live = root.join(".git/squeal/store.sqlite");
    fs::create_dir(live.parent().unwrap()).unwrap();
    fs::write(&live, b"live").unwrap();
    mode(&live, 0o600);
    assert!(Scratch::open(&root).is_err());
    assert!(!root.join(".git/squeal-dev").exists());
    let scratch = Scratch::initialize(&root).unwrap();
    for kind in StoreKind::ALL {
        let db = scratch.database(kind).unwrap();
        assert_eq!(db, root.join(".git/squeal-dev").join(kind.file_name()));
        let writer = Connection::open(&db).unwrap();
        writer
            .execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE example (n);")
            .unwrap();
        assert!(db.with_extension("sqlite-wal").exists());
        let reader = Connection::open(scratch.database(kind).unwrap()).unwrap();
        reader.prepare("SELECT n FROM example").unwrap();
        drop(reader);
        drop(writer);
        for suffix in ["-wal", "-shm", "-journal"] {
            let sidecar = db.with_extension(format!("sqlite{suffix}"));
            fs::hard_link(&live, &sidecar).unwrap();
            assert!(scratch.database(kind).is_err());
            assert!(Scratch::open(&root).is_err());
            fs::remove_file(&sidecar).unwrap();
            symlink(&live, &sidecar).unwrap();
            assert!(scratch.database(kind).is_err());
            fs::remove_file(&sidecar).unwrap();
            fs::write(&sidecar, "").unwrap();
            mode(&sidecar, 0o640);
            assert!(scratch.database(kind).is_err());
            fs::remove_file(&sidecar).unwrap();
        }
    }
    assert_eq!(fs::read(live).unwrap(), b"live");
}

#[test]
fn linked_worktrees_share_a_single_address_not_a_forged_pointer_or_another_clone() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, &"x".repeat(128));
    git(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-qm",
            "first",
        ],
    );
    let linked = root.with_file_name("peer");
    git(
        &root,
        &["worktree", "add", "--detach", linked.to_str().unwrap()],
    );
    let a = Scratch::initialize(&linked).unwrap();
    let b = Scratch::open(&root).unwrap();
    a.validate_root(&root).unwrap();
    b.validate_root(&linked).unwrap();
    assert_eq!(
        a.clone_id(),
        layout::clone_id_of(root.join(".git").to_str().unwrap())
    );
    assert_eq!(a.socket().unwrap(), b.socket().unwrap());
    assert_eq!(a.launch_lock().unwrap(), b.launch_lock().unwrap());
    assert_eq!(a.lifetime_lock().unwrap(), b.lifetime_lock().unwrap());
    assert_ne!(a.launch_lock().unwrap(), a.lifetime_lock().unwrap());
    for kind in StoreKind::ALL {
        assert_eq!(a.database(kind).unwrap(), b.database(kind).unwrap());
    }
    let foreign = repo(&tmp, "foreign");
    let other = Scratch::initialize(&foreign).unwrap();
    assert_ne!(a.socket().unwrap(), other.socket().unwrap());
    assert_ne!(
        a.database(StoreKind::Code).unwrap(),
        other.database(StoreKind::Code).unwrap()
    );
    assert!(a.validate_root(&foreign).is_err());
    let forged = root.with_file_name("fake");
    fs::create_dir(&forged).unwrap();
    mode(&forged, 0o700);
    fs::copy(linked.join(".git"), forged.join(".git")).unwrap();
    assert!(Scratch::open(&forged).is_err());
    let alias = root.with_file_name("alias");
    symlink(&root, &alias).unwrap();
    assert!(Scratch::open(&alias).is_err());
    assert!(Scratch::open(&root.join(".")).is_err());
    assert!(Scratch::open(&root.join(".git")).is_err());
    let marker = ".git/squeal-dev/development-v1";
    fs::copy(root.join(marker), foreign.join(marker)).unwrap();
    assert!(Scratch::open(&foreign).is_err());
    assert!(other.socket().is_err());
}

#[test]
fn refuse_existing_directories_and_live_links_in_either_direction() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, "main");
    let live = root.join(".git/squeal");
    let dev = root.join(".git/squeal-dev");
    symlink(&dev, &live).unwrap();
    assert!(Scratch::initialize(&root).is_err());
    assert!(!dev.exists());
    fs::remove_file(&live).unwrap();
    fs::create_dir(&live).unwrap();
    symlink(&live, &dev).unwrap();
    assert!(Scratch::initialize(&root).is_err());
    assert_eq!(fs::read_dir(&live).unwrap().count(), 0);
    fs::remove_file(&dev).unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let db = scratch.database(StoreKind::Lint).unwrap();
    symlink(&db, live.join("code.sqlite-wal")).unwrap();
    assert!(scratch.database(StoreKind::Lint).is_err());
    fs::remove_file(live.join("code.sqlite-wal")).unwrap();
    fs::rename(&dev, root.join(".git/saved")).unwrap();
    fs::create_dir(&dev).unwrap();
    mode(&dev, 0o700);
    fs::write(&db, "unmarked").unwrap();
    assert!(Scratch::initialize(&root).is_err());
    assert!(Scratch::open(&root).is_err());
    assert_eq!(fs::read(db).unwrap(), b"unmarked");
}

#[test]
fn every_accessor_revalidates_permanent_files_and_parents() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, "main");
    let s = Scratch::initialize(&root).unwrap();
    let dir = root.join(".git/squeal-dev");
    let refused = || {
        assert!(s.launch_lock().is_err());
        assert!(s.lifetime_lock().is_err());
        assert!(s.database(StoreKind::Main).is_err());
        assert!(s.socket().is_err());
        assert!(Scratch::open(&root).is_err());
    };
    for path in [&dir, &root.join(".git"), &root] {
        mode(path, 0o770);
        refused();
        mode(path, 0o700);
    }
    let unknown = dir.join("store.sqlite.bak");
    fs::write(&unknown, "").unwrap();
    refused();
    fs::remove_file(unknown).unwrap();
    let redirect = root.join(".git/commondir");
    fs::write(&redirect, "../elsewhere").unwrap();
    refused();
    fs::remove_file(redirect).unwrap();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        mode(&path, 0o644);
        refused();
        mode(&path, 0o600);
        let backup = root.join("backup");
        fs::hard_link(&path, &backup).unwrap();
        refused();
        fs::remove_file(&backup).unwrap();
        fs::rename(&path, &backup).unwrap();
        symlink(&backup, &path).unwrap();
        refused();
        fs::remove_file(&path).unwrap();
        fs::rename(&backup, &path).unwrap();
        Scratch::open(&root).unwrap();
    }
    let db = s.database(StoreKind::Code).unwrap();
    fs::rename(&db, root.join("old")).unwrap();
    fs::write(&db, "").unwrap();
    mode(&db, 0o600);
    refused();
}

#[test]
fn socket_checks_type_and_mode_not_just_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, "main");
    let s = Scratch::initialize(&root).unwrap();
    let socket = s.socket().unwrap();
    assert!(socket.as_os_str().len() < 104);
    assert!(socket.ends_with(format!("squeal-{}.sock", s.clone_id())));
    assert_eq!(
        socket
            .parent()
            .unwrap()
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    let listener = UnixListener::bind(&socket).unwrap();
    mode(&socket, 0o600);
    assert_eq!(s.socket().unwrap(), socket);
    mode(&socket, 0o666);
    assert!(s.socket().is_err());
    drop(listener);
    fs::remove_file(&socket).unwrap();
    symlink(root.join("missing"), &socket).unwrap();
    assert!(s.socket().is_err());
    fs::remove_file(&socket).unwrap();
}

#[test]
fn an_older_writer_identity_is_not_opened_reused_or_upgraded() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo(&tmp, "main");
    let scratch = Scratch::initialize(&root).unwrap();
    let marker = root.join(".git/squeal-dev/development-v1");
    let identity = fs::read_to_string(&marker).unwrap();
    for version in [
        "squeal-dev-v1 ",
        "squeal-dev-v2 ",
        "squeal-dev-v3 ",
        "squeal-dev-v4 ",
    ] {
        let old = identity.replacen("squeal-dev-v5 ", version, 1);
        assert_ne!(old, identity);
        fs::write(&marker, &old).unwrap();
        assert!(Scratch::open(&root).is_err());
        assert!(scratch.lifetime_lock().is_err());
        assert!(scratch.database(StoreKind::Main).is_err());
        assert!(Scratch::initialize(&root).is_err());
        assert_eq!(fs::read_to_string(&marker).unwrap(), old);
    }
}
