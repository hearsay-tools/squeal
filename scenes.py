from program import *
import random
# Preserve both symlinks and hard link relationships without sharing files with the original.
def cold(f,project='',exclude=''):
 ext=Path(tempfile.mkdtemp(dir=f.base));c=ext/'r';links={}
 def copy(src,dst):
  st=os.stat(src);k=(st.st_dev,st.st_ino)
  if k in links:os.link(links[k],dst)
  else:shutil.copy2(src,dst);links[k]=dst
 shutil.copytree(f.path,c,ignore=shutil.ignore_patterns('.git','node_modules'),symlinks=True,copy_function=copy); (c/'node_modules').mkdir();(c/'node_modules/vitest').symlink_to(root/'node_modules/vitest');(ext/'go').touch();(ext/'cold').touch()
 if (f.path/'node_modules/@vitest').exists():(c/'node_modules/@vitest').symlink_to(root/'node_modules/@vitest')
 sp.run(['/usr/bin/git','init','-q'],cwd=c,env=f.env,check=True)
 for file in f.git('ls-files','-z').stdout.split('\0'):
  if file and (c/file).is_file():sp.run(['/usr/bin/git','add','-f','--',file],cwd=c,env=f.env,check=True)
 args=['node','node_modules/vitest/vitest.mjs','run','--reporter=json','--outputFile=../result.json']
 if project:args+=['--project',project]
 if exclude:args+=[exclude]
 z=sp.run(args,env=f.env,cwd=c,capture_output=True,text=True,timeout=40)
 try:
  rows=json.loads((ext/'result.json').read_text())['testResults']; assert rows and all(len(r['assertionResults'])>0 or r['status']=='failed' for r in rows),rows
  return [[project or str((r['assertionResults'] or [{}])[0].get('title',''))[1:],Path(r['name']).name,'fail' if r['status']=='failed' else 'pass',str((r['assertionResults'] or [{}])[0].get('failureMessages',[r.get('message','')])[0:1])[:115]] for r in rows]
 except Exception:raise RuntimeError('cold',z.stdout[-400:],z.stderr[-400:])
class P(Fixture):
 def __init__(self,id):
  super().__init__(id); self.cmd=[binary];self.put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}');self.put('.gitignore','node_modules/\ngen/\n')
  if label=='S':self.cmd=['node',host];self.env.pop('SQUEAL_RUNNER_HOST');self.env.pop('SQUEAL_BIN')
 def cli(self,*args,**kw):return self.run(*self.cmd,*args,**kw)
 def wait(self,n,atleast=0):
  t=now();last=None;since=t
  while now()-t<15:
   keys=self.sql('select project,path,revision,pending from test_file_keys order by project,path');counts=self.counts();s=(keys,counts)
   if last!=s:last=s;since=now()
   if len(keys)==n and sum(counts.values())>=atleast and all(not k[-1] for k in keys) and now()-since>1.3:return
   if label=='S' and not keys and now()-t>5:return
   time.sleep(.15)
  print('IDLE LIMIT',last,flush=True)
 def snap(self,projects=[''],coldcheck=True):
  z=self.cli('status','--json','.',check=False);j=json.loads(z.stdout);files=j.get('selection',{}).get('testFiles',[])
  status=[[x['project'],x['path'],x['state'],x.get('verdict')] for x in files]
  raw=self.sql("select c.project,test_path,r.outcome,r.key=t.key,r.revision,r.run_id,runs.test_files,substr(r.key,1,14) from results r join checks c on r.check_id=c.id join test_file_keys t on c.project=t.project and c.test_path=t.path left join runs on r.run_id=runs.id where kind='test'")
  saved=[[p,name,out,cur,rev,run[-5:],len(json.loads(files)) if files else None,key] for p,name,out,cur,rev,run,files,key in raw]
  expected=[x for proj in projects for x in cold(self,proj)] if coldcheck else []
  wrong=[]
  for p,name,out,*rest in expected:
   if out=='pass':continue
   if [p,name,'current','pass'] in status or any(r[:4]==[p,name,'pass',1] for r in saved):wrong.append([p,name])
  return dict(status=status,saved=saved,cold=expected,wrong=wrong,count=sum(self.counts().values()))
 def stop(self):self.cli('stop',timeout=90,check=False)

