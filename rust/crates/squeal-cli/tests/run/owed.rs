use super::{
    CONFIG, Repo,
    repairs::{gate, until},
};
use std::fs;

#[test]
fn orderly_stop_owes_a_forced_run_even_with_a_lookup_hit() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    gate(&r, "x");
    r.put("../done-x", "");
    r.cli(&["run", "tests", "--wait", "10000"], 0);
    // The lookup hit's key. 032-394: stop hands the interrupted forced claim
    // back as `queued` at this same key; only the checkpoint owes the rerun.
    let hit: String = r
        .db()
        .query_row(
            "SELECT key FROM test_file_keys WHERE path='x.test.mjs' AND pending IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    fs::remove_file(r.root.join("../done-x")).unwrap();
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap();
    let starts = || fs::read_to_string(r.root.join("../started-x")).unwrap();
    until(|| starts() == "11");
    r.cli(&["stop"], 0);
    let db = r.db();
    let count = |sql| db.query_row(sql, [id], |r| r.get::<_, i64>(0)).unwrap();
    let at_hit = |pending: &str, end: &str| {
        let sql = format!(
            "SELECT count(*) FROM checkpoints c JOIN test_file_keys k USING(worktree_id)
            WHERE c.id=?1 AND k.key=?2 AND k.pending {pending} AND c.end_state {end}"
        );
        db.query_row(&sql, [id, hit.as_str()], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(at_hit("='queued'", "IS NULL"), 1);
    let progress: String = db
        .query_row(
            "SELECT m.value FROM checkpoints c JOIN meta m
        ON m.key='checkpoint.'||c.worktree_id WHERE c.id=?",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    let owed = &squeal_json::parse(&progress).unwrap()["owed"];
    assert_eq!(owed["ids"][0], id);
    assert_eq!(owed["remaining"][0]["path"], "x.test.mjs");
    assert_eq!(owed["strict"], owed["remaining"]);
    r.put("../done-x", "");
    r.cli(&["start"], 0);
    until(|| count("SELECT count(*) FROM checkpoints WHERE id=? AND end_state='completed'") == 1);
    assert_eq!(starts(), "111");
    assert_eq!(
        count("SELECT count(*) FROM runs WHERE checkpoint_id=? AND end_state='completed'"),
        1
    );
    assert_eq!(at_hit("IS NULL", "='completed'"), 1);
    r.cli(&["stop"], 0);
    r.cli(&["start"], 0);
    r.cli(&["status", "--wait", "5000", "x.test.mjs"], 0);
    assert_eq!(starts(), "111");
}

#[test]
fn orderly_stop_resumes_only_the_unfinished_files_of_a_forced_checkpoint() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    gate(&r, "x");
    gate(&r, "z");
    r.put("../done-x", "");
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap();
    until(|| r.root.join("../started-z").exists());
    r.cli(&["stop"], 0);
    r.put("../done-z", "");
    r.cli(&["start"], 0);
    let db = r.db();
    until(|| {
        db.query_row(
            "SELECT end_state='completed' FROM checkpoints WHERE id=?",
            [id],
            |r| r.get::<_, Option<bool>>(0),
        )
        .unwrap()
            == Some(true)
    });
    assert_eq!(
        fs::read_to_string(r.root.join("../started-x")).unwrap(),
        "1"
    );
    assert_eq!(
        fs::read_to_string(r.root.join("../started-z")).unwrap(),
        "11"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM runs WHERE checkpoint_id=? AND end_state='completed'",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
}
