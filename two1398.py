# two1398.py <label> <squeal> <seed> <seconds> [idle test files]: two sources written directly after each other, then at once a wait for both or for three; each answer against what the files say
import hashlib,json,os,random,shutil,sqlite3,subprocess as sp,sys,tempfile,threading,time
L,SQ,SEED,SECS=sys.argv[1],sys.argv[2],int(sys.argv[3]),float(sys.argv[4]);Z=int(sys.argv[5]) if len(sys.argv)>5 else 0
G=int(os.environ.get('G','200'));N=10;now=time.time
R=random.Random(SEED);H=tempfile.mkdtemp(prefix='t-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules');os.makedirs(H+'/tmp')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H+'/tmp',XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ['RH'])
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
lock=threading.Lock();k=0
def put(n,t):
 global k
 with lock:k+=1;t_=f'{H}/tmp/w{k}'
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(t_,'w').write(t);os.replace(t_,P+'/'+n)
S=dict(shared=0,**{f'{a}{i}':0 for a in('own','mid','body','join') for i in range(N)});hist=[];LOG=[]
good=lambda s,i:s['shared']%5!=3 and s[f'own{i}']%2==0 and s[f'mid{i}']%3!=2 and s[f'body{i}']%4!=3
state=lambda:{i:(good(S,i),[None,True,False][S[f'join{i}']%3]) for i in range(N)}
SEEN=f"import fs from 'node:fs';import test from 'node:test';const saw=(...a)=>fs.appendFileSync('{H}/seen',a.join(' ')+' '+Date.now()+'\\n');"
def write(n):
 v=S[n];i=n[-1]
 if n[:4]=='join':put(f't/j{i}.test.mjs',SEEN+(f"import {{v as o}} from '../own{i}.mjs';saw('j{i}','own',o);" if v%3 else '')+f"test('x',()=>{{if({v}%3===2)throw Error('joined')}});\n")
 elif n=='shared' or n[:3]=='own':put(n+'.mjs',f'export const v={v};\n')
 elif n[:3]=='mid':put(n+'.mjs',f"export {{v}} from './own{i}.mjs';export const m={v};\n")
 else:put(f't/n{i}.test.mjs',SEEN+f"import{{v,m}}from'../mid{i}.mjs';import{{v as s}}from'../shared.mjs';saw('n{i}','own',v,'mid',m,'shared',s);test('x',()=>{{if({v}%4===3||v%2!==0||m%3===2||s%5===3)throw Error('red '+[{v},v,m,s])}});\n")
def edit(r,n):
 if n=='other':put('note.txt',str(r.random()));return
 if n=='new':put(f'new{r.randrange(9)}.mjs',str(r.randrange(99)));return
 if n=='commit':run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x');return
 # Mostly back and forth, so that the store already has the result; else a value it never saw.
 S[n]=S[n]+1 if r.random()<.5 else max(0,S[n]-1);a=now();hist.append((a,state()));write(n);LOG.append((a,now(),n,S[n]))
def step(n,d):
 a=now();S[n]=max(0,S[n]+d);hist.append((a,state()));write(n);LOG.append((a,now(),n,S[n]))
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
for i in range(N):S[f'join{i}']=i%3
for n in S:write(n)
for i in range(G):put(f't/g{i:04}.test.mjs',"import test from 'node:test';import{v}from'../shared.mjs';test('x',async()=>{await new Promise(r=>setTimeout(r,40))});\n")
put('idle.mjs','export const v=0;\n')
for i in range(Z):put(f't/z{i:05}.test.mjs',"import test from 'node:test';import{v}from'../idle.mjs';test('x',()=>{});\n")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x');hist.append((now(),state()))
def db():
 f=sp.run(['find',H,'-name','store.sqlite'],capture_output=True,text=True).stdout.split();return sqlite3.connect(f'file:{f[0]}?mode=ro',uri=True,timeout=5)
def disk(n):
 p=P+'/'+n
 try:b=open(p,'rb').read();s=os.stat(p);return dict(text=b.decode()[:40].strip(),sha=hashlib.sha1(b'blob %d\0'%len(b)+b).hexdigest()[:12],ino=s.st_ino,mtime=round(s.st_mtime_ns/1e6,3))
 except OSError as e:return str(e)
def rows(names,t0,when):
 c=db();out=[]
 ask=lambda q,*a:c.execute(q,a).fetchall()
 for i in names:
  for f in(f'own{i}.mjs',f'mid{i}.mjs'):out.append(f'   {when} {f} disk {disk(f)} store {[(h[:12],ino,m) for h,ino,m in ask("select hash,inode,mtime_ms from file_hashes where path=?",f)]}')
  for f in(f't/n{i}.test.mjs',f't/j{i}.test.mjs'):
   out.append(f'   {when} {f} key {[(x and x[:12],r,p) for x,r,p in ask("select key,revision,pending from test_file_keys where path=?",f)]} known {ask("select k.outcome,k.validity,k.pending_phase from known_states k join checks c on c.id=k.check_id where c.test_path=?",f)}')
   for x in ask("select r.key,r.outcome,r.revision,r.run_id,r.recorded_at from results r join checks c on c.id=r.check_id where c.test_path=? order by r.recorded_at desc limit 5",f):
    u=ask("select revision,started_at,ended_at from runs where id=?",x[3]);out.append(f'      result key {x[0][:12]} {x[1]} revision {x[2]} run {x[3][:8]} saved {x[4]/1000-t0:.3f}s run {[(a,round(b/1000-t0,3),d and round(d/1000-t0,3)) for a,b,d in u]}')
 out.append(f'   {when} revisions (s from the wait) '+str([(n,round(a/1000-t0,3),t,ch[:160]) for n,a,t,ch in ask("select number,created_at,trigger,changes from revisions order by number desc limit 7")]))
 print('\n'.join(out),flush=True)