def primary(i):
 kind=['plain','fresh','shared','sharedvm','separate','hard','sym','dir','gone','rename','same','conditional','through','plugin','hard-after','sym-after'][i]; f=P('a');m=f.path/'gen/m.mjs';side=m.with_name('side.mjs');f.put('src','1');f.put('gen/side.mjs','export default 7');f.put('gen/m.mjs','export default 1');two=kind in ['shared','sharedvm','separate'];projects=['one','two'] if two else [''];test=dict(cache=False,include=['*.test.mjs'],pool='vmThreads' if kind=='sharedvm' else 'forks',maxWorkers=2)
 if two:test['projects']=[dict(extends=True,test=dict(name=k,env=dict(ID=k,V=str(j+1)))) for j,k in enumerate(projects)]
 extra='' if kind!='plugin' else ''',plugins:[{name:'gen',transform(code,id){if(id.endsWith('/gen/m.mjs')){const p=import.meta.dirname+'/gen/options';this.addWatchFile(p);return code+' + '+fs.readFileSync(p,'utf8')}}}]'''
 f.put('gen/options','0');f.put('vitest.config.mjs',"import fs from 'node:fs';export default {test:"+json.dumps(test)+extra+'}');
 body='''import fs from 'node:fs';import {it,expect} from 'vitest';it('work',async()=>{const x=Number(fs.readFileSync('src','utf8')); const v=Number(process.env.V||x);const p=process.cwd()+'/gen/'+NAME+'.mjs';if(COND)fs.writeFileSync(p,'export default '+v);WAIT const y=(await import(/* @vite-ignore */ p)).default;fs.appendFileSync('../count',JSON.stringify([process.env.ID,x,v,y])+'\\n');CHECK expect(y).toBe(1)})'''
 body=body.replace('NAME',"'m'+process.hrtime.bigint()" if kind=='fresh' else 'process.env.ID' if kind=='separate' else "'m'").replace('COND',"x===1" if kind=='conditional' else 'true').replace('WAIT',"await new Promise(r=>setTimeout(r,80));" if two else '').replace('CHECK',"expect(fs.readFileSync('gen/side.mjs','utf8')).toBe('export default 7');" if kind in ['hard','sym','hard-after','sym-after'] else '')
 f.put('a.test.mjs',body);f.git('add','-A');f.git('commit','-qm','start');steps=[]
 try:
  f.cli('start');f.wait(len(projects),1);steps.append(f.snap(projects));
  if kind in ['sym','hard','dir','gone','sym-after','hard-after']:
   m.rename(m.with_name('old'))
   if kind.startswith('sym'):m.symlink_to('side.mjs')
   elif kind.startswith('hard'):os.link(side,m)
   elif kind=='dir':m.mkdir()
   elif kind=='gone':m.parent.rename(f.path/'away')
  elif kind=='plugin':f.put('gen/options','4')
  elif kind=='rename':f.put('gen/new','export default 8');m.with_name('new').replace(m)
  elif kind=='through':m.with_name('alias').symlink_to('m.mjs');f.put('gen/alias','export default 3')
  else:
   dt=m.stat();f.put('gen/m.mjs','export default 8');os.utime(m,ns=(dt.st_atime_ns,dt.st_mtime_ns))
  f.wait(len(projects));steps.append(f.snap(projects))
  if kind not in ['dir','gone','sym','hard']:
   f.put('src','2');f.wait(len(projects));steps.append(f.snap(projects))
  print('PRIMARY',label,kind,json.dumps(steps),flush=True)
 finally:f.stop()
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  jobs={pool.submit(primary,i):i for i in range(16)}
  for z in concurrent.futures.as_completed(jobs):
   try:z.result()
   except Exception:print('BAD',label,jobs[z],flush=True);traceback.print_exc()
