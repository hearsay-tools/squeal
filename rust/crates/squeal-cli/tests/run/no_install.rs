//! 032-1172: an uninstalled worktree has no verdict, not an empty pass.
use super::*;

#[test]
fn no_install_abandons_a_checkpoint_and_explains_a_manual_wait() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("package.json", r#"{"dependencies":{"example":"2"}}"#);
    r.put("y.test.mjs", FAIL);
    let all = r.cli(&["run", "--all", "--wait", "10000"], 3);
    assert!(all.contains("abandoned"), "{all}");
    let group = r.cli(&["run", "suite", "--wait", "2000"], 3);
    assert!(group.contains("deadline passed"), "{group}");
    assert!(group.contains("`npm install` installs them"), "{group}");
    let status = r.json(&["status", "--json"], 0);
    assert_eq!(status["awaitingInstall"].as_bool(), Some(true));
    assert_eq!(status["installCommand"], "npm install");
    let count: i64 = r
        .db()
        .query_row("SELECT count(*) FROM results", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}