T=dict(extra=0,rounds=0,green=0,red=0,none=0,wrong=0);by={};ms=[];errors=0
verd=lambda r:{f['path']:(f.get('verdict'),f.get('state')) for f in json.loads(r.stdout)['selection']['testFiles']}
try:
 run(SQ,'start');run(SQ,'status','--json','--wait','60000',*[f't/{x}{i}.test.mjs' for x in 'nj' for i in range(N)]);end=now()+SECS;n_=0
 while now()<end:
  n_+=1;a,b,c=R.sample(range(N),3);gap=R.choice([0,1,5,20]);three=R.random()<.5;names=[a,b]+[c]*three;R.shuffle(names)
  before=R.choice([None]*6+['shared','commit','other','new',f'join{R.randrange(N)}',f'mid{R.randrange(N)}'])
  if before:edit(R,before);time.sleep(R.choice([0,.05,.3]))
  new=R.random()<.3
  for z,x in enumerate((a,b)):
   if z and gap:time.sleep(gap/1000)
   v=S[f'own{x}'];step(f'own{x}',100+2*R.randrange(400)+1 if new else (1 if v<1 or v<4 and R.random()<.5 else -1))
  r2=random.Random(R.random());late=R.choice([None,None,f'mid{b}',f'mid{a}','other',f'own{c}']);at=R.random()*1.3;stop=threading.Event();t0=now();m=sorted(ms[-9:])[len(ms[-9:])//2] if ms else .4
  def later():
   if late and not stop.wait(at*m):edit(r2,late)
  th=threading.Thread(target=later);th.start()
  r=run(SQ,'status','--json','--wait','60000',*[f'own{i}.mjs' for i in names]);t1=now();stop.set();th.join()
  T['rounds']+=1;ms.append(t1-t0);by.setdefault(gap,[0,0]);by[gap][0]+=1
  if r.returncode not in(0,1):T['none']+=1;print('  none',r.returncode,f'{t1-t0:.1f}s',(r.stdout+r.stderr)[-200:] if T['none']<4 else '',flush=True);continue
  T['green' if r.returncode==0 else 'red']+=1;said=verd(r);J=json.loads(r.stdout)
  v=lambda f:None if f not in said else said[f][0]=='pass'
  told={i:(v(f't/n{i}.test.mjs'),v(f't/j{i}.test.mjs')) for i in names}
  h=[x for x in hist if x[0]<=t1];last=max(j for j,x in enumerate(h) if x[0]<=t0);more=lambda s,i:s[i][1] is None and told[i][1] is True and said[f't/j{i}.test.mjs'][1]=='current';fits=lambda s:all(s[i]==told[i] or s[i][0]==told[i][0] and more(s,i) for i in names)
  okay=any(fits(x[1]) for x in h[last:]);T['extra']+=okay and not any(all(x[1][i]==told[i] for i in names) for x in h[last:])
  # Any one failure is enough for the command, but never a pass beside it.
  code=(r.returncode==0)==(False not in[x for s in told.values() for x in s])
  if okay and code:continue
  T['wrong']+=1;by[gap][1]+=1
  print(f'WRONG round {n_} revision {J["revision"]} code {r.returncode} command {t1-t0:.3f}s gap {gap} ms order {a},{b} asked {names} before {before} late {late} at {at*m:.3f}s pause new={new}',flush=True)
  for i in names:
   fit=[x[0] for x in h if x[1][i]==told[i]];nxt=[x[0] for x in h if fit and x[0]>fit[-1]];print(f'  own{i} told {told[i]} files say {h[-1][1][i]} fits until',('now' if fit and not nxt else f'{nxt[0]-t0:.4f}s' if nxt else 'never'),said.get(f't/n{i}.test.mjs'),said.get(f't/j{i}.test.mjs'),flush=True)
  print('  edits',[(round(x-t0,4),round(y-t0,4),n,w) for x,y,n,w in LOG[-7:]],flush=True)
  if T['wrong']<=12:
   try:
    print('  tests saw',[l for l in open(H+'/seen').read().split('\n') if l and l.split()[0][1:] in [str(i) for i in names]][-10:],'wait began',round(t0*1000),flush=True)
    rows(names,t0,'at once')
    for s in(2,28):
     time.sleep(s);q=run(SQ,'status','--json',*[f'own{i}.mjs' for i in names]);print(f'  {now()-t1:.0f}s later code {q.returncode} revision',json.loads(q.stdout).get('revision'),verd(q),flush=True)
     if s==2:rows(names,t0,'2 s later')
    rows(names,t0,'30 s later')
   except Exception as e:print('  could not read',repr(e),flush=True)
   end+=31
finally:
 run(SQ,'stop');ms.sort();print(f'TWO {L} seed={SEED} idle={Z}',T,'by gap in ms [waits, wrong]',dict(sorted(by.items())),f'seconds median {ms[len(ms)//2]:.2f} p90 {ms[int(.9*len(ms))]:.2f} max {ms[-1]:.2f}' if ms else '',flush=True);shutil.rmtree(H,ignore_errors=True)
