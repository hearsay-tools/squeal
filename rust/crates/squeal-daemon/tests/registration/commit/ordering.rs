use super::*;
use std::{os::unix::fs::PermissionsExt, thread};

#[test]
#[ignore = "requires paired Node executables"]
fn stalled_initial_and_obsolete_update_keep_observation_order() {
    for updating in [false, true] {
        let repo = groups(false);
        let root = &repo.root;
        let home = root.parent().unwrap();
        let pool = owners(&repo);
        let mut setup = settings(root);
        setup.git = home.join("gate-git");
        fs::write(
            &setup.git,
            r#"#!/bin/sh
if [ "$1" = ls-tree ] && [ "$4" = --full-tree ] && [ -f ../armed ]; then
    echo "$5" >../entered
    n=0
    while [ ! -f ../resume ] && [ "$n" -lt 500 ]; do /bin/sleep .02; n=$((n+1)); done
fi
exec /usr/bin/git "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&setup.git, fs::Permissions::from_mode(0o700)).unwrap();
        let owner = pool.start(setup).unwrap();
        owner.refresh(false, end()).unwrap();
        if updating {
            fs::write(root.join("x.test.mjs"), BLOCK).unwrap();
            git(root, &["add", "."]);
        } else {
            fs::write(home.join("armed"), "").unwrap();
        }
        git(root, &["commit", "--allow-empty", "-qm", "a"]);
        let a = squeal_presence::read_git_head(root).unwrap().unwrap();
        let handle = owner.clone();
        let first = thread::spawn(move || handle.refresh(false, end()));
        if updating {
            wait(|| owner.temp().join("starts").exists());
            assert_eq!(latest(&repo)["tests"]["running"], 1);
            fs::write(home.join("armed"), "").unwrap();
            fs::write(owner.temp().join("go"), "").unwrap();
        }
        wait(|| fs::read_to_string(home.join("entered")).is_ok_and(|s| s.trim() == a));
        fs::write(root.join("edit.txt"), "b").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-qm", "b"]);
        let b = squeal_presence::read_git_head(root).unwrap().unwrap();
        wait(|| {
            repo.read(|tx| {
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM revisions WHERE head=?)",
                    [&b],
                    |r| r.get(0),
                )
            })
        });
        fs::write(home.join("resume"), "").unwrap();
        first.join().unwrap().unwrap();
        owner.refresh(false, end()).unwrap();
        let row = published(&repo);
        let rows = row["reports"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{row:?}");
        assert_eq!(rows[0]["commit"], b.as_str());
        assert_eq!(rows[0]["from"], a.as_str());
        assert_eq!(rows[1]["commit"], a.as_str());
        assert!(rows[1].get("waiting").is_none());
        assert!(rows[1].get("updated").is_none());
        owner.retire(end()).unwrap();
        assert_eq!(reports(&repo).unwrap()["seen"], b.as_str());
    }
}
