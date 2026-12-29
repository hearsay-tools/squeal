import os,subprocess,pathlib,json,sys
sys.path.insert(0,'review1131r2')
from cap_mutations import MUTATIONS
R=pathlib.Path.cwd();T=R/'review1131r3';D='rust/crates/squeal-daemon/'
for src,dest in [('cap_random.rs',D+'tests/service/cleaner/aging/cap.rs'),('adoption_scale.rs',D+'src/results/inventory/tests/first.rs')]:
 p=R/dest;p.write_text(p.read_text()+'\n'+(T/src).read_text())
def build():
 p=subprocess.run(['cargo','test','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','--no-run','--message-format','json'],cwd=R/'rust',stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=900);exe=None
 for l in p.stdout.decode(errors='replace').splitlines():
  try:o=json.loads(l)
  except ValueError:continue
  if o.get('reason')=='compiler-message' and p.returncode:print(o['message'].get('rendered',''),flush=True)
  if o.get('executable') and o.get('profile',{}).get('test'):exe=o['executable']
 if p.returncode:return None
 assert exe;return exe
def run(exe,args,timeout,show=False,env=None):
 try:p=subprocess.run([exe,*args,'--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout,env=env);out,code=p.stdout,p.returncode
 except subprocess.TimeoutExpired as e:out,code=e.stdout or b'',124
 out=out.decode(errors='replace')
 if show:print(out,flush=True)
 return code,[l[:160] for l in out.splitlines() if 'panicked' in l][:3]
AUTHOR=['service::cleaner::aging::tests','results::inventory::tests::first','--skip','review'];MINE=['review1133_']
exe=build();assert exe,'control does not compile'
if sys.argv[1]=='control':
 env=dict(os.environ,REVIEW_OUT=str(R/'stores'),REVIEW_PEER=str(T/'peer.py'))
 codes=[run(exe,a,400,True)[0] for a in (AUTHOR,MINE)]+[run(exe,['review3_'],900,True,env)[0]]
 print('CONTROL',codes);raise SystemExit(any(codes))
A,Z,J=D+'src/service/cleaner/aging.rs',D+'src/service/cleaner/aging/size.rs',D+'src/journal/mod.rs'
M=[(n,p,a,b,None) for n,p,a,b,_ in MUTATIONS]+[
 ('read-cap-stop',Z,'if tx.query_row(USED, [], |r| r.get::<_, i64>(0))? <= cap','if false && tx.query_row(USED, [], |r| r.get::<_, i64>(0))? <= cap',None),
 ('vacuum-step-no-progress',Z,'left == 0 || left >= before ||','left == 0 || false && left >= before ||',None),
 ('largest-limit',Z,'.chain(number("maxSizeMb"))\n            .reduce(f64::max)','.chain(number("maxSizeMb"))\n            .reduce(f64::min)',None),
 ('no-vacuum',A,'self.vacuum(kind)?;','let _ = kind;',None),
 ('texts-kept-by-lists',A,'self.evict(cap, &named)?;','self.evict(cap, &Arc::new(HashSet::new()))?;',None),
 ('output-never-moved',J,'if let Err(e) = archive.finish()','if let Err(e) = { drop(archive); Ok::<(), io::Error>(()) }','journal'),
 ('output-error-ends-journal',J,'eprintln!("squeal: saving output in {}: {e}", path.display());','return Err(io::Error::other(format!("{}: {e}", path.display())));','journal'),
]
bodies={p:(R/p).read_text() for _,p,_,_,_ in M}
shard=int(sys.argv[1][1:]);print('MUTATIONS',len(M),'shard',shard,flush=True);M=M[shard::5]
for name,path,old,new,kind in M:
 for f,b in bodies.items():(R/f).write_text(b)
 if bodies[path].count(old)!=1:print('MUT '+json.dumps(dict(mutation=name,outcome='NOT APPLIED',count=bodies[path].count(old))),flush=True);continue
 (R/path).write_text(bodies[path].replace(old,new));exe=build()
 if not exe:print('MUT '+json.dumps(dict(mutation=name,outcome='compile-error')),flush=True);continue
 a=run(exe,['journal::'] if kind else AUTHOR,150);b=(None,[]) if kind else run(exe,MINE,90)
 print('MUT '+json.dumps(dict(mutation=name,author_tests=a[0],review_tests=b[0],why=(a[1]+b[1])[:2])),flush=True)
