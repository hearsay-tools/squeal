//! 032-1126. Both listing and running can tell the user something.
use super::fixture::*;
use squeal_store::layout::worktree_id_of_real_path;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn listing_and_run_notes_reach_the_worktrees_status() {
    let repo = Repo::live(journal::PASS, true);
    fs::write(
        repo.root.join("computed.test.mjs"),
        "import test from 'node:test';const path='./repo.mjs';test('read',async()=>{await import(path)});",
    )
    .unwrap();
    let id = worktree_id_of_real_path(repo.root.to_str().unwrap());
    let pool = owners(&repo);
    for _ in 0..2 {
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| {
            let files = h.status(true, end()).unwrap().detail.unwrap().files;
            files.len() == 2 && files.iter().all(|f| f.current)
        });
        assert!(!h.retire(end()).unwrap().failed);
    }
    let text: String = repo.read(|tx| {
        tx.query_row(
            "SELECT coalesce((SELECT value FROM meta WHERE key=?),'[]')",
            [format!("notes.{id}")],
            |r| r.get(0),
        )
    });
    let rows = squeal_json::parse(&text).unwrap();
    let rows = rows.as_array().unwrap();
    let closure = rows
        .iter()
        .filter(|n| n["topic"] == "node-test-closure:app")
        .collect::<Vec<_>>();
    assert_eq!(closure.len(), 1, "{text}");
    assert!(
        closure[0]["text"]
            .as_str()
            .unwrap()
            .contains("computed.test.mjs")
    );
    let bare = rows.iter().filter(|n| {
        let line = n["text"].as_str().unwrap();
        n.get("topic").is_none()
            && line.contains("loaded nothing beyond themselves")
            && line.ends_with("x.test.mjs")
    });
    assert_eq!(bare.count(), 1, "{text}");
}
