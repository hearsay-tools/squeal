"""PROBE BRANCH ONLY (032-706). sql.py <crates>: each connection of the daemon and its hooks tells its statements (probe_sql.rs)."""
import sys
from pathlib import Path

p = Path(sys.argv[1]) / 'squeal-daemon/src/writer/database.rs'
s = p.read_text()
a = '''        db.execute_batch("PRAGMA foreign_keys=ON")
            .map_err(io::Error::other)?;
'''
assert s.count(a) == 1
s = s.replace(a, a + '        probe_sql::on(&db, self.kind.file_name());\n')
p.write_text(s + Path(__file__).with_name('probe_sql.rs').read_text())
