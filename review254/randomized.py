#!/usr/bin/env python3
"""Independent A: seeded three-worktree event series and direct file oracle."""
import argparse, concurrent.futures, contextlib, gzip, json, os, pathlib, random, shutil, signal, sqlite3, subprocess, tempfile, time, traceback
P=pathlib.Path

def run(cmd,cwd,env,timeout=20,input=None):
 p=subprocess.run([str(x) for x in cmd],cwd=cwd,env=env,input=input,text=True,capture_output=True,timeout=timeout)
 return dict(code=p.returncode,out=p.stdout,err=p.stderr)
def wait(f,seconds=15):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  try:
   v=f()
   if v:return v
  except (sqlite3.Error,FileNotFoundError):pass
  time.sleep(.025)
 return None
class Fixture:
 def __init__(self,bundles,version):
  self.base=P(tempfile.mkdtemp(prefix='a254-',dir=os.environ['TMPDIR']));self.root=self.base/'donor';self.root.mkdir()
  for n in ('home','tmp','run','state','cache'): (self.base/n).mkdir()
  self.env={'PATH':os.environ['PATH'],'HOME':str(self.base/'home'),'TMPDIR':str(self.base/'tmp'),'XDG_RUNTIME_DIR':str(self.base/'run'),'XDG_STATE_HOME':str(self.base/'state'),'XDG_CACHE_HOME':str(self.base/'cache'),'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1','GIT_AUTHOR_NAME':'Review','GIT_AUTHOR_EMAIL':'review@example.invalid','GIT_COMMITTER_NAME':'Review','GIT_COMMITTER_EMAIL':'review@example.invalid'}
  b=bundles/version;self.cli=[b/'bin/squeal'] if version=='head' else ['node',b/'plugins/claude-code/dist/cli/squeal.mjs'];self.history=[];self.roots=[]
 def call(self,args,root,timeout=20,input=None):
  r=run(self.cli+args,root,self.env,timeout,input);self.history.append(dict(root=root.name,args=args,**r));return r
 def git(self,args,root=None,input=None):
  r=run(['git']+args,root or self.root,self.env,input=input)
  if r['code']:raise RuntimeError(('git',args,r))
  return r['out'].strip()
 def sql(self,s,db=None):
  c=sqlite3.connect(db or self.db,timeout=.1)
  try:return c.execute(s).fetchall()
  finally:c.close()
 def text(self,i,red=False,stamp=0):
  return "import test from 'node:test';import assert from 'node:assert/strict';import {value} from './lib.mjs';import {appendFileSync} from 'node:fs';import {setTimeout} from 'node:timers/promises';\n"+f"test('real-{i}',async()=>{{appendFileSync({json.dumps(str(self.base/'starts'))},import.meta.url+'\\n');await setTimeout(180);assert.equal(value,{1 if red else 0});}});\n// revision {stamp}\n"
 def setup(self):
  self.git(['init','-q']);conf={'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'runner':{'timeoutMs':5000},'baseline':{'onStart':'lookup-only'},'shared':{'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':15}}}
  (self.root/'squeal.config.json').write_text(json.dumps(conf));(self.root/'package.json').write_text('{"private":true,"type":"module"}');(self.root/'lib.mjs').write_text('export const value=0;\n');(self.root/'.gitignore').write_text('node_modules/\n')
  for i in range(3):(self.root/f'{i}.test.mjs').write_text(self.text(i))
  self.git(['add','.']);self.git(['commit','-qm','fixture']);(self.root/'node_modules').mkdir();self.commit=self.git(['rev-parse','HEAD'])
  self.call(['start'],self.root);r=self.call(['run','--all','--wait=20000'],self.root,timeout=25)
  if r['code']!=0:raise RuntimeError(('donor',r))
  self.call(['stop'],self.root);self.export=self.base/'export.gz';r=self.call(['export','--out',str(self.export)],self.root)
  if r['code'] or not self.export.exists():raise RuntimeError(('export',r))
  self.roots=[self.root]
 def publish(self,remote,kind):
  b=gzip.decompress(self.export.read_bytes())
  if kind=='failure':b=b.replace(b'"outcome":"pass"',b'"outcome":"fail"').replace(b'"outcome": "pass"',b'"outcome": "fail"')
  if kind=='unreadable':blob=self.git(['--git-dir',str(remote),'hash-object','-w','--stdin'],input='not gzip')
  else:
   raw=self.base/'publish.gz';raw.write_bytes(gzip.compress(b));blob=self.git(['--git-dir',str(remote),'hash-object','-w',str(raw)])
  tree=self.git(['--git-dir',str(remote),'mktree'],input=f'100644 blob {blob}\tsqueal-results.json.gz\n')
  commit=self.git(['--git-dir',str(remote),'commit-tree',tree],input='CI evidence\n');self.git(['--git-dir',str(remote),'update-ref',f'refs/squeal/{self.commit}',commit])
 def clone(self,n,baseline,older=False):
  parent=self.base/f's{n}';parent.mkdir();remote=parent/'remote.git';self.git(['clone','-q','--bare',str(self.root),str(remote)]);root=parent/'r'
  if older:
   # Export remains at ancestor while consumer code changes at the new head.
   head=self.git(['--git-dir',str(remote),'commit-tree',self.git(['rev-parse','HEAD^{tree}']),'-p',self.commit],input='newer same tree\n')
   branch=self.git(['symbolic-ref','HEAD']);self.git(['--git-dir',str(remote),'update-ref',branch,head])
  self.git(['clone','-q',str(remote),str(root)])
  roots=[root]
  for name in ('p','q'):
   other=parent/name;self.git(['worktree','add','-q','--detach',str(other)],root);roots.append(other)
  for r in roots:
   (r/'node_modules').mkdir();conf=json.loads((r/'squeal.config.json').read_text());conf['baseline']['onStart']=baseline;(r/'squeal.config.json').write_text(json.dumps(conf))
  self.roots+=roots;self.db=root/'.git/squeal/store.sqlite';return parent,remote,roots
 def hook(self,root,path,event='PostToolUse'):
  body={'cwd':str(root),'session_id':'review-series','hook_event_name':event,'source':'startup','tool_name':'Write','tool_input':{'file_path':str(root/path)},'tool_response':{'success':True}}
  return self.call(['hook','claude-code','session-start' if event=='SessionStart' else 'post-tool-use'],root,input=json.dumps(body))
 def pids(self,parent):
  ret=[]
  for p in P('/proc').iterdir():
   if not p.name.isdigit():continue
   try:
    args=(p/'cmdline').read_bytes().split(b'\0')
    if any(str(parent).encode() in x for x in args) and any(b'squeal' in x for x in args) and int(p.name)!=os.getpid():ret.append(int(p.name))
   except OSError:pass
  return ret
 def stop(self,roots,parent):
  for r in roots:
   if r.exists():
    with contextlib.suppress(Exception):self.call(['stop'],r,timeout=5)
  for pid in self.pids(parent):
   with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGTERM)
 def cleanup(self):
  self.stop(self.roots,self.base);time.sleep(.05)
  for pid in self.pids(self.base):
   with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGKILL)
  shutil.rmtree(self.base)
 def control(self):
  proofs={};parent,remote,roots=self.clone('import','lookup-only');self.publish(remote,'pass');self.call(['start'],roots[0])
  proofs['import']=bool(wait(lambda:self.sql("SELECT count(*) FROM known_states WHERE origin_worktree GLOB 'import:*' AND validity='current'")[0][0]>=6,18))
  proofs['import_count']=self.sql('SELECT count(*) FROM imports')[0][0];proofs['import_runs']=self.sql('SELECT count(*) FROM runs')[0][0];self.stop(roots,parent)
  parent,remote,roots=self.clone('sharing','lookup-then-run-missing')
  # Enough separate files ensure a peer encounters a running key.
  for r in roots:
   for i in range(3,12):(r/f'{i}.test.mjs').write_text(self.text(i))
  with concurrent.futures.ThreadPoolExecutor(3) as pool:list(pool.map(lambda r:self.call(['start'],r),roots))
  proofs['sharing']=bool(wait(lambda:self.sql("SELECT count(*) FROM meta WHERE key LIKE 'claim-wait:%' AND value<>''")[0][0],5))
  wait(lambda:self.sql("SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE c.kind='file' AND s.validity='current'")[0][0]==36,20)
  proofs['sharing_origins']=self.sql("SELECT count(*) FROM known_states WHERE origin_kind='inherited'")[0][0]
  proofs['sharing']=proofs['sharing'] or proofs['sharing_origins']>0
  self.stop(roots,parent);return proofs
 def series(self,n):
  rng=random.Random(254000+n);baseline='lookup-then-run-missing' if n%2 else 'lookup-only';timing=['before','during','after'][n%3];kind=['pass','failure','unreadable','older'][n%4]
  parent,remote,roots=self.clone(n,baseline,kind=='older');start_count=len((self.base/'starts').read_text().splitlines());row=dict(series=n,seed=254000+n,baseline=baseline,ref_timing=timing,ref_kind=kind,events=[],wrong_passes=0,verdict_mismatches=0,missing=0,never_settled=0)
  try:
   if timing=='before':self.publish(remote,kind)
   self.call(['start'],roots[0]);self.hook(roots[0],'0.test.mjs','SessionStart')
   if timing=='during':self.publish(remote,kind)
   with concurrent.futures.ThreadPoolExecutor(2) as pool:list(pool.map(lambda r:self.call(['start'],r),roots[1:]))
   if timing=='after':time.sleep(.15);self.publish(remote,kind)
   for step in range(rng.randint(2,5)):
    r=rng.choice(roots);i=rng.randrange(3);red=rng.choice([True,False]);(r/f'{i}.test.mjs').write_text(self.text(i,red,step+1));self.hook(r,f'{i}.test.mjs');row['events'].append(dict(edit=r.name,file=i,red=red))
    if step==0:
     action=['stop','kill','remove','restart','none'][n%5];row['events'].append(dict(action=action,root='q'))
     if action=='stop':self.call(['stop'],roots[2]);self.call(['start'],roots[2])
     elif action=='kill':
      for pid in self.pids(parent):
       if b'--serve-live' in P(f'/proc/{pid}/cmdline').read_bytes() or b'daemon' in P(f'/proc/{pid}/cmdline').read_bytes():
        with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGKILL)
      for x in roots:self.call(['start'],x)
     elif action=='remove':
      self.call(['stop'],roots[2]);self.git(['worktree','remove','--force',str(roots[2])],roots[0]);roots=roots[:2]
     elif action=='restart':
      for x in roots:self.call(['stop'],x)
      for x in roots:self.call(['start'],x)
    time.sleep(rng.uniform(.01,.08))
   # Settle every selected file, preserving failed verdicts. A named wait is
   # recorded separately since it can bypass a baseline sharing deferral.
   row['files']=[]
   for r in roots:
    for i in range(3):
     path=f'{i}.test.mjs';answer=self.call(['status','--json','--wait=12000',path],r,timeout=16)
     try:s=json.loads(answer['out'])
     except ValueError:s={}
     files=s.get('selection',{}).get('testFiles',[]);direct=run(['node','--test',path],r,self.env,5);expected='pass' if direct['code']==0 else 'fail';actual=files[0] if files else {}
     current=actual.get('state')=='current';verdict=actual.get('verdict');row['files'].append(dict(root=r.name,path=path,current=current,verdict=verdict,expected=expected,exit=answer['code'],wait=s.get('wait')))
     row['missing']+=not bool(files);row['never_settled']+=not current
     row['wrong_passes']+=bool(current and verdict=='pass' and expected=='fail');row['verdict_mismatches']+=bool(current and verdict!=expected)
   row['test_starts']=len((self.base/'starts').read_text().splitlines())-start_count-3*len(roots)
   row['status']='pass' if not any(row[k] for k in ('wrong_passes','verdict_mismatches','missing','never_settled')) else 'failed'
  except Exception as e:row['status']='harness-error';row['error']=repr(e);row['trace']=traceback.format_exc()
  finally:self.stop(roots,parent)
  return row

