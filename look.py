import concurrent.futures as cf, json, os, signal, sqlite3, sys, time, threading, traceback
from randomized import Fixture, P, run, wait
version, case=sys.argv[1:]
clock=time.monotonic
path='x.test.mjs'

def ok(r):
 assert r['code']==0,r
 return r

def first(f,i):
 root=f.root; f.roots=[root]; f.db=root/'.git/squeal/store.sqlite'
 f.git(['init','-q'])
 (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'runner':{'timeoutMs':5000},'baseline':{'onStart':'lookup-only'}}))
 (root/'package.json').write_text(json.dumps({'private':True,'dependencies':{'p':'file:../p'}}))
 (root/'.gitignore').write_text('node_modules/\n')
 (root/path).write_text("import test from 'node:test';import assert from 'node:assert/strict';import p from 'p';test('real',()=>assert.equal(p,1));\n")
 p=root.parent/'p';p.mkdir();(p/'package.json').write_text('{"name":"p","version":"1.0.0","main":"index.js"}')
 (p/'index.js').write_text('module.exports = 1;\n')
 def npm(cmd):ok(run(['npm',cmd,'--install-links','--ignore-scripts','--no-fund','--no-audit','--offline'],root,f.env))
 npm('install');target=root/'node_modules/p/index.js';assert target.read_text()==(p/'index.js').read_text() and not target.parent.is_symlink()
 f.git(['add','.']);f.git(['commit','-qm','fixture'])
 def locks():return [(root/x).read_bytes() for x in ('package-lock.json','node_modules/.package-lock.json')]
 saved=locks()
 ok(f.call(['start'],root));ok(f.call(['run','--all','--wait=20000'],root,25))
 before=ok(f.call(['status','--json',path],root))
 def row():
  return f.sql("SELECT k.key,s.validity,s.outcome,(SELECT count(*) FROM meta WHERE key LIKE '%.unlooked') FROM test_file_keys k join checks c ON k.path=c.test_path AND c.kind='file' LEFT JOIN known_states s ON s.check_id=c.id WHERE k.path='x.test.mjs'")[0]
 old=row();assert old[0] and old[1:3]==('current','pass'),old
 # Alternate clean stop and killed owner. Never touch processes outside this fixture.
 if i%2:
  killed=[]
  for pid in f.pids(f.base):
   args=P(f'/proc/{pid}/cmdline').read_bytes().split(b'\0')
   if any(str(f.base).encode() in a for a in args) and any(b'squeal' in a for a in args):
    os.kill(pid,signal.SIGKILL);killed.append(pid)
  if not killed:ok(f.call(['stop'],root))
 else:
  killed=[];ok(f.call(['stop'],root))
 assert wait(lambda:not f.pids(f.base),8),f.pids(f.base)
 newer="require('node:child_process'); module.exports = 2;\n"
 if case=='bytes':target.write_text(newer)
 else:
  (p/'index.js').write_text(newer);npm('ci')
 assert target.read_text()==newer and saved==locks() and not f.git(['status','--porcelain'])
 direct=run(['node','--test',path],root,f.env);assert direct['code']==1 and '2 !== 1' in direct['out'],direct
 assert row()[:3]==old[:3]
 samples=[]; changes=[]; finished=threading.Event()
 def ms():return round((clock()-t)*1000,1)
 def watch():
  prev=None
  while not finished.is_set():
   try:
    r=row()
    if r!=prev:changes.append((ms(),r));prev=r
   except (sqlite3.Error,IndexError):pass
   time.sleep(.005)
 def ask(kind):
  n=0
  while True:
   a=ms(); body=None
   if kind=='hook':
    args=['hook','claude-code','user-prompt-submit'];body=json.dumps({'cwd':str(root),'session_id':f'probe-{n}','hook_event_name':'UserPromptSubmit','prompt':'check the build'})
   elif kind=='plain':args=['status']
   else:args=['status','--json']+(['--wait=5000'] if kind=='wait' else [])+[path]
   if kind=='hook' and version=='stable':
    r=run(['node',f.cli[1].parent.parent/'user-prompt-submit.mjs'],root,f.env,12,body)
    assert r['code']==0,r
   else:r=f.call(args,root,12,body)
   b=ms();n+=1
   state=verdict=result=None
   try:
    report=json.loads(r['out']);sel=report.get('selection') or {};file=(sel.get('testFiles') or [{}])[0]
    state=file.get('state');verdict=file.get('verdict');result=report.get('result')
   except (ValueError,TypeError):pass
   samples.append(dict(kind=kind,begin=a,end=b,code=r['code'],state=state,verdict=verdict,result=result,out=r['out'],err=r['err']))
   if (changes and changes[-1][1][0]!=old[0] and a>=changes[-1][0]) or b>5000:break
   time.sleep(.01)
 with cf.ThreadPoolExecutor(5) as pool:
  t=clock();w=pool.submit(watch)
  try:
   ok(f.call(['start'],root));start=ms()
   futures=[pool.submit(ask,k) for k in ('named','wait','hook','plain')]
   for fut in futures:fut.result()
  finally:finished.set();w.result()
 samples.sort(key=lambda s:s['end']);withdraw=next((m for m,r in changes if r[:3]!=old[:3]),None)
 def passes(k):return [s['end'] for s in samples if s['kind']==k and s['code']==0 and s['state']=='current' and s['verdict']=='pass']
 def summary(k):
  p=passes(k);return [p[0],p[-1],len(p)] if p else None
 return dict(version=version,case=case,i=i,killed=bool(killed),start=start,withdraw=withdraw,named=summary('named'),wait=summary('wait'),counts={k:sum(s['kind']==k for s in samples) for k in ['plain','named','wait','hook']},samples=samples,changes=changes)
for i in range(10):
 f=Fixture(P('bundles').resolve(),'stable' if version=='stable' else 'head');r={}
 try:
  r=first(f,i);print('ANSWER',json.dumps({k:v for k,v in r.items() if k not in ['samples','changes']}),flush=True)
  if i==0:
   for kind in ['plain','named','wait','hook']:
    s=next(s for s in r['samples'] if s['kind']==kind);print('FIRST',kind,s['code'],s['end'],repr(s['out'][:900]),repr(s['err'][:160]))
   print('CHANGES',r['changes'])
 except Exception:
  print('ERROR',f.history[-2:]);traceback.print_exc();raise
 finally:
  (P('out')/f'{i}.json').write_text(json.dumps(dict(**r,commands=f.history)));f.cleanup()
