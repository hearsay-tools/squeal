# timed.py <variant> <command> <scenario> : a named question with one edit at a known moment.
import os,sys,json,time,threading,random,tempfile,subprocess as sp,concurrent.futures as cf,statistics as st,traceback
from pathlib import Path
base=Path(os.environ['GITHUB_WORKSPACE']);variant,binary,scene=sys.argv[1:4];seed=1362032;X='x.test.mjs';N=int(sys.argv[4]) if len(sys.argv)>4 else 1
KINDS=['dep','package','declared'];FIXED=[int(x) for x in os.environ.get('OFFSETS','-10,30,100,200,300').split(',')];WIDE=int(os.environ.get('WIDE','206'))
good={'dep.mjs':'export const ok=true;','package.json':'{"type":"module","flag":true}','declared':'ok'}
bad={'dep':('dep.mjs','export const ok=false;'),'package':('package.json','{"type":"module","flag":false}'),'declared':('declared','bad')}
WORK=int(os.environ.get('WORK','2'))
class Repo:
 def __init__(s,k):
  s.h=Path(tempfile.mkdtemp(prefix='t'));s.r=s.h/'repo';s.r.mkdir();s.k=k;s.n=0;h=s.h
  s.env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h))
  if scene=='first':s.env['SQUEAL_RUNNER_HOST']=str(h/'slow.mjs')
  elif variant!='stable':s.env['SQUEAL_RUNNER_HOST']=str(base/'plugins/claude-code/dist/cli/squeal.mjs')
  (h/'slow.mjs').write_text('''import fs from 'node:fs';let other=false,emit=process.stdin.emit;
process.stdin.emit=function(event,...args){if(event==='data'){
 let s=String(args[0]);if(s.includes('"other"'))other=true;
 if(other && fs.existsSync('../armed') && fs.existsSync('../entered') && !fs.existsSync('../blocked') && (s.includes('"testFiles"')||s.includes('"environment"')||s.includes('"invalidate"'))){
 fs.writeFileSync('../blocked','1');const a=new Int32Array(new SharedArrayBuffer(4)),end=Date.now()+30000;
 while(Date.now()<end&&!fs.existsSync('../release'))Atomics.wait(a,0,0,20);}}
 return emit.call(this,event,...args)};await import('''+json.dumps(str(base/'plugins/claude-code/dist/cli/squeal.mjs'))+');')
  for n,b in good.items():s.put(n,b)
  s.put('.gitignore','node_modules/\n');(s.r/'node_modules').mkdir();(s.r/'items').mkdir();s.put('items/one','1');s.put('z.spec.mjs',"import test from 'node:test';test('z',()=>{});")
  s.put('squeal.config.json',json.dumps({'coverage':{'enabled':False},'lint':{'enabled':False},'inputs':{X:['declared','items/*']},'nodeTest':[{'name':'app','include':['*.test.mjs']},{'name':'other','include':['*.spec.mjs']}]}))
  s.text="import test from 'node:test';import fs from 'node:fs';import{ok}from'./dep.mjs';test('x',()=>{if(!ok||!JSON.parse(fs.readFileSync('package.json')).flag||fs.readFileSync('declared','utf8')!='ok')throw Error('broken')});"
  s.hold="if(!fs.existsSync('../compare')){fs.writeFileSync('../entered','1');await new Promise(r=>setTimeout(r,140))}"
  s.put(X,s.text)
  for j in range(WIDE):s.put('wide%d.test.mjs'%j,"import test from 'node:test';test('wide',()=>{});")
  for a in (['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','before']):s.call('git',*a).check_returncode()
  s.sq=[binary] if not binary.endswith('.mjs') else ['node',binary]
  c=s.q('start');assert c.returncode==0,c
  c=s.q('status','--wait=120000',X);assert c.returncode==0,c
 def call(s,*a):return sp.run(a,cwd=s.r,env=s.env,timeout=200,capture_output=True,text=True)
 def q(s,*a):return s.call(*s.sq,*a)
 def put(s,n,b):t=s.h/'atomic';t.write_text(b);t.replace(s.r/n)
 def flag(s,n):
  if (s.h/n).exists():(s.h/n).unlink()
 def prepare(s):
  """The state in which x has its current pass: 'first' while the rest is listed, 'whole' after."""
  s.n+=1
  for f in ('trace',):s.flag(f)
  if scene=='first':
   (s.h/'release').touch();s.q('stop')
   for f in ('armed','entered','blocked'):s.flag(f)
   for n,b in good.items():s.put(n,b)
   s.put(X,s.text+s.hold+'//%d\n'%s.n);s.flag('release');(s.h/'armed').touch()
   c=s.q('start');assert c.returncode==0,c
   end=time.monotonic()+60
   while not (s.h/'blocked').exists():
    if time.monotonic()>end:return 'nohold'
    time.sleep(.01)
   if variant!='base':
    while True:
     v=json.loads(s.q('status','--json',X).stdout)['selection']
     if v.get('othersListed')==False and v['code']==0:break
     if time.monotonic()>end or (s.h/'release').exists():return 'nofirst'
     time.sleep(.02)
   else:time.sleep(.5)
  else:
   for n,b in good.items():s.put(n,b)
   c=s.q('status','--wait=120000',X)
   if c.returncode:return 'notready %d'%c.returncode
  time.sleep(.25);(s.h/'trace').touch();return None
 def ask(s,wait):return sp.Popen([*s.sq,'status','--json',*(['--wait=9000'] if wait else []),X],cwd=s.r,env={**s.env,**{k:v for k,v in os.environ.items() if k.startswith('PROBE_')}},stdout=sp.PIPE,stderr=sp.DEVNULL,text=True)
 def trial(s,kind,offset,wait):
  why=s.prepare()
  if why:return dict(skip=why)
  name,text=bad[kind];t=s.h/'new';t.write_text(text);w=None
  def write():
   a=time.time_ns();t.replace(s.r/name);return a,time.time_ns()
  if offset is not None and offset<0:w=write();time.sleep(-offset/1000)
  t0=time.time_ns();p=s.ask(wait);got=[]
  def read():
   o=p.stdout.read();p.wait();got.extend([o,time.time_ns()])
  th=threading.Thread(target=read);th.start()
  if offset is not None and offset>=0:
   while time.time_ns()<t0+offset*1e6:time.sleep(.0002)
   w=write()
  th.join();out,t1=got;v=json.loads(out)['selection'];code=p.returncode
  tr=[l.split() for l in (s.h/'trace').read_text().splitlines()] if (s.h/'trace').exists() else []
  tr=[(a,int(b)) for a,b in tr if int(b)<=t1];ms=lambda x:round((x-t0)/1e6,2)
  last=[b for a,b in tr if a=='last'];last=last[-1] if last else None
  s0=[b for a,b in tr if a=='scan0' and (not last or b<last)];s1=[b for a,b in tr if a=='scan1' and (not last or b<last)]
  return dict(kind=kind,offset=offset,wait=wait,code=code,part=v.get('othersListed')==False,state=[f.get('state') for f in v['testFiles']],w=w and ms(w[1]),w0=w and ms(w[0]),end=ms(t1),scan0=s0 and ms(s0[-1]) or None,scan1=s1 and ms(s1[-1]) or None,last=last and ms(last),passes=sum(a=='last' for a,_ in tr),read=next((ms(b) for a,b in tr if a=='read'),None),first_last=next((ms(b) for a,b in tr if a=='last'),None))
 def close(s):(s.h/'release').touch();s.q('stop')
