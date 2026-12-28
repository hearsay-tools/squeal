import os,subprocess as sp
from pathlib import Path
os.environ['SQUEAL_NODE']=sp.check_output(['which','node'],text=True).strip()
root=Path('rust/crates/squeal-engine/src')
scratch=root/'listing/scratch.rs';learn=root/'assembly/learn.rs'
sources={p:p.read_text() for p in (scratch,learn)}
def run(name,kind):
 test='a_remote_miss_needs_the_exact_project_root' if kind=='unit' else 'each_project_misses_the_module_below_its_own_root'
 args=['cargo','test','--locked','-p','squeal-engine','--lib' if kind=='unit' else '--test']
 if kind!='unit':args+=['assembly']
 args += [test,'--']+(['--ignored'] if kind!='unit' else [])+['--nocapture','--test-threads=1']
 print('MUTATION',name,'test',test,flush=True)
 r=sp.run(args,cwd='rust')
 print('MUTATION_RESULT',name,'exit',r.returncode,'RED' if r.returncode else 'GREEN_GAP',flush=True)
def restore():
 for p,s in sources.items():p.write_text(s)
try:
 run('head-control','unit');run('head-control','integration')
 s=sources[scratch];begin=s.index('    let name = match root {');end=s.index('    outside.iter().any',begin)
 scratch.write_text(s[:begin]+"    let _ = root; let name = name.split_once('/').map_or(name, |(_, p)| p);\n"+s[end:]);run('strip-prefix-for-every-project','unit');restore()
 scratch.write_text(s[:begin]+'    let _ = root;\n'+s[end:]);run('no-prefix-for-every-project','unit');restore()
 scratch.write_text(s.replace('                return false;','                return on_the_way(name, outside, None);',1));run('strip-prefix-fallback','unit');restore()
 learn.write_text(sources[learn].replace('i.projects.get(&file.project)','i.projects.values().next()'));run('first-project-root-for-all','integration');restore()
 scratch.write_text(s.replace('let input = input.map(|part| part.to_string_lossy().into_owned());','let input = input.map(|part| part.strip_prefix("packages/a").or_else(|_| part.strip_prefix("packages/b")).unwrap_or(&part).to_string_lossy().into_owned());'))
 run('learn-without-prefix','integration');restore()
finally:restore()
