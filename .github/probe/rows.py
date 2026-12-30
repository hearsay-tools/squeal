"""One line per commit of the store: how many rows it changed."""
import pathlib
p=pathlib.Path('rust/crates/squeal-daemon/src/writer/transaction.rs'); s=p.read_text()
a='let (whole, rows) = (committed - start, db.total_changes() - before);'
assert s.count(a)==1
p.write_text(s.replace(a,a+'''
 { use std::io::Write as _; let _ = std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(format!("rows {rows}\\n").as_bytes()); }'''))
