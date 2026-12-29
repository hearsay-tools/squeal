//! 032-1133: size is a backstop, not permission to age live results.
use super::*;
use rusqlite::Connection;

fn fixture() -> (Fixture, Connection) {
    let f = Fixture::new();
    let db = open(&f, Main);
    let sql = "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('m',?,'/c',1,1)";
    db.execute(sql, [f.settings.root.to_str().unwrap()]).unwrap();
    let now = hooks::now().ok().unwrap();
    let add = "INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (1,?,'pass',1,?,1,0,'r',?,?)";
    for (key,tree,used) in [("main","m",0),("cold","other",1),("warm","other",2),("live","other",0)] {
        db.execute(add,(key,tree,now,used)).unwrap();
    }
    db.execute("INSERT INTO test_file_keys VALUES ('m','p','x','live',1,NULL)", []).unwrap();
    (f,db)
}

fn keys(db:&Connection) -> String {
    db.query_row("SELECT group_concat(key,',' ORDER BY key) FROM results", [], |r|r.get(0)).unwrap()
}

#[test]
fn no_cap_by_default_and_an_impossible_cap_still_keeps_a_live_key() {
    let (f, db) = fixture();
    let mut cleaner = Cleaner::new(&f.service);
    cleaner.age().unwrap();
    assert_eq!(keys(&db),"cold,live,main,warm");
    fs::write(f.settings.root.join("squeal.config.json"),r#"{"store":{"maxSizeMb":0.001}}"#).unwrap();
    cleaner.age().unwrap();
    assert_eq!(keys(&db),"live");
}