def work(k):
 rand=random.Random(seed+k);r=Repo(k);out=[]
 try:
  d=[r.trial('dep',None,i%2==1) for i in range(4)];d=[x['end'] for x in d if 'end' in x];length=st.median(d) if d else 100
  if variant=='base' and scene=='first':length=300
  a=[(kind,o,w) for kind in KINDS for o in FIXED for w in (False,True)]
  a+=[(rand.choice(KINDS),round(rand.uniform(0,length*1.1),1),rand.random()<.5) for _ in range(0 if variant=='base' and scene=='first' else int(os.environ.get('RANDOM_N','15')))]
  a=a*N;rand.shuffle(a)
  for t in a:
   x=r.trial(*t);x['k']=k;out.append(x)
  return length,out
 except Exception:
  print('ERROR',variant,scene,k,len(out),traceback.format_exc()[-1500:],flush=True);return 0,out
 finally:r.close()
with cf.ThreadPoolExecutor(WORK) as pool:res=list(pool.map(work,range(WORK)))
rows=[x for _,o in res for x in o];ok=[x for x in rows if 'skip' not in x];print('##',variant,scene,'trials',len(ok),'skipped',len(rows)-len(ok),sorted({x['skip'] for x in rows if 'skip' in x}),'call ms',[round(a) for a,_ in res])
one=[x for x in ok if x['passes']<=1];med=lambda k:(lambda v:round(st.median(v),1) if v else None)([x[k] for x in one if x.get(k) is not None])
print('median ms after start, one-pass calls: scan0',med('scan0'),'scan1',med('scan1'),'last look',med('last'),'end',med('end'))
wrong=lambda x:x['code']==0 and x['w']<x['end']
print('one pass: scan end to last look ms, sorted',sorted(round(x['last']-x['scan1'],1) for x in one if x['last'] and x['scan1']),'store read to last look',sorted(round(x['last']-x['read'],1) for x in one if x['last'] and x['read']))
for k in KINDS:print('kind',k,{o:'%d/%d'%(sum(wrong(x) for x in ok if x['kind']==k and x['offset']==o),sum(x['kind']==k and x['offset']==o for x in ok)) for o in FIXED})
for o in FIXED:
 g=[x for x in ok if x['offset']==o];print('offset',o,'n',len(g),'codes',{c:sum(x['code']==c for x in g) for c in sorted({x['code'] for x in g})},'edit before answer',sum(x['w']<x['end'] for x in g),'WRONG PASS',sum(map(wrong,g)),'of them first part',sum(wrong(x) and x['part'] for x in g))
