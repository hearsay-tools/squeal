//! 032-1172: the boundary is the worktree, not Node's search path.
use crate::engine::*;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn waits_for_own_install_then_catches_up_without_an_edit() {
    let repo = Repo::live(
        "import test from 'node:test';import 'example';test('works',()=>{});",
        true,
    );
    let root = &repo.root;
    fs::write(
        root.join("package.json"),
        r#"{"dependencies":{"example":"2"}}"#,
    )
    .unwrap();
    let parent = root.parent().unwrap().join("node_modules");
    fs::create_dir_all(parent.join("example")).unwrap();
    fs::write(parent.join(".package-lock.json"), "{}").unwrap();
    fs::write(
        parent.join("example/index.js"),
        "throw Error('wrong install')",
    )
    .unwrap();
    let pool = owners(&repo);
    let handle = pool.start(settings(root)).unwrap();
    let first = handle.refresh(true, end()).unwrap();
    assert!(first.detail.unwrap().files.is_empty());
    assert_eq!(first.observation.hosts, 0);
    fs::write(parent.join("example/index.js"), "module.exports = 2;").unwrap();
    fs::remove_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(&parent, root.join("node_modules")).unwrap();
    wait(|| {
        handle
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.current)
    });
    assert_eq!(handle.last().unwrap().notifications, 0);
    assert!(!handle.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn removal_during_a_run_discards_the_reply_and_restores_the_edited_file() {
    let repo = Repo::live(
        r#"import test from 'node:test';
        import {appendFileSync, existsSync} from 'node:fs';
        test('reads', async () => {
          appendFileSync('../started','x');
          while (!existsSync('../go')) await new Promise(r=>setTimeout(r,10));
          await import('example');
        });"#,
        true,
    );
    let root = &repo.root;
    let outer = root.parent().unwrap();
    let modules = root.join("node_modules");
    fs::write(
        root.join("package.json"),
        r#"{"optionalDependencies":{"example":"2"}}"#,
    )
    .unwrap();
    fs::create_dir(modules.join("example")).unwrap();
    fs::write(modules.join("example/index.js"), "module.exports = 2;").unwrap();
    fs::write(modules.join(".package-lock.json"), "{}").unwrap();
    let pool = owners(&repo);
    let handle = pool.start(settings(root)).unwrap();
    wait(|| outer.join("started").exists());
    let pass = || {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(*) FROM results WHERE outcome='pass'",
                [],
                |r| r.get::<_, i64>(0),
            )
        })
    };
    let none = || {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(*) FROM results WHERE outcome='fail'",
                [],
                |r| r.get::<_, i64>(0),
            )
        })
    };
    fs::rename(&modules, outer.join("gone")).unwrap();
    fs::write(outer.join("go"), "").unwrap();
    wait(|| {
        handle
            .last()
            .is_ok_and(|o| o.awaiting_install && !o.running && o.hosts == 0)
    });
    assert_eq!((none(), pass()), (0, 0));
    fs::rename(outer.join("gone"), &modules).unwrap();
    wait(|| pass() > 0);
    // In-place empty with the lockfile still present. No edit after the restore.
    fs::rename(modules.join("example"), outer.join("gone")).unwrap();
    fs::write(
        root.join("x.test.mjs"),
        "import 'example';import test from 'node:test';test('again',()=>{});",
    )
    .unwrap();
    wait(|| {
        handle
            .last()
            .is_ok_and(|o| o.awaiting_install && o.hosts == 0)
    });
    let before = pass();
    fs::rename(outer.join("gone"), modules.join("example")).unwrap();
    wait(|| pass() > before);
    assert_eq!(none(), 0);
    assert_eq!(handle.last().unwrap().notifications, 0);
    assert!(!handle.retire(end()).unwrap().failed);
}