def main():
 a=argparse.ArgumentParser();a.add_argument('--bundles',type=P,required=True);a.add_argument('--out',type=P,required=True);a.add_argument('--version',choices=['head','stable'],required=True);a.add_argument('--shard',type=int,required=True);a.add_argument('--shards',type=int,default=15);o=a.parse_args();o.out.mkdir(parents=True,exist_ok=True);f=Fixture(o.bundles.resolve(),o.version);rows=[]
 try:
  f.setup();controls=f.control();(o.out/'controls.json').write_text(json.dumps(controls,indent=2));print(json.dumps(controls),flush=True)
  if not controls['import'] or not controls['sharing']:raise RuntimeError(('control precheck failed',controls))
  for n in range(150):
   if n%o.shards!=o.shard:continue
   row=f.series(n);row['version']=o.version;rows.append(row);(o.out/'rows.json').write_text(json.dumps(rows,indent=2));print(json.dumps({k:v for k,v in row.items() if k not in ('files','events','trace')}),flush=True)
 except Exception as e:(o.out/'harness-error.json').write_text(json.dumps(dict(error=repr(e),trace=traceback.format_exc()),indent=2));raise
 finally:
  (o.out/'commands.json').write_text(json.dumps(f.history,indent=2));f.cleanup()
if __name__=='__main__':main()
