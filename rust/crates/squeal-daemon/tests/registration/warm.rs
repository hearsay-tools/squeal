use super::fixture::*;
use squeal_daemon::registration::Handle;
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, path::Path};

const PASS: &str = "import test from 'node:test';test('works',()=>{});";
const FAIL: &str = "import test from 'node:test';test('works',()=>{throw Error('red')});";

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

fn settled(h: &Handle) {
    wait(|| {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        files.len() == 2 && files.iter().all(|f| f.current)
    });
}

fn runs(repo: &Repo, root: &Path) -> i64 {
    repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM runs WHERE worktree_id=?",
            [id(root)],
            |r| r.get(0),
        )
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_sibling_inherits_without_a_run() {
    let repo = Repo::live(FAIL, true);
    let peer = repo.linked();
    for root in [&repo.root, &peer] {
        fs::write(root.join("y.test.mjs"), PASS).unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let root = pool.start(settings(&repo.root)).unwrap();
    settled(&root);
    let sibling = pool.start(settings(&peer)).unwrap();
    settled(&sibling);
    assert_eq!(runs(&repo, &peer), 0);
    let inherited: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM known_states s JOIN checks c ON s.check_id=c.id
             WHERE s.worktree_id=? AND c.kind='file' AND origin_kind='inherited'
             AND origin_worktree=? AND validity='current' AND origin_commit=commit_sha",
            [id(&peer), id(&repo.root)],
            |r| r.get(0),
        )
    });
    assert_eq!(inherited, 2);
    let saved = repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer)));
    assert_eq!(saved.len(), 2);
    assert_eq!(
        saved,
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&repo.root)))
    );
    for key in ["failure-keys", "failure-producers"] {
        let meta = |root: &Path| -> String {
            repo.read(|tx| {
                tx.query_row(
                    "SELECT value FROM meta WHERE key=?",
                    [format!("{key}:{}", id(root))],
                    |r| r.get(0),
                )
            })
        };
        assert_eq!(meta(&repo.root), meta(&peer));
    }
    assert!(!sibling.retire(end()).unwrap().failed);
    let restarted = pool.start(settings(&peer)).unwrap();
    settled(&restarted);
    assert_eq!(runs(&repo, &peer), 0);
    assert_eq!(
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer))),
        saved
    );
    assert!(!restarted.retire(end()).unwrap().failed);
    root.retire(end()).unwrap();
}
