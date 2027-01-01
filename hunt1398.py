# hunt1396.py <label> <squeal> <seed> <seconds> [idle test files] [pace]: with a pace also edits all the time, mostly elsewhere; random edits while 'status --wait' is asked for named tests; each answer against what the files say
import json,os,random,shutil,subprocess as sp,sys,tempfile,threading,time
L,SQ,SEED,SECS=sys.argv[1],sys.argv[2],int(sys.argv[3]),float(sys.argv[4]);G=int(os.environ.get('G','200'));LOG=[];Z=int(sys.argv[5]) if len(sys.argv)>5 else 0;N=10;PACE=float(sys.argv[6]) if len(sys.argv)>6 else 0;M=20
R=random.Random(SEED);H=tempfile.mkdtemp(prefix='h-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules');os.makedirs(H+'/tmp')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H+'/tmp',XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ['RH'])
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
now=time.time;lock=threading.Lock();k=0
def put(n,t):
 global k
 with lock:k+=1;t_=f'{H}/tmp/w{k}'
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(t_,'w').write(t);os.replace(t_,P+'/'+n)
S=dict(shared=0,**{f'own{i}':0 for i in range(N)},**{f'mid{i}':0 for i in range(N)},**{f'body{i}':0 for i in range(N)},**{f'join{i}':0 for i in range(N)});hist=[]
good=lambda s,i:s['shared']%5!=3 and s[f'own{i}']%2==0 and s[f'mid{i}']%3!=2 and s[f'body{i}']%4!=3
# What a wait for the test itself, or for its source, has to say: t/n{i}, and t/j{i} if that reads the source now.
state=lambda:{i:(good(S,i),[None,True,False][S[f'join{i}']%3]) for i in range(N)}
def write(n):
 v=S[n];i=n[-1]
 if n[:4]=='join':put(f't/j{i}.test.mjs',"import test from 'node:test';"+(f"import '../own{i}.mjs';" if v%3 else '')+f"test('x',()=>{{if({v}%3===2)throw Error('joined')}});\n");return
 if n=='shared' or n[:3]=='own':put(n+'.mjs',f'export const v={v};\n')
 elif n[:3]=='mid':put(n+'.mjs',f"export {{v}} from './own{i}.mjs';export const m={v};\n")
 else:put(f't/n{i}.test.mjs',f"import test from 'node:test';import{{v,m}}from'../mid{i}.mjs';import{{v as s}}from'../shared.mjs';test('x',()=>{{if({v}%4===3||v%2!==0||m%3===2||s%5===3)throw Error('red '+[{v},v,m,s])}});\n")