def place(x):
 w=x['w']
 if x['w']<=0:return '0 before the start'
 if w>=x['end']:return '6 after the answer'
 if x['last'] and x['w0']>x['last']:return '5 after the last look'
 if x['scan0'] is None:return '9 no scan traced'
 if w<x['scan0']:return '1 start..scan'
 if x['w0']<=x['scan1']:return '2 during the scan'
 return '3 scan..last look'
for p in sorted({place(x) for x in ok}):
 g=[x for x in ok if place(x)==p];print('place',p,'n',len(g),'codes',{c:sum(x['code']==c for x in g) for c in sorted({x['code'] for x in g})},'WRONG PASS',sum(map(wrong,g)))
g=[x for x in ok if x['scan1'] and x['w']<x['end'] and x['w0']>x['scan1']]
for lo,hi in [(0,2),(2,5),(5,10),(10,20),(20,40),(40,60),(60,80),(80,120),(120,200),(200,300),(300,999)]:
 b=[x for x in g if x['last'] and lo<=x['last']-x['w']<hi]
 if b:print('edit %d..%d ms before the last look: n %d wrong %d'%(lo,hi,len(b),sum(map(wrong,b))))
for x in ok:
 if x['last'] and x['scan1'] and x['w0']>x['scan1'] and x['w']<x['end']:print('LATE',x['code'],round(x['last']-x['w'],1))
for x in ok:
 if wrong(x):print('WRONG',json.dumps({**x,'write_to_answer':round(x['end']-x['w'],1),'scan_end_to_write':x['scan1'] and round(x['w']-x['scan1'],1),'write_to_last':x['last'] and round(x['last']-x['w'],1)}))
