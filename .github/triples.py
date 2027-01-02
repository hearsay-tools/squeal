import sqlite3,re,json,os,sys,time,tempfile,traceback,subprocess as sp,threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); mono=time.monotonic
sleep=time.sleep
N=24
A='t/t22.test.mjs';B='t/t23.test.mjs';M='small.mjs';L='shared.mjs';Z='t/t00.test.mjs'
def path(i):return f't/t{i:02d}.test.mjs'
def one(side,kind,fail,round_no):
 h=P(tempfile.mkdtemp(dir=T));r=h/'r';r.mkdir();(h/'tmp').mkdir(); binary=T/'bins'/side
 dist=P.cwd()/('prev' if side=='base' else '.')/'plugins/claude-code/dist'; env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
 label=':'.join(map(str,[kind,round_no,side])); print('START',label,flush=True)
 def git(*args):sp.run(['git','-c','user.name=x','-c','user.email=x@example.org',*args],env=env,cwd=r,check=True)
 def write(f,text):
  p=r/f;p.parent.mkdir(parents=True,exist_ok=True); new=h/('new'+p.name);new.write_text(text);new.replace(p)
 def cli(*args):
  start=mono(); p=sp.run([binary,*args],text=True,env=env,cwd=r,capture_output=True,timeout=37)
  return p.returncode,p.stdout,p.stderr,round(mono()-start,3)
 def until(f,sec=15):
  end=mono()+sec
  while not f():
   if mono()>end:raise Exception('timeout',label,cli('status')[1][:600],events()[-8:])
   sleep(.005)
 def log():return [l.split() for l in (h/'events').read_text().splitlines()]
 def events():return [a[0] for a in log() if a]
 def wait(arg,stage,bar=None):
  if bar:bar.wait(timeout=4)
  c,o,e,d=cli('status','--wait','24000','--json',*([arg] if arg else [])); at=time.time_ns()//1000000;ev=events();v=json.loads(o);w=v['wait'];ok=True
  if arg:
   assert w==v['selection']
   files={(f.get('testFile') or f)['path']:f.get('verdict') if f['state']=='current' else f['state'] for f in w['testFiles']}
   expected=[A] if arg==M and kind=='drop' and stage!='seed' else [A,B] if arg==M else list(map(path,range(N))) if arg in ['t',L] else [arg]
   want={i:'fail' if (stage!='seed' and i==A and fail) else 'pass' for i in expected};code=int('fail' in want.values());ok=c==code and files==want and w['complete'] and w['result']==['pass','fail'][code]
   info=[w['result'],len(files),[p for p,x in files.items() if x!='pass'],w.get('reason')]
   if not ok: print('DISAGREE',label,arg,want,files,c,e[:200])
  else:
   info=[w.get('outcome'),w.get('edit'),w.get('transitions'),v.get('testFileCounts')];ok=c==0 and (w['outcome']=='news' if fail else w['outcome']=='quiet' and 'slow-done' in ev)
  print('ANSWER',label,stage,arg or '-',c,d,info,'rev',v.get('revision'),'slowDone', 'slow-done' in ev,'ok',ok,flush=True)
  return d,ok,at,'slow-done' not in ev,c,info
 (h/'events').touch();(r/'node_modules').mkdir();write('.gitignore','node_modules/\n');write('package.json','{"name":"example","type":"module"}')
 setup={'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'tierSize':3},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True}}
 def body(i,read=True,bad=False):
  pre="import test from 'node:test';import fs from 'node:fs';import v from '../shared.mjs';"+("import small from '../small.mjs';" if i>=22 and read else "const small=0;")
  return pre+"const i="+str(i)+";"+'''
  test('result'+i, async()=>{
    const log=s=>fs.appendFileSync('../events',s+' '+Date.now()+' '+process.pid+' '+process.ppid+'\\n');
    if(v===2){
      log('start'+i); if(i===22||i===23||i===0)process.once('exit',()=>log('exit'+i));
      if(i===0){log('slow');await new Promise(r=>setTimeout(r,10000));log('slow-done')}
      if(i===22){await new Promise(r=>setTimeout(r,330));if(BAD && small===1){log('red22');throw Error('RED22')}}
      log('pass'+i);
    }
  });'''.replace('BAD',str(bad).lower())
 write(M,'export default 1;');write(L,'export default 1;')
 setup['nodeTest']=[{'name':'app','include':['t/*.test.mjs']}]
 for i in range(N):write(path(i),body(i,bad=bool(fail)))
 write('squeal.config.json',json.dumps(setup));git('init','-qb','main');git('add','.');git('commit','-qm','seed')
 try:
  with ThreadPoolExecutor(7) as pool:
   running=pool.submit(cli,'start')
   assert running.result()[0]==0
   assert wait('t','seed')[1]
   write(L,'export default 2;');until(lambda:'slow' in events());assert 'slow-done' not in events()
   if kind=='drop':write(B,body(23,False))
   args=[A,M,B,L,'']
   launched=time.time_ns()//1000000
   b=threading.Barrier(len(args)); jobs=[pool.submit(wait,arg,'race',b) for arg in args];res=[j.result() for j in jobs]
   final=wait('t','final'); assert 'slow-done' in events() and final[1]
   origin=next(int(t) for name,t,_,_ in log() if name=='slow')
   stamps=[[name,int(t)-origin,p,pp] for name,t,p,pp in log() if name in ['slow','slow-done'] or name.endswith(('22','23','0'))]
   end=next(t for name,t,_,_ in stamps if name=='slow-done')
   db=sqlite3.connect('file:'+str(r/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
   runs=[]
   for rev,st,en,files in db.execute('select revision,started_at,ended_at,test_files from runs where revision>0 order by started_at,rowid'):
    ids=list(map(int,re.findall(r't(\d\d)\.test\.mjs',files)))
    if not ids: print('FORMAT',str(files)[:250])
    runs.append([rev,st-origin,en-origin,ids])
   db.close()
   a,m=res[:2];
   if not (a[4]==m[4]==fail and a[1] and m[5][0]==a[5][0]): print('WRONG',label,a,m)
   row=dict(kind=kind,round=round_no,side=side,fail=fail,before=[a[3],m[3]],both=a[3] and m[3],start=launched-origin,end=end,answer=[x[2]-origin for x in res],stamps=stamps,runs=runs,selected=m[5][1])
   print('ROUND',json.dumps(row,separators=(',',':')),flush=True);return row
 finally:cli('stop')
errors=0
for kind in sys.argv[1:]:
 totals={'delta':[],'base':[],'retry':[]}
 for n in range(1,13):
  import itertools
  for side in list(itertools.permutations(totals))[(n-1)%6]:
   try:totals[side].append(one(side,kind,int(n%4 in (0,1)),n))
   except Exception:traceback.print_exc();errors+=1
 for side,rows in totals.items():print('EARLY',kind,side,len(rows),sum(x['both'] for x in rows),[sum(x['before'][i] for x in rows) for i in range(2)])
raise SystemExit(errors)
