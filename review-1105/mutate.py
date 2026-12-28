from pathlib import Path
import sys
p=Path('rust/crates/squeal-engine/src/assembly/plan.rs')
s=p.read_text(); m=sys.argv[1]
if m=='none':
 a=s.index('            let scheduled = if self.inventory.partial {');b=s.index('            let moved =',a)
 s=s[:a]+'            let scheduled: Option<&String> = None;\n'+s[b:]
elif m=='whole':s=s.replace('let scheduled = if self.inventory.partial {','let scheduled = if true {')
elif m=='decided':s=s.replace('let decided = scheduled.is_some() && !moved;','let decided = false;')
else:raise ValueError(m)
p.write_text(s)
