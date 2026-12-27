p="rust/crates/squeal-cli/tests/run/rests.rs"; s=open(p).read()
a='''            r.get(0)
        })
        .unwrap();
    assert_eq!(end.as_deref()'''
b='''            r.get(0)
        })
        .unwrap_or_else(|e| panic!("NOROW {e}: ANSWER <<{text}>> {}", state(r)));
    assert_eq!(end.as_deref()'''
assert s.count(a)==1; s=s.replace(a,b)
s+='''
/// Only for a failure: what the store and the daemon's log have.
fn state(r: &Repo) -> String {
    let db = r.db();
    let list = |sql: &str| -> Vec<String> {
        let mut q = db.prepare(sql).unwrap();
        let n = q.column_count();
        let rows = q.query_map([], |row| {
            Ok((0..n).map(|i| format!("{:?}", row.get_ref(i).unwrap())).collect::<Vec<_>>().join(","))
        });
        rows.unwrap().map(|x| x.unwrap()).collect()
    };
    let mut out = format!("CHECKPOINTS {:?} RUNS {:?} REVISIONS {:?}",
        list("SELECT * FROM checkpoints"), list("SELECT started_at,ended_at,status,test_files FROM runs"),
        list("SELECT * FROM revisions"));
    let log = std::process::Command::new("sh").arg("-c")
        .arg("find . -path ./node_modules -prune -o -name '*.log' -print | xargs tail -n 30")
        .current_dir(&r.root).output().unwrap();
    out += &String::from_utf8_lossy(&log.stdout);
    out
}
'''
open(p,"w").write(s)