def snap():hist.append((now(),state()))
def edit(r,names):
 kind=r.choice(['own','own','mid','body','join','join','shared','shared','other','new','commit'])
 if kind=='other':put('note.txt',str(r.random()))
 elif kind=='new':put(f'new{r.randrange(9)}.mjs',str(r.randrange(99)))
 elif kind=='commit':run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
 else:
  n='shared' if kind=='shared' else kind+str(r.choice(names) if r.random()<.8 else r.randrange(N))
  S[n]=S[n]+1 if r.random()<.7 else max(0,S[n]-1)
  # The earliest moment at which the files can say it.
  was=S[n];hist.append((now(),state()));a=now();write(n);LOG.append((a,now(),n,S[n]))
 return kind
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
for n in S:write(n)
for i in range(G):put(f't/g{i:04}.test.mjs',f"import fs from 'node:fs';import test from 'node:test';import{{v}}from'../shared.mjs';test('x',async()=>{{await new Promise(r=>setTimeout(r,40));fs.appendFileSync('{H}/ends','.')}});\n")
put('idle.mjs','export const v=0;\n')
for i in range(Z):put(f't/z{i:05}.test.mjs',"import test from 'node:test';import{v}from'../idle.mjs';test('x',()=>{});\n")
for i in range(M):put(f'e{i}.mjs','export const v=0;\n');put(f't/e{i}.test.mjs',f"import test from 'node:test';import{{v}}from'../e{i}.mjs';test('x',()=>{{}});\n")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x');snap()
ends=lambda:os.path.getsize(H+'/ends') if os.path.exists(H+'/ends') else 0
T=dict(rounds=0,green=0,red=0,none=0,wrong=0,beside=0);ms=[];miss=[];kinds={}
try:
 run(SQ,'start');run(SQ,'status','--json','--wait','60000',*[f't/{x}{i}.test.mjs' for x in 'nj' for i in range(N)]);end=now()+SECS
 while now()<end:
  names=R.sample(range(N),R.choice([1,1,2,3]));how={i:R.choice([f't/n{i}.test.mjs',f'own{i}.mjs',f'own{i}.mjs',f'own{i}.mjs']) for i in names};kinds_=[edit(R,names) for _ in range(R.choice([1,1,2]))]
  if R.random()<.5:time.sleep(R.random()*.6)
  r2=random.Random(R.random());m=sorted(ms[-9:])[len(ms[-9:])//2] if ms else .4;plan=sorted(R.random()*1.3*m for _ in range(R.choice([0,1,1,2,3])));t0=now();stop=threading.Event()
  def later():
   while PACE:
    if stop.wait(PACE*(.5+r2.random())):return
    if r2.random()<.75:put(f'e{r2.randrange(M)}.mjs',f'export const v={r2.random()};\n');kinds_.append('+else')
    else:kinds_.append('+'+edit(r2,names))
   for at in plan:
    if stop.wait(max(0,t0+at-now())):return
    kinds_.append('+'+edit(r2,names))
  th=threading.Thread(target=later);th.start();e0=ends()
  r=run(SQ,'status','--json','--wait','60000',*[how[i] for i in names]);t1=now();stop.set();th.join()
  T['rounds']+=1;ms.append(t1-t0)
  for x in kinds_:kinds[x]=kinds.get(x,0)+1
  if r.returncode not in(0,1):T['none']+=1;print('  none',r.returncode,f'{t1-t0:.1f}s',kinds_,(r.stdout+r.stderr)[-200:] if t1-t0<59 else '',flush=True);continue
  T['green' if r.returncode==0 else 'red']+=1
  files={f['path']:f.get('verdict') for f in json.loads(r.stdout)['selection']['testFiles']}
  v=lambda f:None if f not in files else files[f]=='pass';said={i:(v(f't/n{i}.test.mjs'),v(f't/j{i}.test.mjs') if how[i][0]=='o' else 0) for i in names};same=lambda st,i:st[i][0]==said[i][0] and (how[i][0]!='o' or st[i][1]==said[i][1]);h=[x for x in hist if x[0]<=t1]
  ok=(r.returncode==0)==all(x is not False for s in said.values() for x in s if x!=0 or x is False)
  # The latest state of the files that it can be about.
  for j in range(len(h)-1,-1,-1):
   if all(same(h[j][1],i) for i in names):break
  else:j=-1
  after=h[j+1][0] if j>=0 and j+1<len(h) else None
  if not ok or j<0 or after is not None and after<t0:
   T['wrong']+=1
   for i in names:
    fit=[x[0] for x in h if same(x[1],i)];nxt=[x[0] for x in h if fit and x[0]>fit[-1]]
    print(f'  {how[i]} said {said[i]} files say {state()[i]} last fitting state until {"now" if not nxt else f"{nxt[0]-t0:.3f}s"}',flush=True)
   print('  edits (s from the start of the wait: begin end name value)',[(round(a-t0,4),round(b-t0,4),n,v) for a,b,n,v in LOG[-8:]],'end',round(t1-t0,3),'commits/others',kinds_,flush=True)
   sel=json.loads(r.stdout);print('  answer',json.dumps({q:sel[q] for q in sel if q not in('selection',)})[:1500],flush=True)
   print('  rows',json.dumps([x for x in sel['selection']['testFiles']])[:3000],flush=True)
   for q in (['--json'],['--json','--wait','20000']):
    a=run(SQ,'status',*q,*[how[i] for i in names]);
    try:print('  again',q,a.returncode,[(x['path'],x.get('verdict'),x.get('state')) for x in json.loads(a.stdout)['selection']['testFiles']],flush=True)
    except Exception as e:print('  again',q,a.returncode,e,a.stdout[-300:],a.stderr[-300:],flush=True)
   if os.environ.get('KEEP') and T['wrong']<4:
    d=f"{os.environ['KEEP']}/{L}-{SEED}-{T['wrong']}";os.makedirs(d)
    sp.run(f'find {H} -name "*.sqlite*" -size -60M -exec cp --parents -t {d} {{}} +; find {H} -name "*.log" -size -20M -exec cp --parents -t {d} {{}} +',shell=True)
   if 1:print('WRONG',[how[i] for i in names],said,r.returncode,kinds_,f'edit {t1-after:.3f}s before the end, command {t1-t0:.3f}s' if after else '',flush=True)
  elif after is not None:miss.append(round(t1-after,3))
  e=ends();time.sleep(.08);T['beside']+=ends()>e
  if R.random()<.15:run(SQ,'status','--json','--wait','60000','.')
finally:
 run(SQ,'stop');ms.sort();print(f'HUNT {L} seed={SEED}',T,f'seconds median {ms[len(ms)//2]:.2f} p90 {ms[int(.9*len(ms))]:.2f} max {ms[-1]:.2f}' if ms else '','edits missed, seconds before the end:',sorted(miss),kinds,flush=True);shutil.rmtree(H,ignore_errors=True)
