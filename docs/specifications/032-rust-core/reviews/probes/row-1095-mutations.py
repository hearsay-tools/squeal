import os,pathlib,subprocess,json
root=pathlib.Path('/tmp/review/head')
env=os.environ.copy(); env.update(GIT_NO_REPLACE_OBJECTS='1',CARGO_TARGET_DIR='/tmp/review/cargo-target')
file=root/'rust/crates/squeal-ps/src/model/worktrees.rs'
sumfile=root/'rust/crates/squeal-ps/src/snapshot/shape_daemons.rs'
original={p:p.read_text() for p in (file,sumfile)}
cases=[
 ('lock',file,'(own && held).then_some(id)','own.then_some(id)','worktrees::no_open_worktree_is_none'),
 ('deletion',file,'rows.into_iter().filter(|w| !deleted(w)).collect()','rows.into_iter().collect()','worktrees::a_deleted_worktree_is_not_served'),
 ('sum',sumfile,'shown.pending = sum(served, |w| w.pending);','shown.pending = Some(0.0);','worktrees::three_worktrees_are_counted_summed_and_listed'),
 ('reason',file,'name("worktrees", why);\n            name("work", why);','// mutant: omitted full reasons','worktrees::a_daemon_that_left_before_its_files_were_read_is_unknown_with_a_reason')]
results=[]
try:
 for label,p,old,new,test in cases:
  assert old in original[p],label
  p.write_text(original[p].replace(old,new,1))
  out=subprocess.run(['nice','-n','10','cargo','test','-j','4','-p','squeal-ps','--test','native',test,'--','--exact'],cwd=root/'rust',env=env,capture_output=True,text=True)
  pathlib.Path('/tmp/review/mutation-'+label+'.log').write_text(out.stdout+out.stderr)
  assert out.returncode!=0 and '1 failed' in out.stdout and test+' ... FAILED' in out.stdout,(label,out.returncode,out.stdout,out.stderr)
  results.append({'mutation':label,'test':test,'exit':out.returncode,'result':'1 failed'})
  p.write_text(original[p])
 # One clean restoration of the focused tests rules out mutations left behind.
 out=subprocess.run(['nice','-n','10','cargo','test','-j','4','-p','squeal-ps','--test','native','worktrees::'],cwd=root/'rust',env=env,capture_output=True,text=True)
 pathlib.Path('/tmp/review/mutation-restored.log').write_text(out.stdout+out.stderr)
 assert out.returncode==0,(out.stdout,out.stderr)
 pathlib.Path('/tmp/review/mutations.json').write_text(json.dumps(results,indent=2)); print(json.dumps(results,indent=2))
finally:
 for p,s in original.items(): p.write_text(s)
