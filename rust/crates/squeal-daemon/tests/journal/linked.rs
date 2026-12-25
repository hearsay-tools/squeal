//! 032-613: status says that a link to a folder around the worktree is not
//! followed, once, and no longer than that link is there.
use super::*;
use squeal_daemon::journal::Journal;
use std::{fs, os::unix::fs::symlink, path::Path};

fn notes(repo: &Repo, id: &str) -> Option<String> {
    let key = format!("notes.{id}");
    repo.read(|tx| {
        let mut rows = tx.prepare("SELECT value FROM meta WHERE key=?")?;
        rows.query_map([&key], |r| r.get(0))?.next().transpose()
    })
}
fn write(at: &Path, name: &str, text: &str) {
    fs::create_dir_all(at).unwrap();
    fs::write(at.join(name), text).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_link_to_a_folder_around_the_worktree_has_one_note() {
    let repo = Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
        );
        write(root, "squeal.config.json", &policy);
        write(root, ".gitignore", "node_modules/\n");
        let test = "import test from 'node:test';test('works',()=>{});";
        write(root, "x.test.mjs", test);
        let modules = root.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        symlink("../..", modules.join("around")).unwrap();
        let lock = r#"{"packages":{"node_modules/around":{"resolved":"..","link":true}}}"#;
        write(&modules, ".package-lock.json", lock);
    });
    let current = |j: &Journal| {
        let c = j.engine().control();
        c.ready && !c.running && j.engine().status().files.iter().all(|f| f.current)
    };
    let mut j = repo.start("alpha");
    let id = j.engine().worktree().to_owned();
    drive(&mut j, |j| current(j) && notes(&repo, &id).is_some());
    let said = notes(&repo, &id);
    let note = said.clone().unwrap();
    assert!(
        note.contains("because node_modules/around is a link to a folder that holds this worktree"),
        "{note}"
    );
    j.retire().unwrap();

    let mut j = repo.start("beta");
    let steps = std::cell::Cell::new(0);
    drive(&mut j, |j| {
        steps.set(steps.get() + 1);
        current(j) && steps.get() > 150
    });
    assert_eq!(notes(&repo, &id), said, "the next start says nothing new");
    j.retire().unwrap();

    let modules = repo.root.join("node_modules");
    fs::remove_file(modules.join("around")).unwrap();
    write(&modules, ".package-lock.json", r#"{"packages":{}}"#);
    let mut j = repo.start("gamma");
    drive(&mut j, |j| current(j) && notes(&repo, &id).is_none());
    j.retire().unwrap();
}
