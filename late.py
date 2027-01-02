# late.py <squeal> <label> <seconds>: two node:test files, edits that fail and pass in turn; time from the end of the last run to the answer, with the disk's own delay beside it
import json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,threading,time
SQ,L,S=sys.argv[1],sys.argv[2],int(sys.argv[3]);H=tempfile.mkdtemp(prefix='la-',dir=os.environ['TMPDIR']);P=H+'/repo'
env=dict(PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,SQUEAL_RUNNER_HOST=os.environ.get('RH',''))
run=lambda*a:sp.run(a,cwd=P,env=env,capture_output=True,text=True)
def put(n,t):
 os.makedirs(os.path.dirname(P+'/'+n),exist_ok=True);open(P+'/'+n,'w').write(t)
put('package.json','{"type":"module"}');put('.gitignore','node_modules/\n');open(H+'/trace','w').close()
put('squeal.config.json','{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}')
put('src/a.mjs','export const v=1;\n')
for n in 'ab':put(f't/{n}.test.mjs',f"import test from 'node:test';import a from'node:assert';import{{v}}from'../src/a.mjs';test('{n}',()=>a.ok(v>0));")
run('git','init','-q');run('git','add','-A');run('git','-c','user.name=x','-c','user.email=x@example.org','commit','-qm','x')
disk=[];stop=False
def probe():
 f=open(H+'/disk','w')
 while not stop:
  b=time.time();f.write('x');f.flush();os.fsync(f.fileno());disk.append((b,time.time()-b));time.sleep(.05)
threading.Thread(target=probe,daemon=True).start()
late=[];all=[];shown=0
try:
 run(SQ,'start');run(SQ,'status','--wait','60000')
 st=sp.run(['find',P+'/.git','-name','store.sqlite'],capture_output=True,text=True).stdout.split()[0]
 end=time.time()+S;i=1
 while time.time()<end:
  i+=1;bad=i%2;b=time.time();put('src/a.mjs',f'export const v={"-" if bad else ""}{i};\n');r=run(SQ,'status','--wait','30000','src/a.mjs');e=time.time()
  db=sqlite3.connect('file:'+st+'?mode=ro',uri=True);rows=db.execute('select started_at,ended_at,test_files from runs where started_at>=? order by 1',(int(b*1000),)).fetchall();db.close()
  done=max([x[1]/1000 for x in rows if x[1]] or [b]);gap=e-done;d=max([x for t,x in disk if t+x>=b and t<=e] or [0])
  all.append((bad,gap,e-b,d,done-b));ok=r.returncode==(1 if bad else 0)
  if gap>1 or e-b>3 or not ok:
   print(f'{L} LATE i={i} {"fail" if bad else "pass"} exit {r.returncode} answer {e-b:.2f} s, after the last run {gap:.2f} s, disk at most {d:.2f} s, runs',[(x[0]-int(b*1000),x[1] and x[1]-int(b*1000)) for x in rows],time.strftime('%H:%M:%S',time.gmtime(e)))
   if shown<3:
    shown+=1;tr=[l for l in open(H+'/trace').read().splitlines() if len(l.split())>2 and b*1000<=int(l.split()[1])<=e*1000];print('\n'.join('   %d %s'%(int(l.split()[1])-b*1000,l[:230]) for l in tr[-60:]))
  time.sleep(.3+.37*(i%5))
 for bad in(1,0):
  x=sorted(a for a in all if a[0]==bad)
  g=sorted(a[1] for a in x);t=sorted(a[2] for a in x);n=len(g)
  print(f'{L} {"fail" if bad else "pass"}: {n} edits; after the last run median {g[n//2]:.2f}, 95% {g[int(n*.95)]:.2f}, most {g[-1]:.2f} s; answer median {t[n//2]:.2f}, most {t[-1]:.2f} s; over 1 s: {sum(a>1 for a in g)}')
 print(f'{L} slowest answers: (fail?, after the last run, answer, disk at most, last run ended after)',[tuple(round(v,2) for v in a) for a in sorted(all,key=lambda a:-a[2])[:6]])
 print(f'{L} disk over 0.3 s in {sum(a[3]>.3 for a in all)} edits; answer over 1 s in {sum(a[2]>1 for a in all)}, both in {sum(a[2]>1 and a[3]>.3 for a in all)}')
 print(f'{L} disk: median {sorted(x for _,x in disk)[len(disk)//2]*1000:.1f} ms, most {max(x for _,x in disk)*1000:.0f} ms',flush=True)
finally:
 stop=True;run(SQ,'stop');shutil.rmtree(H,ignore_errors=True)
