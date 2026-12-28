"""Disposable runner: swap only the two part-one files. The extra helper is inert on base."""
from pathlib import Path
import subprocess,sys
p=Path('rust/crates/squeal-engine/src/assembly')
for file in ('early.rs','writer.rs'):
    f=p/file
    saved=Path(file+'.fix')
    if not saved.exists(): saved.write_bytes(f.read_bytes())
    if sys.argv[1]=='base': f.write_bytes(subprocess.check_output(['git','show','4e58f49e0b:'+str(f)]))
    else: f.write_bytes(saved.read_bytes())
f=p/'early.rs'
s=f.read_text()
if sys.argv[1]=='fix':
    a='            self.give_way(&lanes);\n            self.send_cuts()?;'
    assert s.count(a)==1
    s=s.replace(a,'''            self.give_way(&lanes);
            if !self.yields.is_empty(){eprintln!("HINT_CUT shared={}", name=="shared.mjs");}
            self.send_cuts()?;''')
a='        self.give_way(&lanes);\n    }'
assert s.count(a)==1
f.write_text(s.replace(a,'''        let before=self.yields.len();
        self.give_way(&lanes);
        if self.yields.len()>before {eprintln!("LOOK_CUT");}
    }'''))
