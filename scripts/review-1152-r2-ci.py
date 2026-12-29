import json,os,shutil,subprocess,sys
from pathlib import Path
assert os.environ.get('GITHUB_ACTIONS')=='true'
temp=Path(os.environ['TMPDIR']).resolve();temp.mkdir(parents=True,exist_ok=True)
probe=Path('scripts/review-1152-r2.py').resolve();target=temp/'target'
results=[]
def run(label,args,cwd,timeout=1800,env=None):
 log=temp/('review-r2-'+label+'.log')
 with log.open('w') as f:
  try:code=subprocess.run(args,cwd=cwd,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=timeout).returncode
  except subprocess.TimeoutExpired:code=124
 row=dict(label=label,code=code,command=args);results.append(row);print(json.dumps(row),flush=True)
 text=log.read_text();print(text if 'probe' in label else text[-18000:],flush=True)
 return code
for label,sha in [('base','e3073d45ef193b32e155e87f90d40dd494e4b24b'),('head','18a974964eb7f4bc7040f900a75e141e241a9b94')]:
 root=temp/label
 subprocess.run(['git','worktree','add',str(root),sha],check=True)
 if run(label+'-install',['pnpm','install','--frozen-lockfile'],root):continue
 for task in ('lint','typecheck','build'):run(label+'-'+task,['pnpm','run',task],root)
 env=dict(os.environ,CARGO_TARGET_DIR=str(target),SQUEAL_NODE=subprocess.check_output(['which','node'],text=True).strip(),SQUEAL_PEER_NODE=os.environ['FLOOR_NODE'])
 (target/'tmp').mkdir(parents=True,exist_ok=True)
 run(label+'-fmt',['cargo','fmt','--check'],root/'rust',env=env)
 if run(label+'-compile',['cargo','build','--locked','-j','6','-p','squeal-cli'],root/'rust',2400,env):continue
 binary=temp/('squeal-'+label);shutil.copy2(target/'debug/squeal',binary)
 if label=='head':
  run('head-lossless-tests',['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','--','update::refusal::lossless::','--nocapture','--test-threads=1'],root/'rust',1800,env)
 run(label+'-clippy',['cargo','clippy','--locked','-j','6','-p','squeal-cli','--all-targets','--','-D','warnings'],root/'rust',1800,env)
 run(label+'-probes',[sys.executable,str(probe),str(root),str(binary),label],root,4200,env)
 run(label+'-clean',['git','status','--short'],root,env=env)
 if label=='head':
  mutant=temp/'mutant';subprocess.run(['git','worktree','add',str(mutant),sha],check=True)
  path=mutant/'rust/crates/squeal-cli/src/update/install/settings/document.rs'
  data=path.read_text()
  pairs=[
   ("let significant = digits.trim_end_matches('0');", "let significant = if std::env::var(\"REVIEW_MUTANT\").as_deref()==Ok(\"decimal\") { digits.as_str() } else { digits.trim_end_matches('0') };"),
   ('if !n.is_finite() || decimal(token) != decimal(&squeal_json::number(n)) {','if std::env::var("REVIEW_MUTANT").as_deref()!=Ok("number") && (!n.is_finite() || decimal(token) != decimal(&squeal_json::number(n))) {'),
   ('.count()\n        != keys','.count()\n        != keys && std::env::var("REVIEW_MUTANT").as_deref()!=Ok("duplicate")')]
  for old,new in pairs:
   assert old in data,old;data=data.replace(old,new,1)
  path.write_text(data)
  path=mutant/'rust/crates/squeal-cli/src/update/install/settings.rs';data=path.read_text();old='let registration = pi || key == "plugin";';assert old in data;path.write_text(data.replace(old,'let registration = pi || (key == "plugin" && std::env::var("REVIEW_MUTANT").as_deref()!=Ok("source"));',1))
  shell=(root/'install.sh').read_text()
  pairs=[
   ("while (end && digits[end-1]==='0') end--;", "if (process.env.REVIEW_MUTANT!=='decimal') while (end && digits[end-1]==='0') end--;"),
   ('check(Number.isFinite(n) && decimal(part)===decimal(String(n)),',"check(process.env.REVIEW_MUTANT==='number' || (Number.isFinite(n) && decimal(part)===decimal(String(n))),"),
   ("check(keys===0,path+': duplicate JSON keys; remove the duplicates and retry');","check(process.env.REVIEW_MUTANT==='duplicate' || keys===0,path+': duplicate JSON keys; remove the duplicates and retry');"),
   ("(key==='plugin' && typeof source(item)==='string' && source(x)===source(item))","(process.env.REVIEW_MUTANT!=='source' && key==='plugin' && typeof source(item)==='string' && source(x)===source(item))")]
  for old,new in pairs:
   assert old in shell,old;shell=shell.replace(old,new,1)
  script=temp/'mutant.sh';script.write_text(shell)
  if run('mutants-compile',['cargo','build','--locked','-j','6','-p','squeal-cli'],mutant/'rust',1800,env)==0:
   run('head-mutation-probes',[sys.executable,str(probe),str(root),str(binary),label],root,1800,dict(env,MUTATION_RUN='1',NATIVE_MUTANT=str(target/'debug/squeal'),SHELL_MUTANT=str(script)))
# Paired compatibility oracle. Keep every seed/step in JSONL; summarize only here.
summary={'commands':results}
rows={}
for label in ('base','head'):
 path=temp/('rows-'+label+'.jsonl')
 rows[label]=[json.loads(s) for s in path.read_text().splitlines()] if path.exists() else []
 summary[label]={'groups':{group:sum(x['group']==group for x in rows[label]) for group in sorted(set(x['group'] for x in rows[label]))}}
old={(x['shell'],x['seed']):x for x in rows['base'] if x['group']=='ordinary'}
new={(x['shell'],x['seed']):x for x in rows['head'] if x['group']=='ordinary'}
differences=[];eligible=0
for key,a in old.items():
 b=new.get(key)
 if not b:continue
 for x,y in zip(a['steps'],b['steps']):
  if x['code']==0 and x['lossless']:
   eligible+=1
   if y['code']!=0 or not y['lossless']:
    differences.append(dict(shell=key[0],seed=key[1],step=x['step'],base=x,head=y))
summary['ordinary_eligible_steps']=eligible;summary['ordinary_differences']=differences
(temp/'summary.json').write_text(json.dumps(summary,indent=2));print('SUMMARY '+json.dumps(summary),flush=True)
