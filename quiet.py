# quiet.py <name>: what `squeal status <file>` says at and after the end of the runs
import glob,json,os,re,sqlite3,subprocess as sp,sys,time
B=sys.argv[1:];SQ=[];P='';HZ=os.sysconf('SC_CLK_TCK')
src={f:open(f).read() for f in sorted(glob.glob('../c-'+B[0]+'/test/runners/vitest/*.test.ts'))}
use=[f[len('../c-'+B[0])+1:] for f in src if 'openFixture' in src[f] or '.tmp"' in src[f]]
first='test/runners/vitest/runtime-imports.test.ts'
pick=[first]+[f for f in use if f!=first][::14]
t0=time.time();say=lambda*a:print(round(time.time()-t0,1),*a,flush=True)
run=lambda*a:sp.run([*SQ,*a],cwd=P,capture_output=True,text=True)
def daemons():
 boot=float(open('/proc/uptime').read().split()[0]);out=[]
 for p in glob.glob('/proc/[0-9]*'):
  try:
   c=open(p+'/cmdline').read().replace('\0',' ').strip();s=open(p+'/stat').read().rsplit(')',1)[1].split()
   if 'squeal' not in c or 'quiet.py' in c or ' status' in c:continue
   if os.readlink(p+'/cwd')!=P and P not in c:continue
   out.append((int(p[6:]),round(boot-int(s[19])/HZ),round((int(s[11])+int(s[12]))/HZ,1),c[-70:]))
  except OSError:pass
 return sorted(out)
def rows():
 c=sqlite3.connect("file:"+P+"/.git/squeal/store.sqlite?mode=ro",uri=True);st={}
 for p,o,v in c.execute("select c.test_path,s.outcome,s.validity from known_states s join checks c on c.id=s.check_id where c.kind='file'"):st[p]=(o,v)
 return sum(st.get(f)==('pass','current') for f in pick),st.get(first),sum(v[1]=='current' for v in st.values())
def scene(w):
 d=daemons();say(w,'load',open('/proc/loadavg').read().split()[:3],'daemon(pid,age,cpu s)',[x[:3] for x in d if 'daemon' in x[3]] or d[:3],'others',len(d));say('  store: picked saved, first, all current',rows())
def ask(*a):
 b=time.time();r=run('status',*a);took=time.time()-b
 key=[l for l in r.stdout.splitlines() if re.search('no verdict|confirmed|completed|current|PASS|pass|no result|Running|running',l)]
 say('  status',' '.join(a[1:]) or 'plain','rc',r.returncode,f'took {took:.2f}s','|'.join(key)[:420] or (r.stdout+r.stderr)[:300])
def series(name,ats):
 b=time.time();say('##',name)
 for at in ats:
  time.sleep(max(0,b+at-time.time()));scene(f'@{at} (really {time.time()-b:.0f})')
  ask(first);ask(first);ask(first,'--wait','60000');ask(first,'--wait','60000')
 r=run('status','--json');
 try:
  j=json.loads(r.stdout);say('json',{k:j.get(k) for k in('revision','testFileCounts','testFilesByPhase','fileCountsConfirmed','daemon','notes')})
 except Exception as e:say('json',e,r.stdout[:200])

def to(n):
 global SQ,P
 P=os.path.realpath('../c-'+n);b=os.path.realpath('../b-'+n);SQ=[b+'/rust/target/debug/squeal'] if n!='stable' else ['node',b+'/plugins/claude-code/dist/cli/squeal.mjs']
def one(*a):
 b=time.time();r=run('status',first,*a);took=time.time()-b
 m=re.search('have no verdict:? ?([^.;]*)|has no verdict:? ?([^.;]*)',r.stdout)
 return took,r.returncode,(m.group(1) or m.group(2) or '')[:90] if m else 'answer'
def table(name,rounds):
 say('##',name);got={n:[] for n in B};w={n:[] for n in B}
 for k in range(rounds):
  for n in B[k%len(B):]+B[:k%len(B)]:to(n);got[n].append(one());w[n].append(one('--wait','60000'))
 for n in B:
  for what,l in(('plain',got[n]),('wait',w[n])):
   ts=sorted(x[0] for x in l);say(f'{n:8} {what:5} median {ts[len(ts)//2]:.2f}s max {ts[-1]:.2f}s rc',[x[1] for x in l],{x[2]:sum(y[2]==x[2] for y in l) for x in l})
for n in B:
 to(n);r=run('start');say(n,'start',r.returncode,(r.stdout+r.stderr)[:150]);r=run('run','tests',*pick,'--wait','600000');say(n,'run',r.returncode,(r.stdout+r.stderr)[:160].strip(),'saved',rows())
for n in B:
 to(n);say(n,'text',run('status',first).stdout[:900])
time.sleep(5);table('at rest, no edit, each in turn',12)
for n in B:
 to(n);open(P+'/src/runners/vitest/index.ts','a').write('\n// an edit\n')
 r=run('run','tests',*pick,'--wait','600000');say(n,'edit run',r.returncode)
 b=time.time()
 for at in(0,30,60,90):
  time.sleep(max(0,b+at-time.time()));scene(n+f' @{at}');ask(first);ask(first,'--wait','60000')
 run('stop')
