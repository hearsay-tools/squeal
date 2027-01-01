import glob,json,os,socket,struct,random,shutil,subprocess as sp,sys,tempfile,threading,time
L,SQ,SEED,SECS=sys.argv[1],sys.argv[2],int(sys.argv[3]),float(sys.argv[4]);G=200;Z=int(sys.argv[5]) if len(sys.argv)>5 else 0;PACE=float(sys.argv[6]) if len(sys.argv)>6 else .8;N=6
R=random.Random(SEED);H=tempfile.mkdtemp(prefix='h-',dir=os.environ['TMPDIR']);os.chmod(H,0o700);P=H+'/repo';os.makedirs(P+'/node_modules');os.makedirs(H+'/tmp')
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H+'/tmp',XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ['RH'])
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
now=time.time;lock=threading.Lock();k=0
def put(n,t):
 global k
 with lock:k+=1;t_=f'{H}/tmp/w{k}'
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(t_,'w').write(t);os.replace(t_,P+'/'+n)

# keys1396.py <label> <squeal> <seed> <seconds> [idle test files] [seconds between edits]: does the daemon ever say of a whole list a key that is older than an edit?
S={f'{k}{i}':0 for i in range(N) for k in('own','mid','body')};D={i:{'a'} for i in range(N)};X={i:None for i in range(N)};hist={i:[] for i in range(N)};U=0;edits=[]
state=lambda i:(S[f'own{i}'],S[f'mid{i}'],S[f'body{i}'],frozenset(D[i]),X[i])
good=lambda s:s[0]%4!=3 and s[1]%4!=3 and len(s[3])%5!=4
def write(n):
 v=S[n];i=int(n[-1]);e=f"import'../ex{X[i]}.mjs';" if X[i] is not None else ''
 if n[:3]=='own':put(n+'.mjs',f'export const v={v};\n')
 elif n[:3]=='mid':put(n+'.mjs',f"export {{v}} from './own{i}.mjs';export const m={v};\n")
 else:put(f't/n{i}.test.mjs',f"import fs from'node:fs';import test from 'node:test';import{{v,m}}from'../mid{i}.mjs';{e}const d=fs.readdirSync(new URL('../dir{i}',import.meta.url)).length;test('x',()=>{{if(v%4===3||m%4===3||d%5===4)throw Error('red '+[{v},v,m,d])}});\n")
def edit(r):
 global U
 i=r.randrange(N);kind=r.choice(['own','own','mid','body','add','add','del','import','away','note','idle','shared']);U+=1;t=now()
 if kind in('own','mid','body'):S[f'{kind}{i}']=U;write(f'{kind}{i}')
 elif kind=='add':D[i].add(f'u{U}');put(f'dir{i}/u{U}','x')
 elif kind=='del':
  f=r.choice(sorted(D[i]))
  if len(D[i])<2:return
  D[i].remove(f);os.unlink(f'{P}/dir{i}/{f}')
 elif kind=='import':put(f'ex{U}.mjs',f'export const e={U};\n');X[i]=U;S[f'body{i}']=U;write(f'body{i}')
 elif kind=='away':X[i]=None;S[f'body{i}']=U;write(f'body{i}')
 elif kind=='note':put(f'notes/n{U}.txt','x')
 elif kind=='idle':put('idle2.mjs',str(U))
 else:put('shared.mjs',f'export const v={U};\n')
 edits.append((t,now(),kind));h=hist[i]
 if kind not in('note','idle','shared'):h.append((t,now(),state(i)))
def possible(i,a,b):
 # State j holds from the start of its write to the end of the next write.
 h=hist[i][:];return{h[j][2] for j in range(len(h)) if h[j][0]<=b and(j+1==len(h) or h[j+1][1]>=a)}
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json',json.dumps({"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{f"t/n{i}.test.mjs":[f"dir{i}/**"] for i in range(N)} if L!='control' else {},"coverage":{"enabled":False},"baseline":{"onStart":"lookup-only"}}))
for n in S:write(n)
for i in range(N):put(f'dir{i}/a','x')
put('shared.mjs','export const v=0;\n');put('idle.mjs','export const v=0;\n')
for i in range(G):put(f't/g{i:04}.test.mjs',"import test from 'node:test';import{v}from'../shared.mjs';test('x',async()=>{await new Promise(r=>setTimeout(r,40))});\n")
for i in range(Z):put(f't/z{i:05}.test.mjs',"import test from 'node:test';import{v}from'../idle.mjs';test('x',()=>{});\n")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
for i in range(N):hist[i].append((0,now(),state(i)))
def rd(s,n):
 b=b''
 while len(b)<n:
  c=s.recv(n-len(b))
  if not c:raise OSError('closed')
  b+=c
 return b
