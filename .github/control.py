from w import *
import random
mode=sys.argv[1];remote='away' in mode;node=mode.startswith('n');seed=26712+int(node);rng=random.Random(seed)
A='spec/check.test.mjs' if node else 'test/check.test.mjs';M='src/value.mjs';H='src/helper.mjs';O='out/generated.mjs'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),observe=dict(runtimeInputs=True))
if node:conf.update(nodeTest=[dict(name='app',include=['spec/*.test.mjs'])],inputs=[M])
files={M:'export default 0;',H:'export default 0;'}
s=World(mode,files,conf,dict(runners='all') if remote else None,trees=2,label=mode.split("-")[1]);sessions=[Session(s,i) for i in range(2)]
log('MODE',mode,'seed',seed)
def data(i,n,bad):return f'export default {int(bad)}; // {i}-{n}\n'
def helper(i,n,on):return ("import './value.mjs';" if on else '')+f'export default {i}; // {n}\n'
def body(i):
 return ("import test from 'node:test';" if node else "import {test} from 'vitest';")+"""
import fs from 'node:fs'; import path from 'node:path'; import assert from 'node:assert/strict'; import tree from '../src/helper.mjs';
test('story267',async()=>{
const fresh=!!process.env.FRESH267;
const root='ROOT';const marker='MARK';
const text=fs.readFileSync('src/value.mjs','utf8');
fs.mkdirSync('out',{recursive:true});const dir=process.cwd()===root?'out':fs.mkdtempSync('out/leaf-');
fs.writeFileSync(dir+'/a.txt',text);const back=fs.readFileSync(dir+'/a.txt','utf8');
const name=path.resolve(dir,'generated.mjs');fs.writeFileSync(name,back);
if(!fresh){fs.appendFileSync(marker+'.before',name+'\\n');await new Promise(r=>setTimeout(r,350));}
const val=VALUE;
if(!fresh){fs.appendFileSync(marker,JSON.stringify([text.trim(),val,process.cwd()===root?'local':'away'])+'\\n');await new Promise(r=>setTimeout(r,300));}
assert.equal(tree,TREE);assert.equal(text,back);assert.equal(val,0,'story267 red');
});
""".replace('MARK',str(s.b/f'ran{i}')).replace('ROOT',str(s.trees[i])).replace('TREE',str(i)).replace('VALUE',"Number(fs.readFileSync(name,'utf8').split(' ')[2][0])" if node else "(await import(/* @vite-ignore */ name)).default")
def raw(i):return (s.b/f'ran{i}').read_text().splitlines()
def fresh(i):
 r=s.trees[i];d=s.b/f'cold{i}';d.mkdir(exist_ok=True)
 for p in (A,M,H,'package.json','vitest.config.mjs'):
  (d/p).parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(r/p,d/p)
 if not (d/'node_modules').exists():(d/'node_modules').symlink_to(r/'node_modules')
 argv=['node','--test',A] if node else ['node',str(Path.cwd()/'node_modules/vitest/vitest.mjs'),'run',A]
 p=sp.run(argv,env=dict(s.env,FRESH267='1'),cwd=d,text=True,capture_output=True,timeout=25)
 assert 'story267' in p.stdout+p.stderr or p.returncode==0,(p.stdout,p.stderr)
 return 'fail' if p.returncode else 'pass'
def step(i,k):
 n=k//2+1;r=s.trees[i];initial=len(raw(i));red=n%2==1;kind=['source','during','drop','source','after','gain','before'][((n-1)+i)%7];before=s.store(i).get(A);swaps=kind in ['drop','gain'];note='';log('BEGIN',k,i,n,kind,before)
 if kind=='before':s.put(O,data(i,k,not red),i)
 if swaps:s.put(H,helper(i,n,kind=='gain'),i)
 if False:
  s.put(M,data(i,100+n,not red),i);start=time.monotonic()
  while len(raw(i))==initial and time.monotonic()-start<5:time.sleep(.012)
  note='body entered' if len(raw(i))>initial else 'no marker'
 pre=s.b/f'ran{i}.before';count=len(pre.read_text().splitlines());s.put(M,data(i,n,red),i)
 if red:
  t=time.monotonic()
  while len(pre.read_text().splitlines())<=count and time.monotonic()-t<6:time.sleep(.01)
  path=Path(pre.read_text().splitlines()[count]);assert path.is_relative_to(s.b) and path.name=='generated.mjs';orig=path.read_text();assert 'default 1;' in orig,orig;path.write_text(data(i,n,False));log('RACE',k,'started red then externally wrote pass',orig.strip(),'during',len(raw(i))==initial,'at',round(time.monotonic()-t,3))
 truth=fresh(i);check(truth==('fail' if red else 'pass'),'plain '+str(k));elapsed=s.until({A:truth},12,i)
 if kind=='after':s.put(O,data(i,k,not red),i)
 time.sleep(.45);news=[]
 for _ in range(3):news.append(sessions[i].hook());time.sleep(.23)
 history=[json.loads(a) for a in raw(i)[initial:]];state=s.store(i).get(A);lines=[l.strip() for msg in news for l in msg.splitlines() if 'story267' in l and re.search(r'\b(FAIL|PASS)\s+',l)]
 log('STEP',k,i,n,kind,note,'plain',truth,'current',state,'elapsed',elapsed,'ran',history,'lines',lines)
 check(state==truth,'current '+str(k));check(len(lines)==1 and truth.upper() in lines[0],'once '+str(k))
 if state!=truth:log('AFTER RACE',s.sq('status','--full',w=i)[:3]);log('DETAILS',s.named(A,wait=4000,w=i),s.sq('status',w=i)[:3]);s.dump()
 log('NAMED',s.named(A,w=i))
try:
 for i in range(2):
  (s.b/f'ran{i}').touch();s.put(A,body(i),i);s.put(H,helper(i,0,True),i);s.put(M,data(i,0,False),i);s.g('add','.',w=i);s.g('commit','-qm','case',w=i);s.put(O,'export default 2;',i)
 time.sleep(2.2)
 for i in range(2):
  s.start(i);ok=s.until({A:'pass'},6,i);check(ok!=None,'initial',i,raw(i));sessions[i].hook(True);sessions[i].hook()
  if ok==None:log(s.sq('status','--full',w=i)[:3]);s.dump();log('Allow control to continue despite unknown')
 for n in range(1):
  order=[0,1];rng.shuffle(order)
  for j,i in enumerate(order):step(i,n*2+j)
 for i in range(2):check(all(json.loads(row)[2]==('away' if remote else 'local') for row in raw(i)),'place '+str(i));log('LATE',sessions[i].hook())
except Exception:traceback.print_exc();bad.append('exception')
finally:
 for i in (1,0):log('STOP',s.sq('stop',w=i)[:2])
end()
