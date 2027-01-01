from program import *
import random
kinds=['direct','nested','dual','raw','url','link','virtual','outside','half','gone','reset','mock','sibling','projects','plain','alias','extension','twice','barrel','peer','again','overlap']
# A generated file with a per-run value; text read back is recorded outside the worktree.
def run(i):
 rng=random.Random(1374000+i); kind=kinds[i%len(kinds)]; f=Fixture('d');x0=1;x1=rng.choice([2,4,8]);want='x' if i//20%2==0 else '1';projects=kind=='projects'; two=kind in ['sibling','peer','plain'];n=2 if two or projects else 1
 f.put('.gitignore','node_modules/\nout/\n');f.put('squeal.config.json','{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}');(f.path/'out').mkdir(); f.put('value.txt',str(x0));f.put('stable.mjs','export default 4');f.put('out/m.mjs','export default 1');f.put('out/top.mjs',"export {default} from './m.mjs'");f.put('out/barrel.mjs',"export {default} from './top.mjs'");(f.path/'link').symlink_to('out');(f.base/'outside.mjs').write_text('export default 1')
 pool=rng.choice(['threads','forks']);isolate=rng.choice([False,True]);test=dict(cache=False,include=['*.test.mjs'],pool=pool,isolate=isolate,maxWorkers=2)
 if projects:test['projects']=[dict(test=dict(name=k,include=['*.test.mjs'],pool=pool,isolate=isolate,env=dict(ID=k))) for k in ['a','b']]
 extra=''
 if kind=='virtual':extra=''',plugins:[{name:'test-virtual',resolveId(id){if(id==='virtual:stamp')return '\\0stamp'},load(id){if(id==='\\0stamp'){const p=import.meta.dirname+'/out/m.mjs';this.addWatchFile(p);return fs.readFileSync(p,'utf8')}}}]'''
 f.put('vitest.config.mjs',"import fs from 'node:fs';export default {resolve:{alias:{'@out':import.meta.dirname+'/out'}},test:"+json.dumps(test)+extra+'}')
 file="dir+'/out/m.mjs'" if kind!='outside' else "dir+'/../outside.mjs'"
 target={'nested':"dir+'/out/top.mjs'",'barrel':"dir+'/out/barrel.mjs'",'raw':"p+'?raw'",'url':"p+'?url'",'link':"dir+'/link/m.mjs'",'virtual':"'virtual:stamp'",'alias':"'@out/m.mjs'",'extension':"dir+'/out/m'",'plain':"dir+'/out/top.mjs'",'twice':"p+'?v=2'"}.get(kind,'p')
 pre="";after="";val='got';write="fs.writeFileSync(p,'export default '+x);"
 if kind=='raw':val='Number(got.split(" ").at(-1))'
 if kind=='url':val='got.includes("m.mjs")?x:0'
 if kind=='dual':pre="import z from './stable.mjs';";after="expect(z).toBe(4);await load(dir+'/out/top.mjs');"
 if kind=='reset':after="vi.resetModules();expect(await load(p)).toBe(got);"
 if kind=='mock':pre="vi.mock('./stable.mjs',()=>({default:91}));import z from './stable.mjs';";after="expect(z).toBe(91);expect(await load(dir+'/stable.mjs')).toBe(91);"
 if kind=='twice':write="fs.writeFileSync(p,'export default -1');await load(p+'?v=1');"+write
 if kind in ['half','gone']:
  change="fs.writeFileSync(p,'export default (')" if kind=='half' else "fs.renameSync(p,p+'.old')"
  write="if(x!==1){"+change+";try{await load(p)}catch{};vi.resetModules();}"+write
 if kind=='again':write="fs.writeFileSync(p,'export default -1');await load(p);vi.resetModules();"+write
 if kind=='overlap':write="const first=await load(p);vi.resetModules();"+write;after="expect([1,x]).toContain(first);"
 if kind=='projects':file="dir+'/out/'+process.env.ID+'.mjs'"
 code='''import {vi,it,expect} from 'vitest';import fs from 'node:fs'; PRE
const load=async path=>(await import(/* @vite-ignore */ path)).default;
it('a',async()=>{const dir=import.meta.dirname;const x=Number(fs.readFileSync(dir+'/value.txt','utf8'));const p=FILE;
WRITE const got=await load(TARGET); const y=VALUE;fs.appendFileSync(dir+'/../count',JSON.stringify([process.env.ID||'a',x,y])+'\\n');
AFTER expect(y).toBe(WANT);})'''
 for a,b in dict(PRE=pre,FILE=file,WRITE=write,TARGET=target,VALUE=val,AFTER=after,WANT=want).items():code=code.replace(a,b)
 f.put('a.test.mjs',code)
 if two:
  if kind=='sibling':f.put('b.test.mjs',code.replace("it('a'","it('b'").replace("||'a'","||'b'"))
  if kind=='peer':f.put('b.test.mjs',"import {it,expect} from 'vitest';import x from './stable.mjs'; it('b',async()=>{const a=await import(/* @vite-ignore */ import.meta.dirname+'/stable.mjs');expect(a.default).toBe(x)})")
  if kind=='plain':f.put('b.test.mjs',"import {it,expect} from 'vitest';import x from './out/m.mjs'; it('b',async()=>{expect([1,2,4,8]).toContain(x)})")
 f.git('add','-A');f.git('commit','-qm','before')
 def texts():return [json.loads(k) for k in f.log.read_text().splitlines()] if f.log.exists() else []
 try:
  f.run(binary,'start');f.hook(True);t=now()
  while now()-t<7 and len(texts())<(2 if projects else 1):time.sleep(.03)
  time.sleep(rng.choice([.08,.14,.25]));f.put('value.txt',str(x1));f.hook();t=now()
  while now()-t<7 and not any(l[1]==x1 for l in texts()):time.sleep(.08)
  f.idle(n,0);f.hook();s=f.snapshot();seen=texts()
  # Fresh working directory with same files, symlinks, external dependency and runner.
  ext=f.base/'ref';c=ext/'r';shutil.copytree(f.path,c,ignore=shutil.ignore_patterns('.git','node_modules'),symlinks=True);shutil.copy(f.base/'outside.mjs',ext/'outside.mjs');(c/'node_modules').mkdir();(c/'node_modules/vitest').symlink_to(root/'node_modules/vitest');sp.run(['/usr/bin/git','init','-q'],cwd=c,env=f.env,check=True)
  z=sp.run(['node','node_modules/vitest/vitest.mjs','run','--reporter=json','--outputFile=../result.json'],env=f.env,cwd=c,capture_output=True,text=True,timeout=35)
  data=json.loads((c.parent/"result.json").read_text());cold=sorted((Path(r['name']).name,'fail' if r['status']=='failed' else 'pass') for r in data['testResults']);assert len(cold)==n,(z.returncode,z.stderr[-300:],z.stdout[-400:])
  # Compare every final current-key row to the cold verdict. Count stale test failures separately.
  final=f.snapshot();wrong=[];stale=[]
  for proj,p,out,cur in final['saved']:
   if cur and (p,out) not in cold:wrong.append(['saved',proj,p,out])
  for proj,p,state,out in final['status']:
   if state=='current' and (p,out) not in cold:wrong.append(['shown',proj,p,out])
  for proj,p,out,v,_ in final['states']:
   if out in ['pass','fail'] and (p,out) not in cold and (v=='current' or out=='fail'):stale.append([p,v,out])
  old=[l for l in seen if l[1]==x1 and l[2]!=x1];keyed=[l for l in final['saved'] if l[-1]]
  hist=f.sql("select c.project,test_path,r.outcome,r.revision,r.key=t.key from results r join checks c on r.check_id=c.id join test_file_keys t on t.project=c.project and t.path=c.test_path where c.kind='test'")
  revs=f.sql("select number,changes from revisions where changes like '%value.txt%'")
  row=dict(hist=hist,revs=revs,i=i,kind=kind,pool=pool,iso=isolate,want=want,seen=seen,cold=cold,wrong=wrong,stale=stale,old=old,keyed=keyed,status=final['status'],heard=final['heard']);print('SEED',label,json.dumps(row),flush=True)
  if wrong or stale:print('DISAGREE',i,json.dumps([s,final]),flush=True)
 finally:f.stop()
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  tasks=[pool.submit(run,i) for i in range(int(sys.argv[2]),int(sys.argv[3]))]
  for task in tasks:
   try:task.result()
   except Exception:traceback.print_exc()
