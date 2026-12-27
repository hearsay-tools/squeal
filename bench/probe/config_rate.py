# TEMPORARY (032-1054): show the revisions of a red round; "fixed" also makes the harness write atomic.
import sys
root, fixed = sys.argv[1], sys.argv[2] == "fixed"
p = root + "/rust/crates/squeal-cli/tests/run/newer_revision.rs"
s = open(p).read()
line = 'let line = format!("completed at revision {last}: no known failures");\n'
at = s.index(line, s.index('fn followed('))
s = s[:at] + line + '''        if !text.contains(&line) {
            let db = r.db();
            let mut q = db.prepare("SELECT * FROM revisions").unwrap();
            let n = q.column_count();
            let rows = q.query_map([], |r| Ok((0..n).map(|i| match r.get_ref(i).unwrap() {
                rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                v => format!("{v:?}"),
            }).collect::<Vec<_>>().join(" "))).unwrap();
            for row in rows { println!("REVISION {}", row.unwrap()); }
        }
''' + s[at + len(line):]
open(p, "w").write(s)
if fixed:
    p = root + "/rust/crates/squeal-cli/tests/run/repo.rs"
    s = open(p).read()
    old = "        fs::write(self.root.join(path), data).unwrap();\n"
    assert s.count(old) == 1
    s = s.replace(old, '''        let new = self.root.join("../put");
        fs::write(&new, data).unwrap();
        fs::rename(new, self.root.join(path)).unwrap();
''')
    open(p, "w").write(s)
