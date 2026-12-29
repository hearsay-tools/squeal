import os,pathlib,subprocess,json,time,random,importlib.util
os.environ['PROBE_PART']='none'
def module(name,file):
 spec=importlib.util.spec_from_file_location(name,pathlib.Path(__file__).with_name(file));m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
p=module('common','review-1132-r2-common.py');rel=module('relay','review-1132-r2-relay.py')
relay=None;child=None;gates=[]
r=p.Repo(backlog=True);rng=random.Random(21132)
def body(i,label,gate=None):
 wait=f"while(!existsSync('../{gate}'))await new Promise(r=>setTimeout(r,10));" if gate else ''
 return f"import test from 'node:test';import{{existsSync}}from'node:fs';import{{v}}from'./lib{i}.mjs';test('t',async()=>{{{wait}if(v<0)throw Error('negative')}});//{label}\n"
def emit(v):print(json.dumps(v),flush=True)
try:
 r.status('--wait=100','back.test.mjs')
 for n in range(300):
  i=rng.randrange(3);j=(i+rng.choice([1,2]))%3;session=rng.choice(['a','b']);action=rng.choice(['keep-open','resolve-reopen','resolve-reopen','second-file-undo','undo-source','after-first-page'])
  action='many-reopens' if n%60==59 else action
  red=rng.randrange(3)!=0;gate=f'g{n}-0';r.hook(session)
  r.write(f'lib{i}.mjs',f'export const v={-1 if red else n+1};');r.write(f'x{i}.test.mjs',body(i,f'first{n}',gate));v=r.status('--wait=150',f'x{i}.test.mjs')
  if v[1].get('testFileCounts',{}).get('pending',0)<1:raise RuntimeError('first gate not pending')
  relay=rel.Relay(r,p.MODE,after_page=action=='after-first-page' or (action=='many-reopens' and n%120==119));env=relay.env.copy();env['CLAUDE_CODE_SESSION_ID']=session
  budget='--wait=15000' if action=='many-reopens' else '--wait=4000'
  t=time.monotonic();child=subprocess.Popen([*p.BIN,'status','--json',budget],env=env,cwd=r.root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  if not relay.paused.wait(10):raise RuntimeError('wait did not reach controlled boundary')
  first_closed=False;gates=[gate];resolved=[]
  beforesecond=(r.root/f'x{j}.test.mjs').read_text();beforelib=(r.root/f'lib{i}.mjs').read_text()
  if action!='keep-open':
   (r.home/gate).touch();v=r.status('--wait=3000',f'x{i}.test.mjs');first_closed=True;resolved.append(v[0])
   if v[0]!=(1 if red else 0):raise RuntimeError(f'first result {v[0]}')
   # Every resolved case reopens before the wait is released.
   gate=f'g{n}-1';gates.append(gate);r.write(f'lib{i}.mjs',f'export const v={-1 if red else n+100};');r.write(f'x{i}.test.mjs',body(i,f'reopen{n}',gate));r.status('--wait=100',f'x{i}.test.mjs')
  # All steps also edit a second file during the controlled wait.
  second=f's{n}';gates.append(second);r.write(f'x{j}.test.mjs',body(j,f'second{n}',second));r.status('--wait=100',f'x{j}.test.mjs')
  if action in ['second-file-undo','undo-source','after-first-page']:
   r.write(f'x{j}.test.mjs',beforesecond)
   if action=='undo-source':r.write(f'lib{i}.mjs',beforelib+'//undo\n');r.write(f'lib{i}.mjs',beforelib)
  if action=='many-reopens':
   for k in range(2,11):
    (r.home/gate).touch();v=r.status('--wait=3000',f'x{i}.test.mjs');resolved.append(v[0]);gate=f'g{n}-{k}';gates.append(gate)
    r.write(f'x{i}.test.mjs',body(i,f'reopen{n}-{k}',gate));r.status('--wait=50',f'x{i}.test.mjs')
  relay.resume.set();out,err=child.communicate(timeout=20);v=json.loads(out);relay.close();relay=None
  wait=v.get('wait',{});failures=[f for f in v.get('knownFailures',[]) if f['check'].get('testPath')==f'x{i}.test.mjs'];quiet=wait.get('outcome')=='quiet'
  for g in gates:(r.home/g).touch()
  cold=r.cold([f'x{i}.test.mjs',f'x{j}.test.mjs'])
  emit(dict(kind='random-r2',mode=p.MODE,n=n,session=session,action=action,red=red,firstClosed=first_closed,resolved=resolved,code=child.returncode,ms=round(1000*(time.monotonic()-t)),wait=wait,counts=v.get('testFileCounts'),quietWithAnyPending=quiet and v.get('testFileCounts',{}).get('pending',0)>0,quietWithInitialGatePending=quiet and not first_closed,redNotOwnNews=bool(first_closed and red and failures and wait.get('transitions',0)==0),cold=cold,relay=['controlled-boundary'],stderr=err))
  for k in {i,j}:r.write(f'lib{k}.mjs',f'export const v={n+1000};');r.write(f'x{k}.test.mjs',body(k,f'reset{n}'))
  v=r.status('--wait=5000',f'x{i}.test.mjs',f'x{j}.test.mjs')
  if v[0]!=0:raise RuntimeError(f'reset {n} {v[0]} {v[1].get("selection")}')
finally:
 for g in gates:(r.home/g).touch()
 if relay is not None:relay.close()
 if child is not None and child.poll() is None:child.terminate();child.wait(timeout=5)
 (r.home/'back-release').touch();r.close()