def frame(s):return json.loads(rd(s,struct.unpack('>I',rd(s,4))[0]))
def call(tag,params,secs):
 s=socket.socket(socket.AF_UNIX);s.settimeout(secs+2);s.connect(SOCK)
 try:
  g=frame(s);b=bytes([tag])+json.dumps([1,g[1],g[2],g[3],int((time.time()+secs)*1000),params],separators=(',',':')).encode();s.sendall(struct.pack('>I',len(b))+b);return frame(s)
 finally:s.close()
keys={};T=dict(asked=0,whole=0,current=0,wrong=0,verdict=0,errors=0);stop=threading.Event();said=[];errs={};revs=set()
def asker(r):
 while not stop.is_set():
  names=r.sample(range(N),r.choice([1,1,2,N]));a=now()
  try:
   v=call(4,[P,REG,[f't/n{i}.test.mjs' for i in names],False],.5);b=now()
  except Exception as e:v=None;b=now();x=repr(e)[:60]
  rows=None
  if isinstance(v,list):
   v=next((x for x in v if isinstance(x,dict)),v);rows=v.get('files') if isinstance(v,dict) else None
   if rows is None:x=str(v)[:80]
  with lk:
   T['asked']+=1
   if rows is None:T['errors']+=1;errs[x]=errs.get(x,0)+1
   else:
    o=v['observation'];whole=o['ready'] and not(o['conflict'] or o['held'] or o['problem'] or o['quiet']);T['whole']+=whole;cur=bool(rows) and all(f['current'] for f in rows)
    if whole and len(rows)!=len(names):T['wrong']+=1;print('WRONG rows',names,rows,flush=True)
    if whole:revs.add(o['revision'])
    for f in rows:
     if not(whole and f['current']):continue
     T['current']+=1;i=int(f['path'][3]);p=possible(i,a,b);q=keys.get((i,f['key']),p)&p
     if not q:T['wrong']+=1;print('WRONG key',i,f,sorted(map(str,p)),'was',keys[i,f['key']],f'{a:.3f} {b:.3f}',[(round(x-a,3),k) for x,_,k in edits[-6:]],flush=True)
     else:
      keys[i,f['key']]=q;k=f['known'];red=k['fail']>0
      if not any(good(s)!=red for s in q):T['verdict']+=1;print('WRONG verdict',i,f,q,flush=True)
    if whole and cur:
     for i in names:said.append((i,a,b))
  time.sleep(r.random()*.06)
lk=threading.Lock()
try:
 run(SQ,'start');r=run(SQ,'status','--json','--wait','100000','.')
 SOCK=glob.glob(H+'/squeal/*.sock*')+glob.glob(H+'/squeal/*');SOCK=[x for x in SOCK if __import__('stat').S_ISSOCK(os.stat(x).st_mode)][0]
 st=call(7,None,5);print(json.dumps(st)[:300]) if '-v' in sys.argv else 0;REG=next(w['registration'] for x in st if isinstance(x,dict) for y in x.values() if isinstance(y,list) for w in y if isinstance(w,dict) and 'registration' in w)
 for m in range(3):
  for i in range(N):S[f'own{i}']+=4;t=now();write(f'own{i}');hist[i].append((t,now(),state(i)))
  run(SQ,'status','--json','--wait','60000','.')
 w=random.Random(SEED+100);ts=[threading.Thread(target=asker,args=(random.Random(SEED*10+j),)) for j in range(2)];[t.start() for t in ts];end=now()+SECS;t0=now()
 while now()<end:
  if w.random()<.1:time.sleep(w.random()*.02)
  else:time.sleep(PACE*(.5+w.random()))
  with lk:edit(w)
 stop.set();[t.join() for t in ts]
 # A wait for one file that begins at any moment: when does the first whole answer with its result come?
 W=[]
 for _ in range(400):
  i=R.randrange(N);t=t0+R.random()*SECS*.8;W.append(min((b-t for j,a,b in said if j==i and a>=t),default=99))
 W.sort();q=lambda x:round(W[int(x*len(W))],2)
finally:
 stop.set();run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)
print(f'KEYS {L} seed={SEED} files={Z} pace={PACE}',T,f'edits {len(edits)} revisions {len(revs)} keys {len(keys)} errors {errs}; a wait at any moment would end after: median {q(.5)} p90 {q(.9)} max {q(.9999)}',flush=True)
