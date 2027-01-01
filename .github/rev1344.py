import json, os, random, statistics, subprocess as sp, sys, tempfile, time
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
clock=time.monotonic
base=Path(os.environ['TMPDIR'])
bins={s:[str(base/s/"squeal")] for s in ('H','B','M')}
bins['S']=['node',str(Path.cwd().parent/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
remotes={}
class Repo:
 def __init__(self,v):
  self.v=v; self.home=h=Path(tempfile.mkdtemp(dir=base)); self.root=r=h/'r'; r.mkdir(); (h/'bin').mkdir()
  self.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=str(h/'bin')+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1')
 def run(self,*a,text='',ok=(0,),t=30):
  cmd=list(a) if a[0]=='git' else bins[self.v]+list(a)
  s=clock(); p=sp.run(cmd,cwd=self.root,env=self.env,input=text,text=True,capture_output=True,timeout=t); ms=round((clock()-s)*1000)
  assert p.returncode in ok,(cmd,p.returncode,p.stdout[-1000:],p.stderr[-1000:]); return p,ms
 def commit(self): self.run('git','-c','user.name=probe','-c','user.email=t@example.org','commit','-qam','step','--allow-empty')
 def write(self,i,red=False):
  (self.root/f'{i}.test.mjs').write_text("import test from 'node:test';test('check',()=>{"+("throw Error('fresh failure')" if red else '')+"});\n")
 def donor(self):
  self.run('git','init','-q','-b','main'); (self.root/'node_modules').mkdir(); self.write(0); self.write(1)
  (self.root/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'),shared=dict(ref='refs/squeal',lookAgain=dict(everySeconds=3,forSeconds=30)))))
  self.run('git','add','.'); self.commit(); self.run('start'); self.run('run','--all','--wait','20000'); self.run('stop'); f=str(self.home/'results.json.gz'); self.run('export','--out',f)
  bare=str(self.home/'origin.git'); self.run('git','clone','-q','--bare','.',bare); self.run('git','remote','add','origin',bare); self.run('git','fetch','-q','origin'); self.run('git','remote','set-head','origin','--auto'); self.run('ci','publish',f); remotes[self.v]=bare
 def clone(self,m,fit,mode):
  h=self.home; r=self.root; self.run('git','clone','-q',remotes[self.v],'.'); (r/'node_modules').mkdir()
  for i in range(2-fit):
   f=r/f'{i}.test.mjs'; f.write_text(f.read_text()+'// changed\n')
  if fit!=2:self.commit()
  if m:
   d=h/'.config/squeal'; d.mkdir(parents=True); (d/'pools.json').write_text(json.dumps(dict(repositories={str(r):dict(target='fake',start='eager',runners=['node-test'],lanes='all',planning='local',whenLost='not-run',diskCheck=dict(enabled=False))})))
   ssh=h/'bin/ssh'; ssh.write_text('''#!/bin/sh
set -eu
for cmd; do :; done
echo called >> "$HOME/ssh.log"
export HOME="$HOME/there"
mkdir -p "$HOME"; cd "$HOME"; exec sh -c "$cmd"
'''); ssh.chmod(0o700)
  git=h/'bin/git'; git.write_text('''#!/bin/sh
case "$1" in
 ls-remote|fetch)
 echo "$1" >> "$HOME/calls"
 case "$(cat "$HOME/mode"):$1" in
  err:ls-remote|refuse:fetch) exit 1;;
  never:ls-remote|hang:fetch) echo $$ > "$HOME/blocked"; exec sleep 60;;
  change:ls-remote) echo hang > "$HOME/mode"; exit 0;;
  miss:ls-remote) exit 0;;
  slow*:ls-remote) sleep "$(cut -c5- "$HOME/mode")";;
 esac;;
esac
exec /usr/bin/git "$@"
'''); git.chmod(0o700); self.mode(mode); self.run('start')
 def mode(self,m): (self.home/'mode').write_text(m+'\n')
 def calls(self):
  f=self.home/'calls';return ''.join(s[0] for s in f.read_text().split()) if f.exists() else '-'
 def block(self):
  f=self.home/'blocked'; s=clock()
  while not f.exists() or not f.read_text().strip():
   assert clock()-s<6,self.calls(); time.sleep(.02)
  self.pid=int(f.read_text());self.open()
 def open(self): os.kill(self.pid,0)
 def status(self,limit=0):
  a=['--wait',str(limit)] if limit else []; p,ms=self.run('status','--json',*a,ok=(0,3),t=limit/1000+5)
  j=json.loads(p.stdout); c=j['testFileCounts']; w=j.get('wait',{}); mark=w.get('takingResults',False); assert mark==("still being fetched" in p.stderr),(w,p.stderr)
  if limit:assert ms<=limit+1000,(limit,ms,w)
  return (str(c['current'])+str(c['unknown'])+str(c.get("pending",0))+str(c.get("stale",0)),len(j.get('knownFailures',[])),w.get('outcome','-')+('+' if mark else ''),ms,p.returncode,w.get('edit',{}).get('otherTransitions',0))
 def stop(self):self.run('stop')
def fmt(x):return '/'.join(map(str,x))
def trial(pair):
 i,(m,fit,mode)=pair
 vals=[]
 for v in ('BH' if i%2 else 'HB'):
  r=Repo(v);r.clone(m,fit,mode)
  try:
   limit=2400 if mode in ('never','slow20') else 8000
   a=r.status(limit); first=r.calls(); end=clock()+6.5
   if mode in ('never','slow20'):time.sleep(5.5)
   elif mode=='change':time.sleep(3.5)
   else:time.sleep(.32)
   want=fit if mode.startswith('slow') and mode!='slow20' or mode=='ok' else 0
   b=r.status()
   while int(b[0][0])<want and clock()<end:b=r.status();time.sleep(.08)
   d=r.status(1300); ssh=(r.home/'ssh.log').exists(); flags=[]
   if a[:2]!=b[:2]:flags.append('delta')
   if int(b[0][0])!=want or int(b[0][1])!=2-want:flags.append('fit')
   if a[2]!=('timeout+' if limit==2400 and v=='H' else 'quiet'): flags.append('first')
   if d[2]!='quiet' or d[3]>=1000 or d[:2]!=b[:2]:flags.append('second')
   if m!=ssh:flags.append('ssh')
   if any(x[4] for x in (a,b,d)):flags.append('exit')
   vals.append((v,fmt(a),fmt(b),fmt(d),first+'>'+r.calls(),','.join(flags) or '.'))
  finally:r.stop()
 print('PAIR',i,int(m),fit,mode,*[' '.join(z) for z in sorted(vals)],flush=True)
def matrix():
 for v in 'BHM':Repo(v).donor()
 cases=[(m,f,s) for m in (False,True) for f in range(3) for s in ('ok','ok','slow1','slow2','err','refuse','miss','change','ok','slow1')]; cases.extend([(True,2,'slow20'),(False,1,'never'),(True,0,'never'),(False,2,'slow4')]);random.Random(1344).shuffle(cases)
 with ThreadPoolExecutor(2) as pool:list(pool.map(trial,enumerate(cases)))
 r=Repo('M');r.clone(False,1,'err');a=r.status(1300);b=r.status();d=r.status(1300);print('MUTANT',fmt(a),fmt(b),fmt(d),r.calls());r.stop(); assert d[2]=='timeout+' and d[3]>=1200

def replay(): during(True)
def during(replay=False):
 for v in ("BHS" if replay else "BH"):
  Repo(v).donor()
  for op in (["known","later"] if replay else ["edit","commit","branch","withdraw","remove","restart","together"]):
   r=Repo(v);r.clone(False,2,'hang');r.block();res=[]
   try:
    if op in ['edit','known','later']:
     with ThreadPoolExecutor(1) as tp:
      if op=='later': w=tp.submit(r.status,2600);time.sleep(.35)
      r.write(0,True)
      if op!='edit':
       t=clock();x=r.status()
       while x[1]==0 and clock()-t<4:time.sleep(.04);x=r.status()
       res.append(fmt(x))
      res.append(fmt(w.result() if op=='later' else r.status(2400)));res.append(fmt(r.status()))
    elif op=='together':
     with ThreadPoolExecutor(2) as tp:res.extend(map(fmt,tp.map(r.status,[700,1400])))
    else:
     r.mode('ok')
     if op=='restart':r.stop();r.run('start')
     elif op=='remove':r.run('git','remote','remove','origin')
     elif op=='withdraw':
      f=r.root/'squeal.config.json';j=json.loads(f.read_text());j.pop('shared');f.write_text(json.dumps(j))
     elif op=='branch':
      r.run('git','switch','-qc','other');r.write(0,True);r.commit()
     else:r.commit()
     res.extend([fmt(r.status(2200)),fmt(r.status(1200))]);time.sleep(.35);res.append(fmt(r.status()))
    try:r.open();opened=True
    except ProcessLookupError:opened=False
    print('DURING',v,op,*res,r.calls(),opened,flush=True)
    if v=="H" and replay:assert opened and res[1].startswith("1100/1/quiet/") and res[1].split("/")[4]=="0",res
    if op=="remove":
     time.sleep(10.3);print("REMOVE",v,fmt(r.status(1500)),r.calls())
   finally:r.stop()

def hooks():
 for v in 'BH': Repo(v).donor()
 times={v:[] for v in 'BH'}
 for i in range(20):
  for v in ('HB' if i%2 else 'BH'):
   r=Repo(v);r.clone(False,2,'hang');r.block();row=[]
   try:
    for key,event in [('session-start','SessionStart'),('pre-tool-use','PreToolUse'),('post-tool-use','PostToolUse')]:
     p,ms=r.run('hook','codex',key,text=json.dumps(dict(cwd='.',session_id='test',source='startup',hook_event_name=event,tool_name='Bash',tool_input=dict(command='true'))));row.append(ms)
     if event=="SessionStart" and "SQUEAL" not in p.stdout:print("NOHEADER",i,v,p.stderr[:150],p.stdout[:150])
    row.append(r.run('status')[1]); r.open();print('HOOK',i,v,*row);times[v].append(row)
   finally:r.stop()
 for v,rows in times.items():print('TIMES',v,*[(statistics.median(c),max(c)) for c in zip(*rows)])
def old():
 for v in "HB":
  Repo(v).donor()
  for how in ["slow","manual"]:
   r=Repo(v);r.clone(False,2,'miss')
   try:
    r.status(4000);r.write(0,True);t=clock();x=r.status()
    while x[1]==0 and clock()-t<5:time.sleep(.08);x=r.status()
    print('RED',v,how,fmt(x));time.sleep(.5);r.stop();r.mode('hang')
    r.write(0)
    if how=='manual':
     f=r.root/'squeal.config.json'; j=json.loads(f.read_text());j["checks"]=[dict(name="suite",runner="nodeTest",at="manual",tests=["0.test.mjs"])];f.write_text(json.dumps(j))
    if how=='slow': (r.root/'0.test.mjs').write_text("import test from 'node:test';test('check',async()=>await new Promise(r=>setTimeout(r,5000)));\n")
    r.commit();r.run('start');r.block()
    def snapshot():
     j=json.loads(r.run('status','--json')[0].stdout);return [j['testFileCounts'],[(z['validity'],z.get('unsaved'),z['summary']) for z in j['knownFailures']]]
    print('OLD BEFORE',v,how,snapshot());p,ms=r.run('status','--wait','1150',ok=(0,3));print('OLD TEXT',v,how,ms,p.returncode,p.stdout,p.stderr);assert ms<=2150
    print('OLD JSON',v,how,fmt(r.status(850)),snapshot());r.open()
   finally:r.stop()
for arg in sys.argv[1:]:globals()[arg]()
