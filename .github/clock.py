import json,os,sys,time,tempfile,traceback,subprocess as sp,threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); mono=time.monotonic
sleep=time.sleep
N=24
A='t/t22.test.mjs';B='t/t23.test.mjs';M='small.mjs';L='shared.mjs';Z='t/t00.test.mjs'
def path(i):return f't/t{i:02d}.test.mjs'
def one(side,kind,fail):
 h=P(tempfile.mkdtemp(dir=T));r=h/'r';r.mkdir();(h/'tmp').mkdir(); binary=T/'bins'/side
 dist=P.cwd()/('prev' if side=='base' else '.')/'plugins/claude-code/dist'; env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
 label=':'.join(map(str,[kind,fail,side])); print('START',label,flush=True)
 def git(*args):sp.run(['git','-c','user.name=x','-c','user.email=x@example.org',*args],env=env,cwd=r,check=True)
 def write(f,text):
  p=r/f;p.parent.mkdir(parents=True,exist_ok=True); new=h/('new'+p.name);new.write_text(text);new.replace(p)
 def cli(*args):
  start=mono(); p=sp.run([binary,*args],text=True,env=env,cwd=r,capture_output=True,timeout=37)
  return p.returncode,p.stdout,p.stderr,round(mono()-start,3)
 def until(f,sec=15):
  end=mono()+sec
  while not f():
   if mono()>end:raise Exception('timeout',label,cli('status')[1][:600],events())
   sleep(.005)
 def events():return (h/'events').read_text().splitlines()
 def wait(arg,stage,bar=None):
  if bar:bar.wait(timeout=4)
  c,o,e,d=cli('status','--wait','24000','--json',*([arg] if arg else [])); ev=events();v=json.loads(o);w=v['wait'];ok=True
  if arg:
   assert w==v['selection']
   files={(f.get('testFile') or f)['path']:f.get('verdict') if f['state']=='current' else f['state'] for f in w['testFiles']}
   expected=[A] if arg==M and kind=='drop' and stage!='seed' else [A,B] if arg==M else list(map(path,range(N))) if arg in ['t',L] else [arg]
   if kind=='fresh':expected=[A]
   want={i:'fail' if (stage!='seed' and i==A and fail) else 'pass' for i in expected};code=int('fail' in want.values());ok=c==code and files==want and w['complete'] and w['result']==['pass','fail'][code]
   info=[w['result'],len(files),[p for p,x in files.items() if x!='pass'],w.get('reason')]
   if not ok: print('DISAGREE',label,arg,want,files,c,e[:200])
  else:
   info=[w.get('outcome'),w.get('edit'),w.get('transitions'),v.get('testFileCounts')];ok=c==0 and (w['outcome']=='news' if fail else w['outcome']=='quiet' and 'slow-done' in ev)
  print('ANSWER',label,stage,arg or '-',c,d,info,'rev',v.get('revision'),'slowDone', 'slow-done' in ev,'ok',ok,flush=True)
  return d,ok
 (h/'events').touch();(r/'node_modules').mkdir();write('.gitignore','node_modules/\n');write('package.json','{"name":"example","type":"module"}')
 setup={'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'tierSize':3},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True}}
 def body(i,read=True,bad=False):
  pre="import test from 'node:test';import fs from 'node:fs';import v from '../shared.mjs';"+("import small from '../small.mjs';" if i>=22 and read else "const small=0;")
  return pre+"const i="+str(i)+";"+'''
  test('result'+i, async()=>{
    const log=s=>fs.appendFileSync('../events',s+'\\n');
    if(v===2){
      log('start'+i);
      if(i<22&&!fs.existsSync('../slow')){let first=false;try{fs.writeFileSync('../slow','1',{flag:'wx'});first=true}catch{} if(first){log('slow');await new Promise(r=>setTimeout(r,10000));log('slow-done')}}
      if(i===23 && small===1)await new Promise(r=>setTimeout(r,360));
      if(i===22){await new Promise(r=>setTimeout(r,330));if(BAD && small===1){log('red22');throw Error('RED22')}}
      log('pass'+i);
    }
  });'''.replace('BAD',str(bad).lower())
 write(M,'export default 1;');write(L,'export default 1;')
 if kind=='fresh':
  (r/'node_modules/vitest').symlink_to(P.cwd()/'node_modules/vitest')
  write('vitest.config.mjs',"""import fs from 'node:fs';
fs.appendFileSync('../events','config\\n');
export default {plugins:[{name:'first-load',async configResolved(){
 fs.appendFileSync('../events','listing\\n');
 for(let j=0;j<800&&!fs.existsSync('../release');j++)await new Promise(r=>setTimeout(r,8));
}}],test:{include:['t/*.test.mjs'],cache:false,maxWorkers:1}};""")
  write(A,"import {test} from 'vitest';import x from '../small.mjs';import fs from 'node:fs';test('read',()=>{fs.appendFileSync('../events','saw'+x+'\\n');if(x===3)throw Error('RED')});")
 else:
  setup['nodeTest']=[{'name':'app','include':['t/*.test.mjs']}]
  for i in range(N):write(path(i),body(i,bad=bool(fail) and kind!='back'))
 write('squeal.config.json',json.dumps(setup));git('init','-qb','main');git('add','.');git('commit','-qm','seed')
 try:
  with ThreadPoolExecutor(7) as pool:
   running=pool.submit(cli,'start')
   if kind=='fresh':
    until(lambda:'listing' in events()); nxt='export default '+('3' if fail else '2')+';'; write(M,nxt);sleep(.118);write(M,nxt);sleep(.083);print('BARRIER',label,events());(h/'release').touch()
    assert running.result()[0]==0
    res=[wait(arg,'fresh') for arg in [M,A,'t']];print('SEEN',label,events()[-12:]);assert ('saw3' if fail else 'saw2') in events();return res
   assert running.result()[0]==0
   assert wait('t','seed')[1]
   write(L,'export default 2;')
   if kind=='drop':
    until(lambda:'start23' in events() and 'slow' in events()); print('ATDROP',label,events());write(B,body(23,False))
   if kind=='back':
    until(lambda:'slow' in events());(r/A).replace(h/'gone'); until(lambda:len(json.loads(cli('status','--json',M)[1])['selection']['testFiles'])==1,5)
    write(A,body(22,bad=bool(fail))+'\n// recreated')
   args={'name':[A],'source':[M],'quiet':[''],'whole':[L],'drop':[A,M,B,L,''],'back':[A,M,B,L,''],'five':[A,M,B,L,'']}[kind]
   print('ATWAIT',label,events(),flush=True);b=threading.Barrier(len(args)); before=mono(); jobs=[pool.submit(wait,arg,'race',b) for arg in args];res=[j.result() for j in jobs]
   final=wait('t','final');
   if kind=='drop':wait(M,'settled')
   print('END',label,'starts',len(set(s for s in events() if s.startswith('start'))),'elapsed',round(mono()-before,3),events());assert 'slow-done' in events() and final[1];return res
 finally:
  (h/'release').touch();cli('stop')
errors=0
for kind in sys.argv[1:]:
 for fail in ([0,1] if kind!='name' else [0,0]):
  sides=['delta','head','base'] if kind!='fresh' else ['delta','base']; res={}
  if fail:sides.reverse()
  for side in sides:
   try:res[side]=one(side,kind,fail)
   except Exception:traceback.print_exc();errors+=1
  for side in ['head','base']:
   if 'delta' in res and side in res:
    old,new=res[side],res['delta']; diffs=[round(y[0]-x[0],3) for x,y in zip(old,new)]; print('PAIR',kind,fail,side,'old',[x[0] for x in old],'delta',[x[0] for x in new],'diffs',diffs,'last',round(max(new)[0]-max(old)[0],3),'ok',all(x[1] for x in old),all(x[1] for x in new),flush=True)
  errors+=sum(not x[1] for x in res.get('delta',[]))
raise SystemExit(errors)
