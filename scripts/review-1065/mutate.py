"""One guard at a time; the same candidate tests run after each edit."""
import os,pathlib
root=pathlib.Path('rust/crates/squeal-engine/src/assembly')
name=os.environ['MUTANT']
p=root/('drive.rs' if name=='bound' else 'second.rs')
s=p.read_text()
before,after={
 'overtaken':('            && f.overtaken\n',''),
 'barred':('f.barred.contains(id) && self.inventory.id','self.inventory.id'),
 'flights':('let [f] = self.flights.as_slice() else {','let Some(f) = self.flights.first() else {'),
 'hosts':('            && self.config.hosts.len() == 1\n',''),
 'first':('            && !self.runs_first_looks()\n',''),
 'bound':('f.active() && f.cut_ends_soon(now)','f.active()'),
}[name]
assert s.count(before)==1,(name,s.count(before))
p.write_text(s.replace(before,after))
