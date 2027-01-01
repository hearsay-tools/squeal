from scenes import *
kinds='plain fresh readbefore loadbefore rawbefore listbefore append stream twice later condition oldboth ignored generator parent ignore track branch restart undo race racework raceprog racerename racesym racehard sibling projects separate setup worker child retry coverage fake unignored'.split()
def run(seed):
 rng=random.Random(seed); k=kinds[seed%len(kinds)]; f=P('seed'); m=f.path/'gen/m.mjs'; gen=m.parent; src='src'; old='export default 1'; race=k.startswith('race'); fresh=k in ('fresh','unignored'); two=k in ('projects','separate','setup') or (k in ('fresh','condition','plain','readbefore','twice','oldboth') and seed//len(kinds)%2); projects=['one','two'] if two else ['']; sibling=k=='sibling'; both=sibling or (not race and k not in ('unignored','loadbefore','readbefore','coverage','parent','generator','setup','projects','separate') and rng.choice([True,False])); names=['a','b'] if both else ['a']; pool=['forks','threads','forks','threads','vmThreads','forks'][(seed//len(kinds))%6]; isolate=seed//len(kinds)%3!=1;cfg=dict(cache=False,include=['*.test.mjs'],pool=pool,maxWorkers=2,isolate=isolate,retry=1 if k=='retry' else 0)
 if k=='coverage':
  f.put('squeal.config.json','{"coverage":{"enabled":true},"baseline":{"onStart":"lookup-then-run-missing"}}');(f.path/'node_modules/@vitest').mkdir();(f.path/'node_modules/@vitest/coverage-v8').symlink_to(root/'node_modules/@vitest/coverage-v8');cfg['coverage']=dict(enabled=True,provider='v8',reporter=['text'])
 if two:
  cfg['projects']=[]
  for i,proj in enumerate(projects):
   t=dict(name=proj,env=dict(ID=proj,V=str(i+1) if k=='projects' else '1'))
   if k=='setup':t['setupFiles']=['setup'+proj+'.mjs']; f.put('setup'+proj+'.mjs','process.env.V="'+str(i+1)+'"')
   cfg['projects'].append(dict(extends=True,test=t)); f.put(src+proj,'1')
 f.put('vitest.config.mjs','export default '+json.dumps(dict(test=cfg)));f.put(src,'1');f.put('gen/option','1');f.put('gen/m.mjs',old);f.put('gen/b.mjs',old);f.put('make.mjs',"export default x=>'export default '+x");
 if k=='unignored':f.put('.gitignore','node_modules/\n')
 for name in names:
  p="'m'" if name=='a' or sibling else "'b'";p+='+process.hrtime.bigint()' if fresh else '+id' if k=='separate' else ''
  pre='';post='';check='';write='fs.writeFileSync(p,data);';delay=''; expect='1' if name=='a' else 'x';init='';code="'export default '+x";v='Number(process.env.V||1)';opts="Number(fs.readFileSync('gen/option','utf8'))" if k=='ignored' else '1'
  if k=='generator':init="import make from './make.mjs';";code='make(x)'
  if k in ('readbefore','oldboth'):pre="const prev=fs.readFileSync(p,'utf8');";post="fs.readFileSync(p,'utf8');";check="expect(prev).toBe('export default 1');";expect='x' if k=='readbefore' else '1'
  if k in ('loadbefore','rawbefore'):pre="const prev=(await import(/* @vite-ignore */ "+("p+'?raw'" if k=='rawbefore' else 'p')+")).default;vi.resetModules();";check="expect(prev).toBe("+("'export default 1'" if k=='rawbefore' else '1')+");"
  if k=='listbefore':pre="const prev=fs.readdirSync('gen');";check="expect(prev).toContain('m.mjs');"
  if k=='append':write="fs.writeFileSync(p,'export default ');fs.appendFileSync(p,String(x));"
  if k=='stream':write="await new Promise((ok,bad)=>fs.createWriteStream(p).on('error',bad).on('close',ok).end(data));"
  if k=='twice':write="fs.writeFileSync(p,'export default 7');const first=(await import(/* @vite-ignore */ p)).default;expect(first).toBe(7);vi.resetModules();fs.writeFileSync(p,data);"
  if k=='later':write="await sleep(12);await fs.promises.writeFile(p,data);"
  if k=='condition':write='if(x===1)fs.writeFileSync(p,data);'
  if k=='worker':write='''await new Promise((ok,bad)=>new Worker("require('node:fs').writeFileSync(...require('node:worker_threads').workerData)",{eval:true,workerData:[p,data]}).once('error',bad).once('exit',ok));'''
  if k=='child':write='''execFileSync(process.execPath,['-e',"require('node:fs').writeFileSync(...process.argv.slice(1))",p,data]);'''
  if k=='fake':pre="vi.useFakeTimers({toFake:['Date']});vi.setSystemTime(2000000000000);";post="vi.setSystemTime(1000);vi.useRealTimers();"
  if k=='retry':init='let attempts=0;';check="expect(++attempts).toBeGreaterThan(1);"
  if race:expect="2";delay="fs.writeFileSync('../entered','1');for(let i=0;i<500&&!fs.existsSync('../go');i++)await sleep(10);"
  if sibling:
   if name=='a':delay="fs.writeFileSync('../entered','1');for(let i=0;i<90&&!fs.existsSync('../other');i++)await sleep(10);";expect='2'
   else:pre="for(let i=0;i<90&&!fs.existsSync('../entered');i++)await sleep(10);";code="'export default 2'";post="fs.writeFileSync('../other','1');";expect='2'
  if k in ('projects','setup'):delay='await sleep(40);'
  body=f'''import fs from 'node:fs'; import {{it,expect,vi}} from 'vitest';import {{execFileSync}} from 'node:child_process';import {{Worker}} from 'node:worker_threads';{init}
const id=process.env.ID||'';const sleep=t=>new Promise(r=>setTimeout(r,t));
it('{name}'+id,async()=>{{const p=process.cwd()+'/gen/'+({p})+'.mjs';const x=Number(fs.readFileSync('src'+id,'utf8'))*{v}*{opts};const data={code};{pre}{write}{post}{delay}
const y=(await import(/* @vite-ignore */ p)).default;fs.appendFileSync('../count',JSON.stringify([id,'{name}',x,y])+'\\n');{check}expect(y).toBe({expect})}})'''
  f.put(name+'.test.mjs',body)
 f.git('add','-A');f.git('commit','-qm','initial');src+='one' if two else ''
 if k=='branch':f.git('switch','-qc','other');f.put(src,'2');f.git('commit','-qam','change');f.git('switch','-q','main')
 if k=='racework':f.git('worktree','add','--detach','../second','HEAD')
 steps=[];seen=set(); n=len(projects)*len(names); edited=[]
 def edit(style,val):
  st=m.stat();data='export default '+str(val)
  if style in ('raceprog','racework'):
   sp.run(['node','-e',"require('node:fs').writeFileSync('../r/gen/m.mjs',process.argv[1])",data],cwd=f.base/'second' if style=='racework' else f.path,env=f.env,check=True)
  elif style=='racerename':tmp=gen/'temp';tmp.write_text(data);tmp.replace(m)
  elif style in ('racehard','racesym'):
   alias=gen/('alias'+str(len(edited)));os.link(m,alias) if style=='racehard' else alias.symlink_to(m.name);alias.write_text(data)
  else:m.write_text(data)
  os.utime(m,ns=(st.st_atime_ns,st.st_mtime_ns));edited.append([style,val])
 def snap(need=0):
  f.wait(n,need);s=f.snap(projects);new=[]
  for a in s['saved']:
   if a[2]=='pass':
    unique=tuple(a[:2]+a[4:]);
    if unique not in seen:new.append(a);seen.add(unique)
  passed={tuple(a[:2]) for a in s['saved'] if a[2:4]==['pass',1]}|{tuple(a[:2]) for a in s['status'] if a[2:]==['current','pass']}|{tuple(a[:2]) for a in new};expected={tuple(a[:2]):a[2] for a in s['cold']};assert len(expected)==n,(expected,n)
  wrong=[list(a) for a in passed if expected.get(a)!='pass'];extra=[]
  if sibling and passed:
   for proj,name in sorted(passed):
    result=cold(f,proj,name)[0];extra.append(result[:3]);
    if result[2]!='pass':wrong.append([proj,name,'alone'])
  if two and passed:extra+=[row[:3] for row in cold(f)]
  if k=='unignored' and passed:wrong.append(['refuse','unignored'])
  steps.append(dict(count=s['count'],status=s['status'],new=new,passed=sorted(passed),cold=[r[:3] for r in s['cold']],extra=extra,wrong=wrong,details=[r[3].split('\\n')[0] for r in s['cold']] if wrong else []))
 try:
  f.cli('start')
  if race:
   start=now()
   while not (f.base/'entered').exists() and now()-start<20:time.sleep(.02)
   assert (f.base/'entered').exists();edit(k,2);(f.base/'go').touch()
  snap(1)
  if fresh:m=max(gen.glob('m*.mjs'),key=lambda a:a.stat().st_mtime_ns)
  edit(k if race else rng.choice(['race','racerename','racesym','raceprog']),rng.choice([3,5,7]))
  if k=='ignored':f.put('gen/option','2')
  elif k=='generator':(f.path/'make.mjs').rename(f.path/'disabled')
  elif k=='parent':gen.rename(f.path/'disabled')
  elif k=='ignore':f.put('.gitignore','node_modules/\n')
  elif k=='track':f.git('add','-f','gen/m.mjs')
  elif k=='branch':f.git('switch','-q','other')
  elif k=='restart':f.stop();f.cli('start')
  elif k=='undo':f.put(src,'2')
  elif k=='listbefore':m.rename(gen/'prior')
  elif k in ('setup','projects','separate'):f.put('srctwo','2' if k=='separate' else '0.5')
  snap()
  if k=='generator':(f.path/'disabled').rename(f.path/'make.mjs')
  if k=='parent':(f.path/'disabled').rename(gen)
  if k=='branch':f.git('switch','-q','main')
  elif k=='undo':f.put(src,'1')
  else:f.put(src,'2')
  snap()
  print('CASE',label,seed,k,json.dumps(dict(pool=pool,isolate=isolate,projects=projects,names=names,edits=edited,steps=steps,log=list(f.counts())[:12]),separators=(',',':')),flush=True)
 finally:f.stop()
if __name__=='__main__':
 seeds=[int(s) for s in sys.argv[2:]] or range(216)
 with concurrent.futures.ThreadPoolExecutor(4) as pool:
  jobs={pool.submit(run,i):i for i in seeds}
  for z in concurrent.futures.as_completed(jobs):
   try:z.result()
   except Exception:print('BAD',label,jobs[z],flush=True);traceback.print_exc()
