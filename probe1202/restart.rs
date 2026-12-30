//! Review probe: the daemon is down while the folder returns.
use super::*;

const READS: &str = r#"{"1.test.mjs":[".tmp/a/src/file",".tmp/b/src/file","node_modules/pkg/lib/a.js","pack/node_modules/dep/index.js"]}"#;

fn set() -> Repo {
    let repo = repo();
    fs::write(repo.root.join(".gitignore"), "node_modules/\n.tmp/\n").unwrap();
    fs::create_dir_all(repo.root.join("pack")).unwrap();
    repo.fault_db()
        .execute("INSERT INTO meta(key,value) VALUES ('observed.app',?)", [READS])
        .unwrap();
    repo
}

fn put(repo: &Repo, name: &str) {
    let path = repo.root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "appeared").unwrap();
}

fn key(repo: &Repo, tree: &Tree<'_>) -> Option<String> {
    repo.read(|tx| {
        let sql = "SELECT key FROM test_file_keys WHERE worktree_id=? AND path='1.test.mjs'";
        tx.query_row(sql, [tree.id()], |r| r.get(0))
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn r1202_the_folder_returns_while_the_daemon_is_down() {
    let cases: [&[&str]; 4] = [
        &[],
        &[".tmp/b/src/file"],
        &["node_modules/pkg/lib/a.js"],
        &["pack/node_modules/dep/index.js"],
    ];
    for (n, names) in cases.into_iter().enumerate() {
        let repo = set();
        let mut own = Tree { repo: &repo, root: &repo.root, j: repo.start("own") };
        own.current();
        let before = key(&repo, &own).unwrap();
        own.j.retire().unwrap();
        names.iter().for_each(|name| put(&repo, name));
        let mut own = Tree { repo: &repo, root: &repo.root, j: repo.start("again") };
        own.current();
        own.proven();
        let warm = key(&repo, &own).unwrap();
        let other = set();
        names.iter().for_each(|name| put(&other, name));
        let mut cold = Tree { repo: &other, root: &other.root, j: other.start("cold") };
        cold.current();
        let fresh = key(&other, &cold).unwrap();
        println!("R1202 restart {n} moved={} same={}", before != warm, warm == fresh);
        assert_eq!(before != warm, !names.is_empty(), "{names:?}");
        assert_eq!(warm, fresh, "{names:?}");
        own.j.retire().unwrap();
        cold.j.retire().unwrap();
    }
}
