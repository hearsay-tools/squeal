from pathlib import Path
f=Path('rust/crates/squeal-daemon/Cargo.toml'); t=f.read_text(); assert '"hooks"' in t; f.write_text(t.replace('"hooks"','"hooks", "trace"'))
trace=Path('scripts/trace1120.rs').read_text()
f=Path('rust/crates/squeal-daemon/src/writer/transaction.rs');t=f.read_text();a='let tx = match begin(db, self.queue, job.behavior)'; assert a in t
f.write_text(t.replace(a,'trace1120(db, if job.root.as_ref()=="shared" { "shared" } else { job.kind });\n        '+a)+trace)
f=Path('rust/crates/squeal-ci/src/transfer/repository.rs');t=f.read_text();a='let db = Connection::open_with_flags(path, flags)?;';assert a in t
f.write_text(t.replace(a,'let mut db = Connection::open_with_flags(path, flags)?; trace1120(&mut db,"cli");')+trace)
