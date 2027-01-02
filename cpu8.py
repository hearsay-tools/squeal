# cpu8.py <label> <squeal> <rot|one> <edits>: 8 worktrees of one clone, 1,739 node:test files, empty record; processor time of ten edits by process and thread; PERF=<file> records the daemon
import collections,json,os,re,shutil,subprocess as sp,sys,tempfile,time
L,SQ,MODE,E=sys.argv[1],sys.argv[2],sys.argv[3],int(sys.argv[4]);T=os.environ['TMPDIR'];H=tempfile.mkdtemp(prefix='c-',dir=T);P=H+'/repo';N,WT=1739,8
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a,cwd=P:sp.run(a,cwd=cwd,env=env,capture_output=True,text=True)
def put(n,t,r=P):os.makedirs(os.path.dirname(r+'/'+n),exist_ok=True);open(r+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n')
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}')
for i in range(N//20+1):put(f'src/m{i}.mjs','export const v=0;\n')
for i in range(N):put(f't/z{i:05}.test.mjs',f"import test from 'node:test';import{{v}}from'../src/m{i//20}.mjs';test('x',()=>v);")
for j in range(1340):put(f'pkg{j%9}/src/part{j}/workers/main.ts','')
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
W=[P]
for i in range(1,WT):run('git','worktree','add','-q','--detach',f'{H}/w{i}');W.append(f'{H}/w{i}')
TK=os.sysconf('SC_CLK_TCK')
SHIM=os.environ.get('SHIM')
if SHIM: # counts the git calls: who, which
 os.makedirs(H+'/bin');G=shutil.which('git');open(H+'/bin/git','w').write(f'#!/bin/sh\nprintf "%s %s\\n" "$PWD" "$*" >> {H}/git.log\nexec {G} "$@"\n');os.chmod(H+'/bin/git',0o755);env['PATH']=H+'/bin:'+env['PATH']
def times(f):f=open(f).read();c=f[f.index('(')+1:f.rindex(')')];f=f.rsplit(')',1)[1].split();return c,(int(f[11])+int(f[12]))/TK,(int(f[13])+int(f[14]))/TK
def procs():
 d={}
 for p in os.listdir('/proc'):
  if not p.isdigit():continue
  try:
   c=open(f'/proc/{p}/cmdline').read().replace('\0',' ')
   if H not in c+open(f'/proc/{p}/environ').read():continue
   _,o,k=times(f'/proc/{p}/stat');d[p]=(re.sub(r'\S*/','',c)[:70].replace(H,'H'),o,k,{t:times(f'/proc/{p}/task/{t}/stat')[:2] for t in os.listdir(f'/proc/{p}/task')})
  except OSError:pass
 return d
def quiet():
 n=0;a=sum(x[1]+x[2] for x in procs().values());b=time.time()
 while n<6 and time.time()-b<60:time.sleep(.5);c=sum(x[1]+x[2] for x in procs().values());n=n+1 if abs(c-a)<.03 else 0;a=c
try:
 for w in W:run(SQ,'start',cwd=w)
 for w in W:run(SQ,'status','--wait','60000','t/z00000.test.mjs',cwd=w)
 quiet();a=procs();D=[p for p,x in a.items() if '--serve-live' in x[0] or 'daemon' in x[0]];print(L,MODE,'daemons',len(D),[x[0] for x in a.values()][:3],flush=True)
 pf=sp.Popen(['perf','record','-o',os.environ['PERF'],'-F','1999','-g','-p',','.join(D)],stdout=sp.DEVNULL,stderr=sp.DEVNULL) if os.environ.get('PERF') else None
 if SHIM:open(H+'/git.log','w').close()
 t0=time.time();lat=[]
 for i in range(E):
  w=W[i%WT] if MODE=='rot' else P;b=time.time();put(f'src/m{i}.mjs',f'export const v={i+1};\n',w);r=run(SQ,'status','--wait','30000',f'src/m{i}.mjs',cwd=w);lat.append(round(time.time()-b,2))
 quiet();z=procs()
 if pf:pf.send_signal(2);pf.wait()
 own=sum(x[1]-a[p][1] if p in a else x[1] for p,x in z.items() if p in D);kids=sum(x[2]-a[p][2] if p in a else x[2] for p,x in z.items() if p in D);rest=sum(x[1]+x[2]-(a[p][1]+a[p][2] if p in a else 0) for p,x in z.items() if p not in D)
 print(f'{L} {MODE} {E} edits: daemons own {own:.2f} s, their ended children {kids:.2f} s, other live processes {rest:.2f} s, in {time.time()-t0:.0f} s; seconds of each wait {lat}',flush=True)
 by=collections.Counter();cnt=collections.Counter()
 for p in D:
  if p in z:
   for t,(c,o) in z[p][3].items():
    o-=a[p][3].get(t,(0,0))[1]
    if o>0:by[c]+=o;cnt[c]+=1
 print('   threads',' '.join(f'{c}x{cnt[c]}={o:.2f}' for c,o in by.most_common(14)),f'| ended threads {own-sum(by.values()):.2f}',flush=True)
 if MODE=='one' and len(D)==1:print('   each:',sorted((round(o-a[D[0]][3].get(t,(0,0))[1],2),c) for t,(c,o) in z[D[0]][3].items())[-16:],flush=True)
 if SHIM:
  c=collections.Counter()
  for l in open(H+'/git.log'):
   l=l.strip().replace(H,'H');l=re.sub(r'H/(repo|w\d)','W',l);l=re.sub(r'\b[0-9a-f]{40}\b','SHA',l);c[l[:170]]+=1
  print('   git calls',sum(c.values()));[print('     ',n,l) for l,n in c.most_common(16)]
finally:
 for w in W:run(SQ,'stop',cwd=w)
 shutil.rmtree(H,ignore_errors=True)
