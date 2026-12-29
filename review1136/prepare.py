import pathlib,sys
r=pathlib.Path('.'); kind=sys.argv[1]
head=kind=='head'
s=(r/'review1136/scheduler.rs').read_text().replace('REFUSAL','Report::Refused(RestCause::ChangedInputs)' if head else 'Report::Unstable')
(r/'rust/crates/squeal-scheduler/tests/review_1136.rs').write_text(s)
p=r/'rust/crates/squeal-engine/tests/assembly.rs'
p.write_text(p.read_text()+'\n#[path="../../../review1136/unused"]\n'+'' if False else p.read_text()+'\n#[path="review_1136.rs"]\nmod review_1136;\n')
(r/'rust/crates/squeal-engine/tests/review_1136.rs').write_text((r/'review1136/engine.rs').read_text())
