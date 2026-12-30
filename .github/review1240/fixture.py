from pathlib import Path
import sys
crate=Path('rust/crates/squeal-engine')
t=crate/'tests/assembly/remote'
peer=t/'peer.cjs'
js=peer.read_text().replace('  before(m, log, a);', '''  if(config.review && (m==='testFiles'||m==='affected'||m==='closure')) {
    config.files=fs.readdirSync('repo').filter(p=>p.endsWith('.test.mjs')).sort();
    config.graph={};
    for(const f of config.files){
      const dep=fs.readFileSync('repo/'+f,'utf8').split("'")[1].slice(2);
      (config.graph[dep]??=[]).push(f);
    }
  }
  before(m, log, a);''')
peer.write_text(js)
with (t/'routing/regrow.rs').open('a') as h:h.write(Path('.github/review1240/seed.rs').read_text())
if sys.argv[1]=='head':
 p=crate/'src/assembly/remote/discover.rs';s=p.read_text();i=s.rindex('}');p.write_text(s[:i]+Path('.github/review1240/memory.rs').read_text()+s[i:])
