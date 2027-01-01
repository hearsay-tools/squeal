"""Second reviewer of beta.267: a git that hangs, fails or is slow, only in `git config` (c*)
or in every call (a*). Each answer is compared with the bytes on disk."""
from w import *
import w, threading
label=sys.argv[1]
w.GIT=w.GIT.replace('case $mood in fail) exit 1;; esac','''case " $* " in *" config "*) conf=1;; *) conf=;; esac
case "$mood" in c*) [ "$conf" ] || mood=ok; mood="${mood#c-}";; a-*) mood="${mood#a-}";; esac
case "$mood" in fail) echo 'fatal: bad config line 9' >&2; exit 128;; hang) exec sleep 60;; 1|2|3|4) sleep "$mood";; esac''')
A='test/target.test.mjs'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),complexity=dict(enabled=False),lint=dict(enabled=False))
files={f'test/wide/t{i}.test.mjs':f"import {{it}} from 'vitest'; it('t{i}',()=>{{}});\n" for i in range(40)}
def target(x):return T+f"it('target',()=>{{if({str(x%2==1).lower()})throw Error('wrong {x}')}});\n"
files[A]=target(0);files['src/value.mjs']='export const v=0;\n';files['.gitignore']='node_modules\n*.skip.test.mjs\n'
s=World('slow',files,conf,label='head')
def put(p,t):
 f=s.trees[0]/p;n=s.b/'new';n.write_text(t);n.rename(f)
def one(red,wait=None):
 c,o,e,took=s.sq('status','--json',*([f'--wait={wait}'] if wait else []),A)
 try:x=json.loads(o).get('selection') or {}
 except Exception:x={}
 return dict(code=c,took=round(took,2),result=x.get('result'),reason=str(x.get('reason'))[:160],err=e.strip()[-200:])
def calls(since):
 out={}
 for l in (s.b/'git.log').read_text().splitlines():
  at,_,cmd=l.split(' ',2)
  if float(at)>=since:
   a=cmd.split()
   while a and a[0].startswith('-'):a=a[2 if a[0] in('-C','-c') else 1:]
   k=a[0] if a else '?';out[k]=out.get(k,0)+1
 return out
def told(since):
 return [l[25:300] for f in sorted((s.state/'logs').glob('*')) for l in f.read_text(errors='replace').splitlines() if l[:19]>=since and re.search(r'git|look|list|timed|withdr',l)]
try:
 s.start();assert s.until({A:'pass'},200) is not None
 t=time.monotonic()
 while time.monotonic()-t<120 and sum(v=='pass' for v in s.store().values())<41:time.sleep(.5)
 session=Session(s,0);session.hook(True);time.sleep(4);x=0
 for m in sys.argv[2].split(','):
  s.mood(m);time.sleep(1);at=time.time();stamp=time.strftime('%Y-%m-%dT%H:%M:%S',time.gmtime());hang='hang' in m or m=='a-fail'
  x+=1;red=x%2==1;wrong=[];box={}
  before=s.runs(int(at*1000)).get(A,0);put(A,target(x));t0=time.monotonic()
  th=threading.Thread(target=lambda:box.update(wait=one(red,40000)));th.start()
  seen=first=None;n=0
  while time.monotonic()-t0<(30 if hang else 45):
   r=one(red);n+=1
   if r['code'] in(0,1):
    if r['code']!=int(red):wrong.append(r)
    elif first is None:first=round(time.monotonic()-t0,1)
   if seen is None and s.store().get(A)==('fail' if red else 'pass'):seen=round(time.monotonic()-t0,1)
   if first and seen and not th.is_alive():break
   time.sleep(.2)
  th.join();last=box['wait']
  if last['code'] in(0,1) and last['code']!=int(red):wrong.append(last)
  
  try:hook=session.hook()
  except sp.TimeoutExpired:log('HOOK over 12 s',m)
  human=s.sq('status');
  log('MODE',label,m,'EDIT stored',seen,'first answer',first,'wait',last,'asked',n,'calls',calls(at))
  check(not wrong,f'{m} answers',wrong[:3]);log('SAYS',m,(human[1]+human[2]).replace('\n',' | ')[:700])
  # Back to the first bytes: the old result counts again. A new file and an ignored one.
  put(A,target(0));x+=x%2;now=int(time.time()*1000);at=time.time()
  put(f'test/new{x}.test.mjs',"import {it} from 'vitest';it('new',()=>{});\n");put(f'test/new{x}.skip.test.mjs',"import {it} from 'vitest';it('no',()=>{});\n")
  back=s.until({A:'pass',f'test/new{x}.test.mjs':'pass'},25 if hang else 45)
  ran=s.runs(now);log('MODE',label,m,'BACK',back,'target ran',ran.get(A,0),'new ran',ran.get(f'test/new{x}.test.mjs',0),'all ran',sum(ran.values()),'calls',calls(at))
  check(not any('skip' in p for p in ran),f'{m} ignored file')
  s.mood('ok');free=s.until({A:'pass',f'test/new{x}.test.mjs':'pass'},60);log('MODE',label,m,'GIT WELL',free);check(free is not None,f'{m} recovers')
  log('LOG',m,json.dumps(told(stamp)[:14]));time.sleep(3)
 k=s.q("select count(distinct key) from results") if 0 else None
except Exception:traceback.print_exc();bad.append('exception');s.dump()
finally:log('STOP',s.sq('stop')[:2])
end()
