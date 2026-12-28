//! 032-521 through the shipping hook and daemon: a second worktree publishes
//! its test inventory while a session start reads. Only the target's `git`,
//! first on its PATH, waits, so no seam in either program.
use super::*;
use std::path::Path;

const GIT: &str = r#"#!/bin/sh
umask 077
if [ -e "$0.armed" ] && [ "$1" != rev-parse ]; then
    echo "$@" >> "$0.calls"
    n=$(($(/usr/bin/wc -l < "$0.calls")))
    if [ "$n" = 1 ]; then
        : > "$0.held"
        while [ ! -e "$0.go" ]; do /bin/sleep 0.002; done
    fi
fi
exec /usr/bin/git "$@"
"#;

fn poll(what: &str, mut done: impl FnMut() -> bool) {
    let by = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < by, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The root's listed file has run and is current.
fn settle(layout: &Scratch, owner: &Pong, root: &Path) {
    let mut registration = String::new();
    let wt = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
    poll("registered", || {
        let stats = call(layout, owner, Request::Stats);
        let roots = stats["roots"].as_array().unwrap();
        let row = roots.iter().find(|r| r["worktree"] == wt.as_str());
        if let Some(id) = row.and_then(|r| r["registration"].as_str()) {
            registration = id.into();
        }
        !registration.is_empty()
    });
    let status = || {
        let request = Request::Status {
            root: root.into(),
            registration: registration.clone(),
            files: true,
        };
        call(layout, owner, request)
    };
    poll("listed", || {
        status()["observation"]["ready"].as_bool() == Some(true)
    });
    let request = Request::Run {
        root: root.into(),
        registration: registration.clone(),
        files: vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
        promote_ms: 5000,
    };
    call(layout, owner, request);
    poll("current", || {
        let v = status();
        v["observation"]["ready"].as_bool() == Some(true)
            && v["observation"]["running"].as_bool() == Some(false)
            && v["files"][0]["current"].as_bool() == Some(true)
    });
}

#[test]
fn a_real_start_beside_a_publishing_peer_prints_one_message() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let git = repo.runtime.join("bin/git");
    fs::create_dir(git.parent().unwrap()).unwrap();
    fs::write(&git, GIT).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::var("PATH").unwrap();
    let path = format!("{}:{path}", git.parent().unwrap().display());
    let gated = [("PATH", path.as_str())];
    let peer = repo.runtime.join("peer");
    let done = |mut c: Command| assert!(c.status().unwrap().success(), "{c:?}");
    let mut add = repo.command("git");
    add.args(["worktree", "add", "--detach", "-q"]).arg(&peer);
    done(add);
    fs::create_dir(peer.join("node_modules")).unwrap();
    let mut start = repo.cli();
    start.arg("start").envs(gated);
    done(start);
    let mut other = repo.cli();
    other.arg("daemon").arg(&peer);
    done(other);
    let (layout, owner) = repo.ready();
    for root in [&peer, &repo.root] {
        settle(&layout, &owner, root);
    }
    // The root can have taken over the peer's pass (032-1085). A pass of its own
    // stays proven when the peer moves on.
    let mut run = repo.cli();
    run.args(["run", "--all", "--force", "--wait", "20000"]);
    done(run);

    let file = |suffix: &str| repo.runtime.join(format!("bin/git{suffix}"));
    let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let published = || {
        db.query_row(
            "SELECT t.updated_by||k.key FROM test_files t JOIN test_file_keys k
             ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    fs::write(file(".armed"), "").unwrap();
    let hook = |name, event| repo.hook_output("claude-code", "s", name, event, &gated);
    let out = std::thread::scope(|scope| {
        let start = scope.spawn(|| hook("session-start", "SessionStart"));
        poll("a held start", || {
            file(".held").exists() || start.is_finished()
        });
        assert!(!start.is_finished(), "{:?}", start.join());
        let before = published();
        fs::write(
            peer.join("x.test.mjs"),
            "import test from 'node:test'; test('peer',()=>{});",
        )
        .unwrap();
        poll("the peer's publication", || published() != before);
        fs::write(file(".go"), "").unwrap();
        start.join().unwrap()
    });
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    let calls = fs::read_to_string(file(".calls")).unwrap();
    // Two calls for the first read, which compares after it only, and four for
    // the second. The peer's paths no longer vouch for the start's seed, so the
    // wording proves which read was printed.
    assert_eq!(calls.lines().count(), 6, "{out:?} {calls}");
    assert!(text.contains("workspace not confirmed."), "{text}");
    for part in [
        "SQUEAL · registered at revision 0",
        "Squeal runs this repository's checks in the background",
    ] {
        assert_eq!(text.matches(part).count(), 1, "{out:?} {calls}");
    }
    for _ in 0..2 {
        let next = hook("post-tool-batch", "PostToolBatch");
        assert!(next.status.success() && next.stdout.is_empty(), "{next:?}");
    }
}
