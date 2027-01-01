from project import *
import concurrent.futures as cf,traceback
from collections import Counter
paths=['fixtures/own/in.txt','fixtures/own-near/in.txt','temporary/old-4GDdCwDrAdnFvyfVGya/ssr/f','fixtures/input.txt','fixtures/via.txt']
file='test/read.test.mjs'
def write(f):
 cfg=dict(coverage={'enabled':False},baseline={'onStart':'lookup-then-run-missing'})
 if f.runner=='node-test':cfg.update(nodeTest=[dict(name='app',include=['test/*.test.mjs'])],inputs=paths+['made/later.txt'])
 f.put('squeal.config.json',json.dumps(cfg))
 for name in paths:f.put(name,'good:0')
 body="""import fs from 'node:fs'; import path from 'node:path'; import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict'; import { mkdir } from 'node:fs/promises';
test('current bytes',async()=>{
await mkdir('fixtures/.tmp/deep',{recursive:true});
fs.symlinkSync('.tmp/deep','fixtures/link');
await mkdir('fixtures/link/../own',{recursive:true});
fs.unlinkSync('fixtures/link');
await mkdir('fixtures/own/../own/unchanged',{recursive:true});
const opts=Object.freeze({recursive:true, mode:0o755});
await Promise.all([mkdir(Buffer.from('fixtures/own/sub'),opts),mkdir(pathToFileURL('fixtures/own/sub'),opts)]);
await mkdir('fixtures/own',{recursive:true});await mkdir('fixtures/own').catch(e=>assert.equal(e.code,'EEXIST'));
await mkdir('made',{recursive:true});
const d='fixtures/.tmp/'+crypto.randomUUID();await mkdir(d,{recursive:true});
fs.symlinkSync(path.resolve('fixtures/via.txt'),d+'/link');
const read=name=>fs.readFileSync(name,'utf8');
const values=[read('fixtures/own/sub/../in.txt'),read('fixtures/own-near/in.txt'),read('temporary/old-4GDdCwDrAdnFvyfVGya/ssr/f'),read('fixtures/input.txt'),read(d+'/link'),fs.existsSync('made/later.txt')?read('made/later.txt'):'good:0'];
fs.rmSync(d,{recursive:true});
"""+f"fs.appendFileSync(process.cwd()==='{f.base}/fresh'?'{f.base}/oracle':'{f.log}',(process.cwd()==='{f.root}'?'L':'R')+JSON.stringify(values)+'\\n');"+"""
assert.equal(values.some(v=>v.startsWith('bad:')),false,'injected data');
});
"""
 f.put(file,'import {test} from '+json.dumps('node:test' if f.runner=='node-test' else 'vitest')+';\n'+body)
def sample(f,pos,truth,wait):
 end=time.monotonic()+wait;got=None;marker=None;matching=False
 while time.monotonic()<end:
  time.sleep(.15);current=f.runs()[pos:]
  if current:
   marker=current[-1];matching=marker[0]==('R' if f.remote else 'L') and json.loads(marker[1:])==truth
   got=f.status().get('read')
   if matching and got in ['pass','fail']:
    time.sleep(.22);got=f.status().get('read')
    if got in ['pass','fail']:break
 return f.status().get('read'),len(f.runs())-pos,matching,marker

def lane(label,runner,remote):
 f=Project(label,runner,remote);write(f);tag=f.tag
 try:
  f.start(); initial=sample(f,0,['good:0']*6,70);print('B INIT',tag,initial,flush=True)
  if initial[0]!='pass' or not initial[2]:f.debug();raise Exception('no initial pass')
  fresh=f.base/'fresh';shutil.copytree(f.root,fresh,ignore=shutil.ignore_patterns('.git','node_modules','.tmp'));(fresh/'node_modules').symlink_to(f.root/'node_modules',target_is_directory=True)
  oracle=f.base/'oracle';oracle.touch(); outcomes=Counter();runs=0;edits=0
  freshcmd=['node','--test',file] if runner=='node-test' else ['node','node_modules/vitest/vitest.mjs','run',file]
  for i in range(14):
   name=paths[(i//2)%len(paths)] if i<10 else 'made/later.txt'
   data=('bad:' if i%2==0 else 'good:')+str(i+1)
   (fresh/name).parent.mkdir(exist_ok=True,parents=True);(fresh/name).write_text(data)
   before=len(oracle.read_text().splitlines());pos=len(f.runs()); f.put(name,data)
   r=f.run(*freshcmd,cwd=fresh);lines=oracle.read_text().splitlines()
   if len(lines)!=before+1 or r.returncode!=int(i%2==0) or (r.returncode and 'injected data' not in r.stdout+r.stderr):raise ValueError(('fresh',r.returncode,r.stdout[-500:],r.stderr[-500:]))
   truth=json.loads(lines[-1][1:]);expect='fail' if r.returncode else 'pass'
   got,n,matching,marker=sample(f,pos,truth,7 if i<10 else 4);edits+=1;runs+=n
   def check(matching,got):return 'ok' if matching and got==expect else 'wrong' if got in ['pass','fail'] and got!=expect else 'not-current' if got not in ['pass','fail'] else 'no-matching-execution'
   verdict=check(matching,got)
   outcomes[verdict]+=1
   print('B ROW',tag,i+1,name,data,expect,got,n,verdict,marker,flush=True)
   if i==0:print('PLANT',tag,'stale pass with no run vs fresh',expect,'detected',check(False,initial[0]),flush=True)
   if i==9:print('B CORE',tag,edits,runs,dict(outcomes),flush=True)
   if i<10 and outcomes['not-current']>=3: f.debug();break
  print('B END',tag,edits,runs,dict(outcomes),flush=True)
 finally:f.stop()
if __name__=='__main__':
 with cf.ThreadPoolExecutor(2) as pool:
  jobs=[pool.submit(lane,label,runner,remote) for runner in ['vitest','node-test'] for remote in (True,False) for label in ('fix',)]
  for j in jobs:
   try:j.result()
   except Exception:traceback.print_exc()
