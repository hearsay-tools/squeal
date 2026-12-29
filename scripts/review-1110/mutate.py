from pathlib import Path
import re,sys
m=sys.argv[1]
root=Path('rust/crates/squeal-scheduler/src')
if m=='never-set':
 count=0
 for p in root.glob('*.rs'):
  s=p.read_text();s,n=re.subn(r'^.*(?:self|entry|e)\.explicit (?:= true|\|=.*);\n','',s,flags=re.M);p.write_text(s);count+=n
 assert count>=7,count
elif m=='never-clear':
 p=root/'runs.rs';s=p.read_text();assert s.count('entry.explicit = false;')==1;p.write_text(s.replace('entry.explicit = false;',''))
elif m=='rekey':
 p=root/'queue.rs';s=p.read_text();assert s.count('entry.explicit |= old.batch.is_some();')==1;p.write_text(s.replace('entry.explicit |= old.batch.is_some();',''))
elif m=='await-key':
 p=root/'asked.rs';s=p.read_text();assert s.count('&& e.work.key == key')==1;p.write_text(s.replace('&& e.work.key == key','&& !key.is_empty()'))
elif m=='replay':
 p=Path('rust/crates/squeal-engine/src/assembly/first.rs');s=p.read_text();assert s.count('|| self.scheduler.has_request()')==1;p.write_text(s.replace('|| self.scheduler.has_request()',''))
else:raise Exception(m)
print('MUTATION_APPLIED',m)
