import sys,subprocess
from pathlib import Path
p=Path('rust/crates/squeal-engine/src/assembly/remote/proof.rs'); s=p.read_text(); m=sys.argv[1]
def r(a,b):
    global s
    assert s.count(a)==1,(m,a,s.count(a)); s=s.replace(a,b)
if m=='mixed': r('.filter(|(name, fresh)| !fresh || !ignored.contains(name))','.filter(|(name, _)| !ignored.contains(name))')
if m=='everyname': r('.filter(|(name, fresh)| *fresh && seen.insert(name))','.filter(|(name, _)| seen.insert(name))')
if m=='tracked': r('.filter(|p| !tracked.contains(*p))','.filter(|_| tracked.len() < usize::MAX)')
if m=='firstrow': r('ignored(env, &reads)?','ignored(env, &reads[..1])?')
if m=='old': s=subprocess.check_output(['git','show','539ce30fa9:'+str(p)],text=True)+'\n#[cfg(test)]\nmod tests;\n'
p.write_text(s)
