# steps.py <round> <name>...: each wait for a named test after an edit, split into its steps
import json,os,re,sqlite3,subprocess as sp,sys,threading,time,glob
R=int(sys.argv[1]);B=sys.argv[2:];open('/tmp/squeal-probe-file','w').write('test/runners/vitest/runtime-imports.test.ts')
first='test/runners/vitest/runtime-imports.test.ts';SRC='src/runners/vitest/index.ts'
t0=time.time();say=lambda*a:print(round(time.time()-t0,1),*a,flush=True);now=lambda:int(time.time()*1000)
def to(n):
 P=os.path.realpath('../c-'+n);b=os.path.realpath('../b-'+n)
 SQ=[b+'/rust/target/debug/squeal'] if n!='stable' else ['node',b+'/plugins/claude-code/dist/cli/squeal.mjs']
 env={**os.environ,'SQUEAL_PROBE_TRACE':P+'-trace.txt','SQUEAL_PROBE_FILE':first}
 return P,lambda*a:sp.run([*SQ,*a],cwd=P,capture_output=True,text=True,env=env)
class Look(threading.Thread):
 """What the store says of the named file, whenever it changes."""
 def __init__(s,P):super().__init__(daemon=True);s.P=P;s.out=[];s.go=True;s.err=0
 def run(s):
  last=None;c=None
  while s.go:
   try:
    c=c or sqlite3.connect('file:'+s.P+'/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=.2)
    rev=c.execute('select max(number) from revisions').fetchone()[0]
    ref=c.execute("select value from meta where key like 'refined.%'").fetchone()
    k=c.execute('select substr(key,1,8),revision,pending from test_file_keys where path=?',(first,)).fetchone()
    st=c.execute("select s.outcome,s.validity,s.pending_phase from known_states s join checks c on c.id=s.check_id where c.kind='file' and c.test_path=?",(first,)).fetchone()
    run=c.execute("select substr(id,1,6),started_at,ended_at,end_state,json_array_length(test_files) from runs where test_files like ? order by started_at desc limit 1",('%'+first+'%',)).fetchone()
    now_=dict(rev=rev,listed=ref and ref[0],key=k,state=st,run=run)
    if now_!=last:s.out.append((now(),now_));last=now_
   except sqlite3.Error:s.err+=1
   time.sleep(.04)
HZ=os.sysconf('SC_CLK_TCK')
class Cpu(threading.Thread):
 """Cores that each kind of process used, per second."""
 def __init__(s,P):super().__init__(daemon=True);s.P=P;s.out=[];s.go=True
 def look(s):
  got={}
  for p in glob.glob('/proc/[0-9]*'):
   try:
    c=open(p+'/cmdline').read().replace('\0',' ');f=open(p+'/stat').read().rsplit(')',1)[1].split();t=(int(f[11])+int(f[12]))/HZ
   except OSError:continue
   k='daemon' if '--serve' in c else 'host' if 'runner-host' in c else 'fork' if 'vitest' in c else 'cli' if ' status ' in c else 'other'
   got[p]=(k,t)
  return got
 def run(s):
  a=s.look()
  while s.go:
   time.sleep(1);b=s.look();d={}
   for p,(k,t) in b.items():d[k]=d.get(k,0)+t-(a[p][1] if p in a and a[p][0]==k else 0)
   s.out.append((now(),{k:round(v,2) for k,v in d.items() if v>.02}));a=b
def wait(P,sq,what,t):
 """One named wait. t: ms since the edit are counted from there."""
 at={t:os.path.getsize(t) for t in glob.glob('/tmp/squeal-probe-trace-*')};cp=Cpu(P);cp.start()
 l=Look(P);l.start();time.sleep(.15);b=now();e=t or b
 if t is None:open(P+'/'+SRC,'a').write('\n// edit %d\n'%b);e=b
 r=sq('status','--wait','60000',first);end=now();time.sleep(.1);l.go=False;l.join()
 say('=',what,'rc',r.returncode,f'waited {(end-b)/1000:.2f}s','load',open('/proc/loadavg').read().split()[0],[x for x in r.stdout.splitlines() if 'Named test files' in x][:1])
 for m,v in l.out:print('   S',m-b,json.dumps(v))
 cp.go=False;cp.join()
 for tr in glob.glob('/tmp/squeal-probe-trace-*'):
  for x in open(tr).read()[at.get(tr,0):].splitlines()[:900]:
   m,_,v=x.partition(' ')
   if m.isdigit():print('   E',int(m)-b,v[:420])
 for m,v in cp.out:print('   P',m-b,v)
 for x in [x for x in r.stderr.splitlines() if 'PROBE' in x][:60]:print('   C',x[6:300])
 sys.stdout.flush();return e
for n in B:
 P,sq=to(n);r=sq('start');say('##',n,'start',r.returncode)
 if n not in('b266','stable'):pass
 for k in range(60):
  r=sq('run','tests',first,'--wait','300000')
  if r.returncode==0:break
  time.sleep(2)
 say(n,'ready',k,r.returncode,r.stdout[:160].replace('\n',' '));time.sleep(8)
 old=open(P+'/'+SRC).read()
 e=wait(P,sq,n+' edit',None);b=time.time()
 for at in(25,50,75):
  time.sleep(max(0,b+at-time.time()));wait(P,sq,n+f' +{at}',e)
 open(P+'/'+SRC,'w').write(old);time.sleep(1);r=sq('stop');say(n,'stop',r.returncode);time.sleep(3)
