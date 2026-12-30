"""Controls. readers: one reader of an edit is forgotten. names: after a new
file nothing is left unconfirmed."""
import pathlib,sys
p=pathlib.Path('rust/crates/squeal-engine/src/assembly/writer.rs'); s=p.read_text()
a,b={'readers':('let mut files: HashSet<_> = impact.affected.iter().cloned().collect();','let mut files: HashSet<_> = impact.affected.iter().skip(1).cloned().collect();'),
 'names':('let names = self.pass.as_ref().is_some_and(PendingPass::names_come);','let names = false;')}[sys.argv[1]]
assert s.count(a)==1; p.write_text(s.replace(a,b))
