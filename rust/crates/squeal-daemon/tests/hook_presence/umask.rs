//! 032-770: the stable release writes `.git/squeal` and its stop mark with
//! the mode that the umask leaves, 0775 and 0664 under Ubuntu's 002.
use super::*;

const LATER: &str = r#"{"at":10,"tree":"0000000000000000000000000000000000000000"}"#;

struct Stable {
    root: PathBuf,
    mark: PathBuf,
    scratch: Scratch,
    env: WorktreeEnv,
    _dir: tempfile::TempDir,
}

fn mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A clone that the stable used and stopped under `umask`.
fn stable(umask: u32, raw: &str) -> Stable {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let root = home.join("work");
    let locks = root.join(".git/squeal/locks");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]);
    fs::create_dir_all(&locks).unwrap();
    for dir in [&root, &root.join(".git"), locks.parent().unwrap(), &locks] {
        mode(dir, 0o777 & !umask);
    }
    let mark = locks.join(format!(
        "{}.sqlite.stopped",
        worktree_id(root.to_str().unwrap())
    ));
    fs::write(&mark, raw).unwrap();
    mode(&mark, 0o666 & !umask);
    // The locks that only this release has. It makes them itself.
    for name in ["store", "code", "lint"] {
        let db = root.join(format!(".git/squeal/{name}.sqlite"));
        fs::write(&db, "").unwrap();
        mode(&db, 0o644 & !umask);
    }
    Scratch::ensure_live(&root).unwrap();
    let scratch = Scratch::open_live_in(&root, Some(home)).unwrap();
    let env = environment(&root, Path::new("/usr/bin/git"));
    Stable {
        root,
        mark,
        scratch,
        env,
        _dir: dir,
    }
}

#[test]
fn a_stop_of_the_stable_holds_and_ends_with_the_next_edit_under_every_umask() {
    for umask in [0o002, 0o022, 0o027, 0o077] {
        let s = stable(umask, r#"{"at":10,"tree":null}"#);
        let held = |what| {
            let now = check(&s.scratch, &s.env);
            assert_eq!(now.ok(), Some(STOP), "umask {umask:03o}, {what}");
        };
        held("just stopped");
        held("again, now with the tree of the first look");
        fs::write(s.root.join("edited"), "abc").unwrap();
        assert_eq!(check(&s.scratch, &s.env).unwrap(), Decision::Open);
        assert!(!s.mark.exists(), "umask {umask:03o}");

        // The session starts after an edit: the first look ends the stop.
        let s = stable(umask, LATER);
        let now = check(&s.scratch, &s.env);
        assert_eq!(now.ok(), Some(Decision::Open), "umask {umask:03o}");
        assert!(!s.mark.exists(), "umask {umask:03o}");
    }
}

#[test]
fn a_stop_mark_that_no_umask_leaves_or_everybody_may_write_is_refused() {
    let s = stable(0o002, LATER);
    for wrong in [0o666, 0o662, 0o602, 0o755, 0o674, 0o4664, 0o1600] {
        mode(&s.mark, wrong);
        assert!(check(&s.scratch, &s.env).is_err(), "{wrong:04o}");
    }
    assert_eq!(fs::read_to_string(&s.mark).unwrap(), LATER);
}
