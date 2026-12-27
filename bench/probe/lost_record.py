# TEMPORARY (032-1051): say which file has no record in a red round, and whether it comes later.
import sys
p = sys.argv[1] + "/rust/crates/squeal-daemon/tests/registration/coverage/every_runner.rs"
s = open(p).read()
line = "    // Two at first, one of the run that went on, one of the changed file.\n"
assert s.count(line) == 1
s = s.replace(line, line + '''    let said = |when: &str| {
        let c = h.last().unwrap().coverage;
        println!("ROW {when}: keys {} drops {} helpers {} commits {} pending {}", keys(&repo).len(), c.drops, c.helpers, c.commits, c.pending);
    };
    said("at once");
    if (keys(&repo).len(), h.last().unwrap().coverage.drops) != (4, 1) {
        let dump = |sql: &str| repo.read(|tx| {
            let mut q = tx.prepare(sql)?;
            let n = q.column_count();
            let rows = q.query_map([], |r| Ok((0..n).map(|i| format!("{:?}", r.get_ref(i).unwrap().to_owned_text())).collect::<Vec<_>>().join(" ")))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        });
        let have = keys(&repo);
        for sql in ["SELECT 'REVISION',number,created_at,changes FROM revisions", "SELECT 'RUN',* FROM runs", "SELECT 'RESULT',c.test_path,c.kind,r.outcome,r.revision,r.run_id,r.recorded_at,r.key FROM results r JOIN checks c ON c.id=r.check_id"] {
            for row in dump(sql) { println!("ROW {row}"); }
        }
        println!("ROW have {have:?}");
        for i in 0..8 { std::thread::sleep(std::time::Duration::from_millis(if i == 0 { 50 } else { 1000 })); said("later"); }
        for k in keys(&repo) { if !have.contains(&k) { println!("ROW came later {k}"); } }
    }
''')
s = s.replace("use rusqlite::{Connection, OpenFlags};", '''use rusqlite::{Connection, OpenFlags};
trait Text { fn to_owned_text(&self) -> String; }
impl Text for rusqlite::types::ValueRef<'_> {
    fn to_owned_text(&self) -> String {
        match self { Self::Text(t) => String::from_utf8_lossy(t).chars().take(300).collect(), v => format!("{v:?}").chars().take(60).collect() }
    }
}''', 1)
open(p, "w").write(s)
