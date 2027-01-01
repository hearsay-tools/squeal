from probe import *
from outage import Probe
import statistics,hashlib
# Same fixture root for every side. Move the entire stopped project away between runs.
root=tmp/'sample'
def fresh(**kw):root.mkdir();return str(root)
tempfile.mkdtemp=fresh

def cpu(b):
 daemon=b.cpu();rest=[0]*4;live=[]
 def children(pid):
  p=Path('/proc')/pid;seen=set()
  for x in (p/'task').glob('*/children'):
   try:seen.update(x.read_text().split())
   except OSError:pass
  for n in seen:
   try:a=(Path('/proc')/n/'stat').read_text();live.append(a.split('(')[1].split(')')[0]);q=a.rsplit(')',1)[1].split()
   except OSError:continue
   for j in range(4):rest[j]+=int(q[j+11])/os.sysconf('SC_CLK_TCK')
   children(n)
 children(b.pid.name);return (daemon,rest,live)
def probe(no,side):
 b=Probe(side,'cost');r=b.r;log=lambda *x:print(no,side,*x,flush=True)
 if side=='base':b.env['SQUEAL_RUNNER_HOST']=str(src/'baseline/plugins/claude-code/dist/cli/squeal.mjs')
 b.env.update(GIT_AUTHOR_DATE='2026-12-01T10:00:00Z',GIT_COMMITTER_DATE='2026-12-01T10:00:00Z');b.simple();cfg=dict(CFG,inputs={'test/*.test.mjs':['fixtures/*.txt']});b.put('squeal.config.json',json.dumps(cfg));b.put('fixtures/scale.txt','1')
 def path(i):return f'test/t{i:03}.test.mjs'
 def add(i):b.put(path(i),f"import test from 'node:test';import value from '../src/s{i:03}.mjs';import fs from 'node:fs';test('t{i:03}',()=>{{if(value*Number(fs.readFileSync('fixtures/scale.txt','utf8'))<0)throw Error('negative')}});")
 for i in range(203):
  b.put(f'src/s{i:03}.mjs',f'export default {i};')
  if i<200:add(i)
 def keys():return dict(b.sql('select path,key from test_file_keys order by path'))
 def stamp(data):return hashlib.sha256(json.dumps(data).encode()).hexdigest()[:16]
 try:
  b.init();b.sq(r,'start',wait=45);assert wait(lambda:b.vec()=='P'*200,120,.1),('startup',len(b.vec()),b.say('status','--full')[:1100]);sleep(1.0);history=[keys()];assert len(history[0])==200 and all(history[0].values());log('INIT',b.git0('rev-parse','HEAD'),stamp(history[0]),history[0][path(0)],len(b.runs()))
  a=cpu(b);g=len(lines(b.calls));n=len(b.runs());times=[];cnt=200;t0=now()
  for i in [3,20,37,200,54,71,88,201,105,122,139,202,156]:
   t=now();f=path(i);prior=history[-1].get(f)
   if i>=200:add(i);cnt+=1
   else:b.put(f'src/s{i:03}.mjs',f'export default {i+1000};')
   def ready():
    seen=b.sql("select 1 from test_file_keys k join results r on k.key=r.key join checks c on c.id=r.check_id and c.test_path=k.path where c.kind='test' and r.outcome='pass' and k.path='%s' and k.key!='%s'"%(f,prior or ''))
    return seen and b.vec()=='P'*cnt
   assert wait(ready,15,.01),('timeout',i,len(b.vec()),keys().get(f),b.say('status','--full',f)[:800]);dt=round(1000*(now()-t));times.append(dt);h=keys();assert len(h)==cnt and all(h.values());changed=[p for p,v in h.items() if history[-1].get(p)!=v];history.append(h);log('ROW',i,dt,len(b.runs())-n,len(lines(b.calls))-g,len(changed),stamp(h),h[f]);sleep(.22)
  sleep(.5);z=cpu(b);wall=now()-t0;calls=lines(b.calls)[g:];runs=b.runs()[n:];delta=[round(y-x,3) for x,y in zip(a[0]+a[1],z[0]+z[1])];log('CPU',delta,a[2],z[2]);log('SUMMARY',len(runs),dict(collections.Counter(v for k,v in runs)),len(calls),dict(collections.Counter(calls)),round(sum(delta[:4]),3),round(sum(delta),3),statistics.median(times),sum(times),max(times),round(wall,2));return history
 finally:b.end();root.rename(tmp/f'done{no}{side}')
for i in range(4):
 h={s:probe(i,s) for s in (['base','head'] if i%2==0 else ['head','base'])};pairs=[(j,k,u[k],v.get(k)) for j,(u,v) in enumerate(zip(h['base'],h['head'])) for k in u];different=[x for x in pairs if x[2]!=x[3]];print('PAIR',i,len(pairs),len(different),different[:2],flush=True)
