import os,subprocess,pathlib,json,sys
from cap_mutations import MUTATIONS
R=pathlib.Path.cwd();T=R/'review1131r2';mutate=len(sys.argv)>1 and sys.argv[1]=='mutations'
for src,dest in [('cap_random.rs','rust/crates/squeal-daemon/tests/service/cleaner/aging/cap.rs'),('adoption_scale.rs','rust/crates/squeal-daemon/src/results/inventory/tests/first.rs')]:
 p=R/dest;p.write_text(p.read_text()+'\n'+(T/src).read_text())
def build():
 p=subprocess.run(['cargo','test','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','--no-run','--message-format','json'],cwd=R/'rust',stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=900)
 exes=[]
 for l in p.stdout.decode(errors='replace').splitlines():
  try:o=json.loads(l)
  except ValueError:continue
  if o.get('reason')=='compiler-message':print(o.get('message',{}).get('rendered',''),flush=True)
  if o.get('executable') and o.get('profile',{}).get('test'):exes.append(o['executable'])
 print(p.stderr.decode(errors='replace'),flush=True)
 if p.returncode:return None
 assert exes
 return exes[-1]
def run(exe,pattern,timeout=180):
 try:
  p=subprocess.run([exe,pattern,'--nocapture','--test-threads=1'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout);print(p.stdout.decode(errors='replace'),flush=True);return p.returncode
 except subprocess.TimeoutExpired as e:print((e.stdout or b'').decode(errors='replace'),flush=True);return 124
exe=build()
if exe is None:raise SystemExit(2)
code=run(exe,'review1133_',300);print(json.dumps({'control_exit':code}),flush=True)
if code:raise SystemExit(code)
if not mutate:raise SystemExit(0)
size='rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs'
MUTATIONS += [
 ('read-cap-stop',size,'if tx.query_row(USED, [], |r| r.get::<_, i64>(0))? <= cap','if false && tx.query_row(USED, [], |r| r.get::<_, i64>(0))? <= cap','review1133_two_hundred_random_cap_series'),
 ('vacuum-step-no-progress',size,'left == 0 || left >= before || Instant::now() >= end','left == 0 || false && left >= before || Instant::now() >= end','review1133_nonincremental_vacuum_terminates'),
 ('largest-limit',size,'.chain(number("maxSizeMb"))\n            .reduce(f64::max)','.chain(number("maxSizeMb"))\n            .reduce(f64::min)','a_larger_explicit_limit_in_another_tree_wins'),
]
originals={path:(R/path).read_text() for _,path,_,_,_ in MUTATIONS}
summary=[]
for name,path,old,new,pattern in MUTATIONS:
 for f,body in originals.items():(R/f).write_text(body)
 body=originals[path]
 assert body.count(old)==1,(name,body.count(old))
 (R/path).write_text(body.replace(old,new));exe=build()
 if exe is None:row={'mutation':name,'outcome':'compile-error'}
 else:
  code=run(exe,pattern,90 if 'two_hundred' in pattern else 30);row={'mutation':name,'outcome':'survived' if code==0 else 'killed','exit':code}
 summary.append(row);print(json.dumps(row),flush=True)
for path,body in originals.items():(R/path).write_text(body)
print(json.dumps({'cap-mutation-summary':summary}),flush=True)
