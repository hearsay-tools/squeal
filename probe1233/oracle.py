"""oracle.py <oracle|plant>: patch the checked out head."""
import sys
from pathlib import Path
def sub(p, a, b, n=1):
    p = Path('rust/crates/squeal-daemon/src')/p; t = p.read_text(); assert t.count(a) == n, (p, a, t.count(a)); p.write_text(t.replace(a, b))
if sys.argv[1] == 'plant':   # the listed revision is not written at each third revision: rows look old there
    sub('inventory/mod.rs', '''        if !self.partial {
            crate::ledger::listed(''', '''        if !self.partial && self.revision % 3 != 0 {
            crate::ledger::listed('''); sys.exit()
# What the base's rule would hit: its rows all have the revision of the last whole list.
sub('results/dormant.rs', 'const TOUCH: &str', r'''pub(crate) fn oracle(tx: &Transaction<'_>, what: &str, wt: &str, f: &TestFileRef, revision: i64, cond: &str, key: &str) {
    use std::io::Write as _;
    let got: Option<(i64, i64)> = tx.query_row(
        &format!("SELECT revision, coalesce((SELECT CAST(value AS INTEGER) FROM meta WHERE key='dev.ledger.'||?1||'.listed'),-1)
          FROM test_file_keys WHERE worktree_id=?1 AND project=?2 AND path=?3 AND ?4=?4 AND {cond}"),
        params![wt, f.project, f.path, key], |r| Ok((r.get(0)?, r.get(1)?))).optional().expect("oracle");
    let word = match got { None => "none", Some((own, _)) if own == revision => "HIT",
        Some((_, listed)) if listed == revision => "MISS", _ => "both-miss" };
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/oracle1233.log").expect("log");
    let _ = writeln!(out, "ORACLE {what} {word} {got:?} list {revision} {}", f.path);
}
const TOUCH: &str''')
c = '''"key=?4 AND pending='queued'"'''
sub('results/dormant.rs', '''                    settle.execute(params![''', f'''                    oracle(tx, "settle-kept", wt, f, revision, {c}, key);
                    settle.execute(params![''')
sub('results/dormant.rs', '''        if queued == Some(true) && settles(k) {
''', f'''        if queued == Some(true) && settles(k) {{
            oracle(tx, "settle", wt, f, revision, {c}, key);
''')
sub('results/mod.rs', '''                keyed.execute(row)?;''', '''                dormant::oracle(tx, "keyed", &run.worktree, file, batch.keys.0, "key IS NULL", key);
                keyed.execute(row)?;''')
