use super::{cloud::*, *};
use squeal_remote::lease::{Claimant, LEASE_TTL_MS, LeaseClock, Liveness, group_of};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    thread,
};

#[derive(Clone, Copy, PartialEq)]
enum Wake {
    Moved,
    Gone,
    Unreadable,
    ReadLoop,
}

#[test]
fn claimed_acquire_cannot_publish_over_a_foreign_lease() {
    handoff(false, Wake::Moved);
}
#[test]
fn retained_wake_cannot_retarget_a_foreign_lease() {
    handoff(true, Wake::Moved);
}
#[test]
fn retained_gone_cannot_forget_a_foreign_lease() {
    handoff(true, Wake::Gone);
}
#[test]
fn claimed_wake_preserves_unreadable_successor() {
    handoff(false, Wake::Unreadable);
}
#[test]
fn retained_wake_preserves_unreadable_successor() {
    handoff(true, Wake::Unreadable);
}
#[test]
fn injected_read_errors_preserve_both_handoffs_even_as_root() {
    for retained in [false, true] {
        handoff(retained, Wake::ReadLoop);
    }
}
fn handoff(retained: bool, wake: Wake) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let holder = |id| {
        let mut o = managed(d, id);
        o.now = Arc::new(|| 1);
        start(o)
    };
    let a = holder("a");
    let id = a.reach().unwrap().machine_id;
    let s = if retained {
        a.sleep().unwrap();
        a
    } else {
        a.release().unwrap();
        holder("b")
    };
    flag(d, "gate");
    if wake == Wake::Gone {
        flag(d, "gone");
    }
    let w = s.clone();
    let reach = thread::spawn(move || w.reach());
    until(|| calls(d).contains("wake"));
    let db_path = registry_path(&env(d));
    let db = Registry::new(&db_path);
    let successor = db
        .claim_lease(
            Claimant {
                group: group_of(&rows(d)[0]),
                worktree_id: "other",
                worktree_root: &d.join("other"),
            },
            LeaseClock {
                here: "another-scope",
                now: LEASE_TTL_MS + 2,
                daemon_live: &|_| Liveness::Unknown,
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(successor.id, id);
    let snapshot = rows(d);
    let before = calls(d);
    let bytes = fs::read(&db_path).unwrap();
    let inode = fs::metadata(&db_path).unwrap().ino();
    let saved = d.join("saved");
    if wake == Wake::Unreadable {
        fs::set_permissions(&db_path, fs::Permissions::from_mode(0o000)).unwrap();
    }
    if wake == Wake::ReadLoop || (wake == Wake::Unreadable && fs::read(&db_path).is_ok()) {
        // Privileged readers ignore 000. Inject ELOOP at the registry, not the lock.
        fs::rename(&db_path, &saved).unwrap();
        symlink(&db_path, &db_path).unwrap();
    } else if wake == Wake::Unreadable {
        assert_eq!(
            fs::read(&db_path).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }
    if matches!(wake, Wake::Unreadable | Wake::ReadLoop) {
        assert!(db.read().problem.is_some());
    }
    flag(d, "resume");
    let result = reach.join().unwrap();
    if saved.exists() {
        assert_eq!(fs::read_link(&db_path).unwrap(), db_path);
        fs::rename(saved, &db_path).unwrap();
    }
    fs::set_permissions(&db_path, fs::Permissions::from_mode(0o600)).unwrap();
    let after = rows(d);
    let unchanged = || {
        assert!(
            fs::read(&db_path).unwrap() == bytes,
            "successor bytes changed"
        );
        assert_eq!(
            fs::metadata(&db_path).unwrap().ino(),
            inode,
            "registry replaced"
        );
    };
    unchanged();
    s.release().unwrap();
    unchanged();
    assert!(result.is_err());
    assert_eq!(after, snapshot);
    assert_eq!(rows(d), snapshot);
    assert_eq!(calls(d), before);
}

#[test]
fn a_corrupt_registry_cannot_authorize_fresh_provisioning() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let path = registry_path(&env(d));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "invalid").unwrap();
    let share = start(managed(d, "a"));
    assert!(share.reach().is_err());
    share.release().unwrap();
    assert!(calls(d).is_empty());
    assert_eq!(fs::read(path).unwrap(), b"invalid");
}
