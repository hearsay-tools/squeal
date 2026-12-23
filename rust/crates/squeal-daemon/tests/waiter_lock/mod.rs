use squeal_daemon::{
    consumers::{self, Key},
    scratch::Scratch,
    waiter_lock::{State, acquire, remove, state},
};
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

// Other fixture forks must not inherit a just-released flock before exec.
use crate::CHILDREN as SERIAL;

use crate::common::git;

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
}

fn key(root: &Path) -> Key {
    Key::new(
        &worktree_id_of_real_path(root.to_str().unwrap()),
        "s",
        "main",
    )
    .unwrap()
}

#[test]
fn grace_precedes_the_first_store_and_cleanup_spares_the_holder() {
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let k = key(&tmp.path().canonicalize().unwrap());
    assert_eq!(state(&scratch, &k).unwrap(), State::Absent);
    let first = acquire(&scratch, &k).unwrap().unwrap();
    remove(&scratch, &k).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    assert!(acquire(&scratch, &k).unwrap().is_none());
    first.release(false).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Free);
    acquire(&scratch, &k)
        .unwrap()
        .unwrap()
        .release(true)
        .unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Absent);
    assert!(!consumers::has_store(&scratch).unwrap());
}

mod process;

#[test]
fn untrusted_files_and_late_scratch_changes_never_admit_or_remove_a_waiter() {
    use squeal_keys::digest::sha256_hex;
    use std::os::unix::fs::symlink;
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let wt = worktree_id_of_real_path(root.to_str().unwrap());
    let k = Key::new(&wt, "../session", "agent").unwrap();
    let digest = sha256_hex(&[
        scratch.clone_id().as_bytes(),
        b"\0",
        wt.as_bytes(),
        b"\0../session\0agent",
    ]);
    let path = scratch
        .socket()
        .unwrap()
        .with_file_name(format!("waiter-{digest}.lock"));
    // The repo fixture and private socket directory may be on different devices.
    let unrelated = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    let target = unrelated.path();
    let reject = || {
        assert!(acquire(&scratch, &k).is_err());
        assert!(state(&scratch, &k).is_err());
        assert!(remove(&scratch, &k).is_err());
        assert!(path.symlink_metadata().is_ok());
    };
    symlink(target, &path).unwrap();
    reject();
    fs::remove_file(&path).unwrap();
    fs::hard_link(target, &path).unwrap();
    reject();
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    reject();
    fs::remove_dir(&path).unwrap();
    fs::write(&path, b"").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    reject();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&path, b"other").unwrap();
    reject();
    assert_eq!(fs::read(&path).unwrap(), b"other");
    fs::remove_file(&path).unwrap();
    let lock = acquire(&scratch, &k).unwrap().unwrap();
    // Even a regular private replacement must not be deleted on release.
    fs::remove_file(&path).unwrap();
    let next = acquire(&scratch, &k).unwrap().unwrap();
    assert!(lock.release(true).is_err());
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    next.release(true).unwrap();
    let lock = acquire(&scratch, &k).unwrap().unwrap();
    let unexpected = root.join(".git/squeal-dev/unexpected");
    fs::write(&unexpected, b"").unwrap();
    reject();
    assert!(lock.release(true).is_err());
    fs::remove_file(&unexpected).unwrap();
    remove(&scratch, &k).unwrap();
    assert!(!path.exists());
    assert!(!root.join(".git/squeal").exists());
    assert!(target.exists());
}

#[test]
fn late_cleanup_spares_the_successor_and_keys_include_session_and_agent() {
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let k = key(&root);
    let wt = &k.identity().worktree_id;
    let peer = Key::new(wt, "sm", "ain").unwrap();
    let agent = Key::new(wt, "s", "child").unwrap();
    let original = acquire(&scratch, &k).unwrap().unwrap();
    let other = acquire(&scratch, &peer).unwrap().unwrap();
    let child = acquire(&scratch, &agent).unwrap().unwrap();
    original.release(false).unwrap();
    let replacement = acquire(&scratch, &k).unwrap().unwrap();
    remove(&scratch, &k).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    replacement.release(true).unwrap();
    assert_eq!(state(&scratch, &peer).unwrap(), State::Held);
    assert_eq!(state(&scratch, &agent).unwrap(), State::Held);
    other.release(true).unwrap();
    child.release(true).unwrap();
}

// 032-466: the one-use notice is never a substitute for flock.
mod handoff {
    use super::*;
    use squeal_daemon::waiter_lock::{
        attempt, keep_going, now_ms, stopped, stopped_late, went_on, went_on_after_late_end,
    };
    use std::{ops::ControlFlow::Break, os::unix::fs::symlink, path::PathBuf, time::SystemTime};

    fn notice(s: &Scratch, k: &Key) -> PathBuf {
        let digest = squeal_keys::digest::sha256_hex(&[
            s.clone_id().as_bytes(),
            b"\0",
            k.identity().worktree_id.as_bytes(),
            b"\0s\0main",
        ]);
        s.socket()
            .unwrap()
            .with_file_name(format!("waiter-{digest}.notice"))
    }

