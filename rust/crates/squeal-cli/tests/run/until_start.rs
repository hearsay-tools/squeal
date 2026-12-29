//! 032-1139: the right to queue a run is not the right to undo a stop.
use super::{CONFIG, Repo};
use squeal_daemon::{scratch::Scratch, socket};

fn held(r: &Repo) {
    let ask = |args: &[&str], expected| {
        let output = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        let text =
            String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(expected), "{args:?}: {text}");
        assert!(text.contains("squeal start"), "{args:?}: {text}");
        let status = r.json(&["status", "--json"], 0);
        assert_eq!(status["daemon"]["state"], "down", "{status:?}");
        assert_eq!(
            status["daemon"]["untilStart"].as_bool(),
            Some(true),
            "{status:?}"
        );
    };
    ask(&["run", "--all"], 1);
    ask(&["run", "suite"], 1);
    ask(&["run", "suite", "y.test.mjs"], 1);
    ask(&["run", "--all", "--force", "--wait", "5000"], 3);
    ask(&["run", "--fast", "--wait", "5000"], 3);
    ask(&["run", "suite", "--wait", "5000"], 3);
    ask(&["run", "suite", "y.test.mjs", "--wait", "5000"], 3);
    ask(&["run", "--slow", "--wait", "5000"], 1);
    r.cli(&["status", "--wait", "500", "x.test.mjs"], 3);
    assert_eq!(r.json(&["status", "--json"], 0)["daemon"]["state"], "down");
    assert_eq!(
        r.db()
            .query_row("SELECT count(*) FROM runs", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
}
fn repo() -> Repo {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    for name in ["y", "z"] {
        r.put(
            &format!("{name}.test.mjs"),
            "import test from 'node:test';test('works',()=>{});",
        );
    }
    r.cli(&["start"], 0);
    r.wait_for_status();
    r
}
#[test]
fn no_implicit_launch() {
    let r = repo();
    r.cli(&["stop", "--until-start"], 0);
    held(&r);
    let s = Scratch::open_live_in(&r.root, Some(r.root.parent().unwrap().into())).unwrap();
    assert!(!socket::listens(&s));
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "10000"], 0);
}
#[test]
fn a_sibling_cannot_reopen_the_stopped_worktree() {
    let r = repo();
    assert!(
        r.cmd("git")
            .args(["worktree", "add", "-q", "--detach", "../b"])
            .status()
            .unwrap()
            .success()
    );
    let b = r.root.with_file_name("b");
    std::fs::create_dir(b.join("node_modules")).unwrap();
    std::fs::write(b.join("squeal.config.json"), CONFIG).unwrap();
    let sibling = |args: &[&str]| {
        r.cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(&b)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(sibling(&["start"]).status.success());
    r.cli(&["stop", "--until-start"], 0);
    held(&r);
    assert!(
        sibling(&["run", "--all", "--wait", "10000"])
            .status
            .success()
    );
    assert_eq!(r.json(&["status", "--json"], 0)["daemon"]["state"], "down");
}

#[test]
fn a_stop_before_first_registration_needs_no_worktree_row() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.cli(&["stop", "--until-start"], 0);
    let ask = || {
        assert!(
            r.cli(&["run", "--all", "--wait", "5000"], 3)
                .contains("squeal start")
        )
    };
    ask();
    // An older installation could have left the same mark in the store.
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let path = r
        .root
        .join(format!(".git/squeal/locks/{id}.sqlite.stopped"));
    let value = std::fs::read_to_string(&path).unwrap();
    r.db()
        .execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
            [format!("daemon-stopped:{id}"), value],
        )
        .unwrap();
    std::fs::remove_file(path).unwrap();
    ask();
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "10000"], 0);
}
