//! 032-649: a wait right after an edit whose result another worktree has.
use super::*;

#[test]
fn a_wait_ends_with_the_result_of_another_worktree() {
    let r = Repo::new();
    let peer = r.home.join("peer");
    let added = r
        .cmd("git")
        .args(["worktree", "add", "-q", "--detach"])
        .arg(&peer)
        .status()
        .unwrap();
    assert!(added.success());
    fs::create_dir(peer.join("node_modules")).unwrap();
    let wait = |root: &PathBuf| {
        let out = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(root)
            .args(["status", "--json", "--wait", "20000", "x.test.mjs"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap()
    };
    let runs = |root: &PathBuf| -> i64 {
        rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite"))
            .unwrap()
            .query_row(
                "SELECT count(*) FROM runs WHERE worktree_id=?",
                [squeal_store::layout::worktree_id_of_real_path(
                    root.to_str().unwrap(),
                )],
                |r| r.get(0),
            )
            .unwrap()
    };
    // The peer first, so that it has a result of its own.
    for root in [&peer, &r.root] {
        let started = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(root)
            .arg("start")
            .status()
            .unwrap();
        assert!(started.success());
        wait(root);
    }
    let before = runs(&peer);
    assert!(before > 0);
    for n in 0..3 {
        let text = format!("import test from 'node:test'; test('pass',()=>{{}});// {n}");
        for root in [&r.root, &peer] {
            fs::write(root.join("x.test.mjs"), &text).unwrap();
            let s = wait(root);
            assert_eq!(s["wait"]["outcome"], "settled", "{s:?}");
            assert_eq!(s["selection"]["result"], "pass", "{s:?}");
            let revision = s["selection"]["testFiles"][0]["state"].clone();
            assert_eq!(revision, "current", "{s:?}");
        }
    }
    assert_eq!(runs(&peer), before);
}