    #[test]
    fn only_a_matching_contender_can_take_a_notice_once() {
        let _serial = SERIAL.lock().unwrap();
        let (dir, s) = fixture();
        let k = key(&dir.path().canonicalize().unwrap());
        let holder = acquire(&s, &k).unwrap().unwrap();
        let contend = || attempt(&s, &k).unwrap().continue_value().unwrap();
        let stale = contend();
        holder.notify(&[2; 32]).unwrap();
        // Still a real overlap if the notice predates the losing flock.
        let b = contend();
        let c = contend();
        drop(holder);
        assert_eq!(state(&s, &k).unwrap(), State::Free);
        assert!(matches!(stale.try_handoff(&[1; 32]), Ok(Break(None))));
        let (winner, _) = b
            .try_handoff(&[2; 32])
            .unwrap()
            .break_value()
            .unwrap()
            .unwrap();
        drop(winner);
        assert!(matches!(c.try_handoff(&[2; 32]), Ok(Break(None))));
        remove(&s, &k).unwrap();
    }

    #[test]
    fn intervening_winner_or_marker_removal_invalidates_the_notice() {
        let _serial = SERIAL.lock().unwrap();
        let (dir, s) = fixture();
        let k = key(&dir.path().canonicalize().unwrap());
        for depart in [false, true] {
            let holder = acquire(&s, &k).unwrap().unwrap();
            let delayed = attempt(&s, &k).unwrap().continue_value().unwrap();
            holder.notify(&[1; 32]).unwrap();
            holder.release(depart).unwrap();
            let winner = acquire(&s, &k).unwrap().unwrap();
            let path = notice(&s, &k);
            assert!(!path.exists());
            if depart {
                winner.notify(&[1; 32]).unwrap();
            }
            drop(winner);
            assert!(matches!(delayed.try_handoff(&[1; 32]), Ok(Break(None))));
            remove(&s, &k).unwrap();
            assert!(!path.exists());
        }
    }

    #[test]
    fn unsafe_notice_is_neither_a_grant_nor_a_write_target() {
        let _serial = SERIAL.lock().unwrap();
        let (dir, s) = fixture();
        let k = key(&dir.path().canonicalize().unwrap());
        let holder = acquire(&s, &k).unwrap().unwrap();
        let busy = attempt(&s, &k).unwrap().continue_value().unwrap();
        let path = notice(&s, &k);
        let target = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        symlink(target.path(), &path).unwrap();
        assert!(holder.notify(&[1; 32]).is_err());
        drop(holder);
        assert!(busy.try_handoff(&[1; 32]).is_err());
        assert!(path.is_symlink());
        fs::remove_file(&path).unwrap();
        fs::hard_link(target.path(), &path).unwrap();
        assert!(acquire(&s, &k).is_err());
        assert_eq!(fs::read(target.path()).unwrap(), b"");
        fs::remove_file(&path).unwrap();
        remove(&s, &k).unwrap();
    }

    /// 032-510. Never through a planted link, and gone with the session even
    /// if it never had a waiter.
    #[test]
    fn a_going_mark_proves_only_later_work_and_leaves_with_the_session() {
        let _serial = SERIAL.lock().unwrap();
        let (dir, s) = fixture();
        let k = key(&dir.path().canonicalize().unwrap());
        let path = notice(&s, &k).with_extension("going");
        let stop = now_ms();
        assert!(!went_on(&s, &k, stop).unwrap());
        keep_going(&s, &k).unwrap();
        assert!(went_on(&s, &k, stop).unwrap());
        assert!(!went_on(&s, &k, now_ms() + 1).unwrap());
        // Neither a clock set back nor a coarse file time hides the hook.
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        assert!(went_on(&s, &k, stop).unwrap());

        // Only the turn that ended late, until its next Stop.
        assert!(!went_on_after_late_end(&s, &k, 3));
        stopped(&s, &k, stop).unwrap();
        assert!(!went_on_after_late_end(&s, &k, 3));
        stopped_late(&s, &k, stop, 3).unwrap();
        assert!(went_on_after_late_end(&s, &k, 3));
        assert!(!went_on_after_late_end(&s, &k, 4));
        std::thread::sleep(std::time::Duration::from_millis(2));
        stopped(&s, &k, now_ms()).unwrap();
        assert!(!went_on_after_late_end(&s, &k, 3));
        // Nor does an older Stop move it back, whoever asks for it.
        stopped(&s, &k, stop).unwrap();
        assert!(!went_on_after_late_end(&s, &k, 3));
        stopped_late(&s, &k, stop, 3).unwrap();
        assert!(!went_on_after_late_end(&s, &k, 3));
        remove(&s, &k).unwrap();
        assert!(!path.exists());
        keep_going(&s, &k).unwrap();
        drop(acquire(&s, &k).unwrap().unwrap());
        remove(&s, &k).unwrap();
        assert!(!path.exists() && !path.with_extension("late").exists());

        let target = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        let written = target.as_file().metadata().unwrap().modified().unwrap();
        symlink(target.path(), &path).unwrap();
        assert!(keep_going(&s, &k).is_err());
        assert!(went_on(&s, &k, stop).is_err());
        let now = target.as_file().metadata().unwrap().modified().unwrap();
        assert_eq!(now, written);
        fs::remove_file(&path).unwrap();
    }
}
