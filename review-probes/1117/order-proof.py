from pathlib import Path
import subprocess,sys
p=Path('rust/crates/squeal-engine/src/keying/policy.rs')
cmd=['timeout','300','cargo','test','--locked','-j','6','-p','squeal-engine','--lib','review_rule_order','--','--nocapture','--test-threads=1']
for mutant in [False,True]:
 if mutant:
  t=p.read_text(); before='old.inputs.as_ref() != Some(inputs)'
  after='''old.inputs.as_ref().is_none_or(|v| match (v.as_object(),inputs.as_object()) {
 (Some(a),Some(b)) => a.len()!=b.len() || a.iter().any(|(k,v)| b.iter().find(|(k2,_)| *k2 == k).map(|(_,v)|v)!=Some(v)),
 _ => v != inputs })'''
  assert before in t;p.write_text(t.replace(before,after,1))
 result=subprocess.run(cmd,cwd='rust',stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
 print(result.stdout,flush=True)
 print(f'ROW independent_order mutant={mutant} exit={result.returncode}',flush=True)
 if (not mutant and result.returncode!=0) or (mutant and result.returncode==0): sys.exit(1)
