
import re
def sub(p, a, b, n):
    s=open(p).read(); assert s.count(a)==n, (p, a, s.count(a)); open(p,'w').write(s.replace(a,b))
D='rust/crates/squeal-daemon/src/'
sub(D+'results/dormant.rs','settle.execute(params![wt, f.project, f.path, key, revision])?;','{ let n = settle.execute(params![wt, f.project, f.path, key, revision])?; eprintln!("SETTLE {} at revision {revision}: {n} rows", f.path); }',2)
sub(D+'inventory/capture.rs','        for (file, row) in &mut files {\n            if engine.owes(','        for (file, row) in &mut files {\n            eprintln!("CAPTURE rev {} {} partial={} owes={} hit={}", ledger.number(), file.path, engine.partial_inventory(), engine.owes(file, row.key.as_deref()), engine.pending_inherited().contains_key(file));\n            if engine.owes(',1)
