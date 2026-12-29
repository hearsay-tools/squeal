import pathlib,sys
r=pathlib.Path('.'); kind=sys.argv[1]
s=(r/'review1136/scheduler.rs').read_text().replace('REFUSAL','Report::Unstable' if kind=='base' else 'Report::Refused(RestCause::ChangedInputs)')
(r/'rust/crates/squeal-scheduler/tests/review_1136.rs').write_text(s)
p=r/'rust/crates/squeal-engine/tests/assembly.rs'
p.write_text(p.read_text()+'\n#[path="review_1136.rs"]\nmod review_1136;\n')
(r/'rust/crates/squeal-engine/tests/review_1136.rs').write_text((r/'review1136/engine.rs').read_text())
