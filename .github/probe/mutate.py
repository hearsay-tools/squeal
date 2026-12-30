"""The control: one reader of the edit is forgotten, on a lane and here."""
import pathlib
p=pathlib.Path('rust/crates/squeal-engine/src/assembly/writer.rs'); s=p.read_text()
a='let mut files: HashSet<_> = impact.affected.iter().cloned().collect();'
assert s.count(a)==1
p.write_text(s.replace(a,'let mut files: HashSet<_> = impact.affected.iter().skip(1).cloned().collect();'))
