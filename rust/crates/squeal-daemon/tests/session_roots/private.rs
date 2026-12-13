use super::{Fixture, dir, fs, js};
use squeal_daemon::session_roots::{MAX_ROOTS, SessionRoots};
use squeal_hooks::{Harness, shell::Roots};
use squeal_json::JsString;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

fn file(dir: &Path) -> PathBuf {
    let mut entries = fs::read_dir(dir).unwrap();
    let path = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    path
}

#[test]
fn private_directory_and_explicit_inputs_only() {
    let f = Fixture::new();
    let open =
        |dir: &Path| SessionRoots::new(dir, &f.root, Harness::Codex, &[(&f.root, &f.scratch)]);
    let alias = f.sessions.with_file_name("alias");
    symlink(&f.sessions, &alias).unwrap();
    for path in [
        alias,
        f.root.join(".git/squeal-dev"),
        dir(f.root.join(".git/squeal")),
        f.sessions.join("."),
        dir(f.sessions.join("squeal-sessions")),
        PathBuf::from("relative"),
    ] {
        assert!(open(&path).is_err());
    }
    let duplicate = (f.root.as_path(), &f.scratch);
    assert!(SessionRoots::new(&f.sessions, &f.root, Harness::ClaudeCode, &[duplicate; 2]).is_err());
    assert!(
        SessionRoots::new(
            &f.sessions,
            &f.root,
            Harness::ClaudeCode,
            &[duplicate; MAX_ROOTS + 1]
        )
        .is_err()
    );
    assert!(SessionRoots::new(&f.sessions, &f.root, Harness::Pi, &[duplicate]).is_err());
    assert!(
        SessionRoots::new(
            &f.sessions,
            Path::new("."),
            Harness::ClaudeCode,
            &[duplicate]
        )
        .is_err()
    );
    let mut routes = open(&f.sessions).unwrap();
    let at = routes.locate(&js(&f.root)).unwrap();
    fs::set_permissions(&f.sessions, fs::Permissions::from_mode(0o750)).unwrap();
    assert!(open(&f.sessions).is_err());
    routes.set(&"s".into(), &at);
    assert!(routes.take_error().is_some());
    assert!(routes.get(&"s".into()).is_none());
}

#[test]
fn rejects_renamed_parent_and_symlinked_ancestor_after_open() {
    let f = Fixture::new();
    let parent = dir(f.sessions.join("parent"));
    let child = dir(parent.join("routes"));
    let mut roots =
        SessionRoots::new(&child, &f.root, Harness::Codex, &[(&f.root, &f.scratch)]).unwrap();
    let at = roots.locate(&js(&f.root)).unwrap();
    roots.set(&"s".into(), &at);
    let moved = f.sessions.join("moved");
    fs::rename(&parent, &moved).unwrap();
    symlink(&moved, &parent).unwrap();
    assert!(roots.get(&"s".into()).is_none());
    roots.forget(&"s".into());
    assert!(file(&moved.join("routes")).is_file());
    fs::remove_file(&parent).unwrap();
    dir(parent);
    dir(child.clone());
    roots.set(&"s".into(), &at);
    assert_eq!(fs::read_dir(child).unwrap().count(), 0);
}

#[test]
fn key_and_file_validation_never_truncate_or_follow_a_link() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let at = routes.locate(&js(&f.root)).unwrap();
    let key = JsString::from("../../../session-name\0child-name");
    routes.set(&key, &at);
    let path = file(&f.sessions);
    assert_eq!(
        path.metadata().unwrap().permissions().mode() & 0o7777,
        0o600
    );
    assert!(!path.to_str().unwrap().contains("session-name"));
    let saved = fs::read(&path).unwrap();
    assert!(!saved.windows(12).any(|s| s == b"session-name"));
    let target = f.sessions.with_file_name("target");
    fs::rename(&path, &target).unwrap();
    for hard in [true, false] {
        if hard {
            fs::hard_link(&target, &path).unwrap();
        } else {
            symlink(&target, &path).unwrap();
        }
        assert!(routes.get(&key).is_none());
        routes.set(&key, &at);
        routes.forget(&key);
        assert!(path.symlink_metadata().is_ok());
        assert_eq!(fs::read(&target).unwrap(), saved);
        fs::remove_file(&path).unwrap();
    }
    fs::rename(&target, &path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(routes.get(&key).is_none());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(routes.get(&key).is_some());
    let mut changed = saved;
    changed[64] ^= 1;
    for bad in [vec![], changed, vec![0; 65536 + 65]] {
        fs::write(&path, &bad).unwrap();
        routes.set(&key, &at);
        routes.forget(&key);
        assert!(routes.get(&key).is_none());
        assert_eq!(fs::read(&path).unwrap(), bad);
    }
}

#[test]
fn no_lossy_keys_or_cross_harness_reuse() {
    let f = Fixture::new();
    let mut roots = f.open(&f.root);
    let at = roots.locate(&js(&f.root)).unwrap();
    for key in [
        "".into(),
        "x\ny".into(),
        "a\0main".into(),
        "a\0".into(),
        "a\0b\0c".into(),
        JsString::from_utf16(vec![0xd800]),
        "a".repeat(1025).into(),
    ] {
        roots.set(&key, &at);
        assert!(roots.get(&key).is_none());
    }
    assert_eq!(fs::read_dir(&f.sessions).unwrap().count(), 0);
    let key = JsString::from("s");
    roots.set(&key, &at);
    let mut codex = SessionRoots::new(
        &f.sessions,
        &f.root,
        Harness::Codex,
        &[(&f.root, &f.scratch)],
    )
    .unwrap();
    assert!(codex.get(&key).is_none());
    codex.forget(&key);
    assert!(roots.get(&key).is_some());
    let link = f.root.join("alias");
    symlink(&f.linked, &link).unwrap();
    assert!(roots.locate(&js(&link)).is_none());
    assert!(roots.locate(&"x\0/..".into()).is_none());
    assert!(roots.locate(&JsString::from_utf16(vec![0xd800])).is_none());
}

#[test]
fn a_database_directory_is_not_a_session_directory_even_if_private() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let at = routes.locate(&js(&f.root)).unwrap();
    for kind in squeal_store::StoreKind::ALL {
        let db = f.sessions.join(kind.file_name());
        fs::write(&db, "unrelated").unwrap();
        assert!(SessionRoots::new(&f.sessions, &f.root, Harness::Codex, &[]).is_err());
        routes.set(&"s".into(), &at);
        assert!(routes.take_error().is_some());
        assert_eq!(file(&f.sessions), db);
        fs::remove_file(db).unwrap();
    }
}
