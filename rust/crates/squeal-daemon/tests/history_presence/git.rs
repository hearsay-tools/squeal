use super::*;
use crate::hook_presence::git_stub::{HEAD, Stub};
use squeal_daemon::hook_presence::Git;

#[test]
fn scoped_git_outside_private_authority_and_legacy_compare_inside_it() {
    if crate::isolate_handoff() {
        return;
    }
    let (_dir, s, root) = fixture();
    let stub = Stub::new(root.parent().unwrap());
    let mut settings = settings(&root);
    settings.git = stub.path.clone();
    let git = Git {
        scratch: &s,
        settings: &settings,
    };
    let id = worktree_id(root.to_str().unwrap());
    let store = |raw: &'static str| {
        let _guard = ServerGuard::acquire(&s).unwrap();
        let w = Writers::open(&s).unwrap();
        let key = format!("daemon-stopped:{id}");
        write(&w, move |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
                (&key, raw),
            )
        });
        w.close().unwrap();
    };
    store(r#"{"at":5,"tree":"old"}"#);
    assert_eq!(git.clean_head(end()).unwrap().as_deref(), Some(HEAD));
    fs::write(root.join("test file"), "yes").unwrap();
    assert!(git.clean_head(end()).unwrap().is_none());
    assert_eq!(stub.log(), "clean\nhead\ndirty\n");
    let commit = |change| {
        let guard = ServerGuard::acquire(&s)?;
        let w = Writers::open(&s)?;
        let result = History::private(&s, &root, &guard, 11, end())?
            .commit_legacy(change, &w.writer(StoreKind::Main));
        w.close()?;
        result
    };
    assert_eq!(git.preflight(10, end(), commit).unwrap(), Decision::Open);
    store(r#"{"at":5,"tree":"old"}"#);
    assert!(
        git.preflight(10, end(), |change| {
            store(UNTIL);
            commit(change)
        })
        .is_err()
    );
    assert_eq!(
        git.preflight(11, end(), |_| panic!()).unwrap(),
        Decision::Stopped { until_start: true }
    );
    assert_eq!(stub.log(), "clean\nhead\ndirty\nhead\ndirty\nhead\ndirty\n");
}

#[test]
fn git_uses_and_removes_only_its_own_temp_even_on_error() {
    let (_dir, s, root) = fixture();
    let mut settings = settings(&root);
    settings.git = root.parent().unwrap().join("git");
    fs::write(&settings.git, "#!/bin/sh\n[ \"$HOME\" = \"${PWD%/*}\" ] || exit 1\nprintf '%s' \"$TMPDIR\" > ../observed\nexit 1\n").unwrap();
    fs::set_permissions(&settings.git, fs::Permissions::from_mode(0o700)).unwrap();
    let git = Git {
        scratch: &s,
        settings: &settings,
    };
    let observed = root.parent().unwrap().join("observed");
    let temp = || {
        let path = PathBuf::from(fs::read_to_string(&observed).unwrap());
        assert_eq!(path.parent(), s.socket().unwrap().parent());
        assert!(!path.exists());
        path
    };
    assert!(git.clean_head(end()).unwrap().is_none());
    let first = temp();
    let path = mark(&s, &root, r#"{"at":1,"tree":"old"}"#);
    assert_eq!(
        git.preflight(10, end(), |_| panic!()).unwrap(),
        Decision::Stopped { until_start: false }
    );
    assert_ne!(first, temp());
    fs::remove_file(path).unwrap();
}
