import sys, json, random, threading, traceback, sqlite3
from pathlib import Path
from fixture import *

def emit(kind, **fields):
 print('ROUND '+json.dumps(dict(side=side,trial=trial,kind=kind,**fields),sort_keys=True),flush=True)

def fixture(v):
 x=Fixture(v)
 x.mark=x.home/'moments'
 x.go=x.home/'go'
 x.env['PROBE_MARK']=str(x.mark)
 x.env['PROBE_GO']=str(x.go)
 return x

def config(x, package=False, isolate=True):
 # Outside-root markers distinguish evaluated config, Vite's configResolved,
 # test execution and teardown. No timing-only claim of a hit.
 pkg="import 'words/load';" if package else ''
 write(x.root/'vitest.config.mjs',f'''import fs from 'node:fs';import {{loadEnv}} from 'vite';{pkg}
const mark=s=>fs.appendFileSync(process.env.PROBE_MARK,s+'\\n');
mark('config-enter');
export default async ({{mode}})=>{{
 mark('config-before');await new Promise(r=>setTimeout(r,90));
 const e=loadEnv(mode,process.cwd(),'');mark('config-loaded:'+e.OPT);
 await new Promise(r=>setTimeout(r,90));
 return {{plugins:[{{name:'moments',configResolved(){{mark('resolved')}}}}],test:{{cache:false,isolate:{str(isolate).lower()},include:['*.test.mjs'],env:{{OPT:{'process.env.OPT' if package else 'e.OPT'}}}}}}}}}
''')
 if package:
  p=x.root/'node_modules/words';p.mkdir()
  write(p/'package.json',json.dumps({'name':'words','version':'1.0.0','type':'module','exports':{'./load':'./load.mjs'}}))
  write(p/'load.mjs',"import fs from 'node:fs';import {parseEnv} from 'node:util';Object.assign(process.env,parseEnv(fs.readFileSync('.env.local','utf8')));")
 for f in tests:
  write(x.root/f,'''import fs from 'node:fs';import {it,afterAll} from 'vitest';import {x} from './source.mjs';
const mark=s=>fs.appendFileSync(process.env.PROBE_MARK,s+'\\n');
afterAll(()=>mark('test-end'));
it('value',async()=>{mark('test-start:'+process.env.OPT);await new Promise(r=>setTimeout(r,280));if(process.env.OPT!=='goodSYNTHETIC_1096')throw Error('wrong env '+process.env.OPT);});
''')

def answer(x,limit=9000):
 a=x.wait(limit=limit)
 # Take a non-demanding snapshot afterwards; it must not wake resting work.
 return vector(a),a

