import subprocess, pathlib, os, json
out=pathlib.Path('review-output');out.mkdir(exist_ok=True)
sched=pathlib.Path('rust/crates/squeal-scheduler/src/runs.rs');early=pathlib.Path('rust/crates/squeal-engine/src/assembly/early.rs')
a=sched.read_text();b=early.read_text();env=dict(os.environ,SQUEAL_NODE=subprocess.check_output(['which','node'],text=True).strip())
mutants={
 'rotate-always':('s',a.replace('self.cancelled == Some(Cancel::Backlog)\n            && matches!(end, End::Cancelled | End::Completed)', '(end == End::Cancelled || end == End::Completed)')),
 'rotate-refused':('s',a.replace('!results.contains_key(&id) && f.rotates(end, entry)','f.rotates(end, entry)')),
 'rotate-edit':('s',a.replace('&& !self.tier.many','').replace('entry.origin == Origin::Backlog','matches!(entry.origin, Origin::Backlog | Origin::Edit)')),
 'imports-true':('e',b.replace('row.path == test && row.static_paths.contains(&path)', '(row.path == test && row.static_paths.contains(&path)) || true')),
 'imports-false':('e',b.replace('row.path == test && row.static_paths.contains(&path)', '(row.path == test && row.static_paths.contains(&path)) && false')),
}
import shutil
shutil.copyfile('review-probes/model.rs','rust/crates/squeal-scheduler/tests/review_1109_model.rs')
results=[]
for name,(kind,source) in mutants.items():
 try:
  (sched if kind=='s' else early).write_text(source)
  cmd=['cargo','test','--locked','-j','4','-p','squeal-scheduler','--test','backlog_cancellation','--test','early','--test','aside','--test','cut_rests','--test','second','--test','requested_choice','--test','requested_group','--test','runs','--test','plan','--test','lanes','--test','many','--test','kept_edits','--test','names'] if kind=='s' else ['cargo','test','--locked','-j','4','-p','squeal-engine','--test','assembly','--','--ignored','--test-threads=1','discovery::early_cut::a_declared_input_cuts_early_only_when_imported']
  p=subprocess.run(cmd,cwd='rust',env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
  if kind=='s':
   model=subprocess.run(['cargo','test','--locked','-j','4','-p','squeal-scheduler','--test','review_1109_model','--','--nocapture'],cwd='rust',env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
   p.stdout+='\nINDEPENDENT MODEL\n'+model.stdout
   if model.returncode:p.returncode=model.returncode
  (out/(name+'.log')).write_text(p.stdout)
  compile_error='could not compile' in p.stdout or 'error[E' in p.stdout
  results.append(dict(name=name,exit=p.returncode,killed=p.returncode!=0 and not compile_error,compile_error=compile_error))
  print(json.dumps(results[-1]),flush=True)
 finally:
  sched.write_text(a);early.write_text(b)
(out/'mutations.json').write_text(json.dumps(results,indent=2))
