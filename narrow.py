from scenes import *
def run(i):
 f=P('solo');projects=['one','two'];pool=['forks','threads'][i%2];setup=i%4<2;shared=i%8<4;fresh=i>=8
 f.put('squeal.config.json','{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"},"runner":{"tierSize":1,"backlogTierSize":1}}')
 cfg=dict(cache=False,include=['*.test.mjs'],pool=pool,maxWorkers=2,isolate=i%3!=0,projects=[])
 for j,proj in enumerate(projects):
  t=dict(name=proj,env=dict(ID=proj,V=str(j+1)))
  if setup:t['setupFiles']=['setup'+proj+'.mjs'];t['env'].pop('V');f.put('setup'+proj+'.mjs','process.env.V="'+str(j+1)+'"')
  cfg['projects'].append(dict(extends=True,test=t));f.put('src'+proj,'0')
 f.put('vitest.config.mjs','export default '+json.dumps(dict(test=cfg)));f.put('common','0');f.put('gen/m.mjs','export default 1')
 name="'m'" if shared else 'id';name+='+process.hrtime.bigint()' if fresh else ''
 body='''import fs from 'node:fs'; import {it,expect} from 'vitest';const id=process.env.ID;it('a'+id,async()=>{
const v=Number(process.env.V);const x=Number(fs.readFileSync('src'+id,'utf8'));const c=Number(fs.readFileSync('common','utf8'));let y=0;
if(x){const p=process.cwd()+'/gen/'+(NAME)+'.mjs';fs.writeFileSync(p,'export default '+(v*x));await new Promise(r=>setTimeout(r,75));y=(await import(/* @vite-ignore */ p)).default}
fs.appendFileSync('../count',JSON.stringify([id,x,c,y])+'\\n');expect(y).toBe(x?v:0)})'''.replace('NAME',name)
 f.put('a.test.mjs',body);f.git('add','-A');f.git('commit','-qm','both');steps=[]
 try:
  f.cli('start')
  for file,value in [('',''),('srcone','1'),('srctwo','1'),('srcone','2'),('common','1')]:
   if file:f.put(file,value)
   f.wait(2,2);s=f.snap(projects);joint=cold(f);s['joint']=[r[:3] for r in joint];s['cold']=[r[:3] for r in s['cold']];s['runs']=f.sql("select test_files from runs order by id desc limit 2");steps.append(s)
  print('SOLO',label,i,json.dumps(dict(pool=pool,setup=setup,shared=shared,fresh=fresh,steps=steps,log=list(f.counts())[:12]),separators=(',',':')),flush=True)
 finally:f.stop()
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  jobs={pool.submit(run,i):i for i in (range(16) if label=="H" else [0,1,2,3,4,8])}
  for z in concurrent.futures.as_completed(jobs):
   try:z.result()
   except Exception:print('BAD',label,jobs[z],flush=True);traceback.print_exc()