def rounds_a(shard,pilot=False,extra=False):
 rng=random.Random(109602+shard)
 stages=['pre-process','config-before','config-loaded','resolved','test-start','test-end','reuse','recreate']
 rng.shuffle(stages)
 for i,stage in enumerate(stages[:2] if pilot else stages):
  n=shard*8+i;v='5.0.3' if (n%2==0) != extra else '4.1.10'
  op='writer-human' if stage in ['test-start','reuse'] else ['AB','ABA','create','delete'][n%4]
  x=fixture(v)
  try:
   config(x,package=n%4==(1 if extra else 0),isolate=n%7!=0)
   write(x.root/'squeal.config.json',action({'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}))
   x.set(None if op=='create' else 'good')
   if op=='writer-human':
    p=x.root/tests[1];t=opt(p);t=t.replace("await new Promise(r=>setTimeout(r,280));",f"for(let i=0;i<200&&!fs.existsSync('{x.go}');i++)await new Promise(r=>setTimeout(r,5));if(fs.existsSync('{x.go}')){{fs.writeFileSync('.env.local','OPT=badWriter\\n');fs.writeFileSync('{x.home}/written','');fs.unlinkSync('{x.go}');}}");write(p,t)
   if op=='delete':
    # Deletion makes OPT undefined; final plain must fail.
    pass
   sleep(.12)
   hit=True;before='cold'
   if stage in ['reuse','recreate']:
    x.launch();before,_=answer(x)
    write(x.mark,'')
    if stage=='recreate':
     p=x.root/'vitest.config.mjs';write(p,opt(p)+'\n// recreate\n')
    else:x.source(2)
    hit=sync(x.mark,'config-before' if stage=='recreate' else 'test-start')
   else:
    # Start asynchronously so even process and creation windows are sampled.
    th=threading.Thread(target=x.launch);th.start()
    if stage!='pre-process':hit=sync(x.mark,stage)
   sleep(rng.uniform(0,.085))
   moment=opt(x.mark).splitlines()
   if op=='writer-human':
    # A test writes B, then the controller writes a distinct B value.
    # Modify only before launch would miss reuse; use an external go gate.
    # This operation's writer is an actual Node process, like a generator.
    write(x.go,'')
    for _ in range(200):
     if (x.home/'written').exists():break
     sleep(.005)
    hit=hit and (x.home/'written').exists();sleep(.03);x.set('bad')
   elif op=='ABA':
    x.set('bad');sleep(.035);x.set('good')
   else:x.set(None if op=='delete' else 'bad')
   if stage not in ['reuse','recreate']:th.join()
   end,s=answer(x)
   sleep(.3);last=vector(x.status(*tests));plain=x.plain()
   emit('A',n=n,v=v,stage=stage,op=op,hit=hit,moment=moment,before=before,end=end,last=last,plain=plain,trace=opt(x.mark).splitlines(),reason=s['selection'].get('reason'))
  except Exception as e:emit('unfinished',n=n,error=str(e));traceback.print_exc()
  finally:x.close()

def rounds_b(kind,pilot=False):
 for n in range(1 if pilot else 10):
  v='5.0.3' if n%2==0 else '4.1.10';x=fixture(v)
  try:
   x.set('good');config(x)
   # This one-shot generator in another test leaves B visible until the
   # reader has taken it, then restores A. Later runs and plain see A.
   gate=x.home/'reader';writing=x.home/'writing';once=x.home/'once'
   writer=f'''import fs from 'node:fs';import {{it}} from 'vitest';it('writer',async()=>{{
    if(!fs.existsSync('{once}')){{fs.writeFileSync('{once}','');fs.writeFileSync('.env.local','OPT=bad\\n');fs.writeFileSync('{writing}','');
    for(let i=0;i<200&&!fs.existsSync('{gate}');i++)await new Promise(r=>setTimeout(r,5));
    fs.writeFileSync('.env.local','OPT=goodSYNTHETIC_1096\\n');}}
   }});'''
   write(x.root/tests[1],writer)
   wait=f"for(let i=0;i<200&&!fs.existsSync('{writing}');i++)await new Promise(r=>setTimeout(r,5));"
   reads={
    'fs':"fs.readFileSync('.env.local','utf8').trim().split('=')[1]",
    'once':"(await import('./once.mjs')).value",
    'load':"(delete process.env.OPT,process.loadEnvFile('.env.local'),process.env.OPT)",
    'child':"execFileSync(process.execPath,['-e',\"process.stdout.write(require('fs').readFileSync('.env.local','utf8').trim().split('=')[1])\"],{encoding:'utf8'})",
    'global':"process.env.READER",
   }
   write(x.root/'once.mjs',"import fs from 'node:fs';export const value=fs.readFileSync('.env.local','utf8').trim().split('=')[1];")
   # An ordinary test-level reader starts after its sibling wrote B.
   read=reads[kind]
   body=f"{wait}const value={read};fs.appendFileSync('{x.mark}','reader:'+value+'\\n');fs.writeFileSync('{gate}','');if(value!=='bad')throw Error('reader saw '+value);"
   if kind=='global':
    # Global setup cannot wait on a test which has not started yet. Its
    # imported generator is the sibling writer in this case.
    write(x.root/'generator.mjs',f"import fs from 'node:fs';export function generate(){{if(fs.existsSync('{once}'))return false;fs.writeFileSync('{once}','');fs.writeFileSync('.env.local','OPT=bad\\n');return true}}")
    write(x.root/'setup.mjs',f"import fs from 'node:fs';import {{generate}} from './generator.mjs';export default function(){{const did=generate();process.env.READER=fs.readFileSync('.env.local','utf8').trim().split('=')[1];fs.appendFileSync('{x.mark}','reader:'+process.env.READER+'\\n');if(did)fs.writeFileSync('.env.local','OPT=goodSYNTHETIC_1096\\n');}}")
    p=x.root/'vitest.config.mjs';write(p,opt(p).replace("cache:false,","cache:false,globalSetup:'./setup.mjs',"))
    write(x.root/tests[1],"import {it} from 'vitest';it('writer control',()=>{});")
    body="const value=process.env.READER;if(value!=='bad')throw Error('reader saw '+value);"
   write(x.root/tests[0],f"import fs from 'node:fs';import {{execFileSync}} from 'node:child_process';import {{it}} from 'vitest';it('reader',async()=>{{{body}}});")
   sleep(.12);x.launch();end,s=answer(x,11000);sleep(.3);last=vector(x.status(*tests))
   trace=opt(x.mark).splitlines();plain=x.plain()
   emit('B',reader=kind,n=n,v=v,end=end,last=last,plain=plain,trace=trace,selection=s['selection'])
  except Exception as e:emit('unfinished',n=n,reader=kind,error=str(e));traceback.print_exc()
  finally:x.close()

if trial=='pilot':rounds_a(0,True);rounds_b('load',True)
elif trial.startswith('A'):rounds_a(int(trial[1:]))
elif trial.startswith('X'):rounds_a(int(trial[1:]),extra=True)
elif trial.startswith('B'):rounds_b(trial[1:])

def writers(kind):
 active=[]
 try:
  for v in ['5.0.3','4.1.10']:
   x=Fixture(v,kind)
   if kind=='restore':write(x.root/'.env','TMP=0\n')
   if kind in ['same','setup','pull']:write(x.root/'.env.local','GENERATED=1\n')
   if kind=='pull':
    write(x.root/'generate.cjs',"require('node:fs').writeFileSync('.env.local','GENERATED=1\\n')")
    write(x.root/'setup.mjs',"import {execFileSync} from 'node:child_process';export default function(){execFileSync(process.execPath,['generate.cjs'])}")
   x.launch();s=x.wait(limit=12000)
   active.append((x,vector(s),opt(x.marker).count('\n')))
  sleep(122)
  for x,first,count in active:
   last=x.status(*tests);after=opt(x.marker).count('\n')
   emit('W',writer=kind,v=x.v,first=first,last=vector(last),entries=[count,after],plain=x.plain(),selection=last['selection'])
 finally:
  for x,_,_ in active:x.close()

if trial.startswith('W'):writers(trial[1:])

def timing(v):
 x=Fixture(v,'normal')
 try:
  x.envname='.env';x.set('good');x.launch()
  before=vector(x.wait());assert before=='pppp',before
  p=x.root/'vitest.config.mjs'
  # Measure from replacing the env bytes to the first result reported by
  # named status. Distinct content for each key, no return to cached values.
  for n in range(10):
   desired='bad' if n%2==0 else 'good'
   letter='f' if desired=='bad' else 'p'
   entries=opt(x.marker).count('\n')
   t=start();x.set(desired+str(n));first=None;final=None
   while ms(t) < 15000:
    last=vector(x.status(*tests));elapsed=ms(t)
    if letter in last and first is None:first=elapsed
    if last==letter*4:
     final=elapsed;break
    sleep(.025)
   emit('timing',v=v,n=n,first=first,final=final,last=last,entries=opt(x.marker).count('\n')-entries)
 finally:x.close()
if trial=='timing':
 for version in ['5.0.3','4.1.10']:timing(version)
