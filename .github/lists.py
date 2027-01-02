import json,os,sqlite3,sys,time,traceback,subprocess as sp,threading,uuid,contextlib,tempfile,signal,shutil
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); mono=time.monotonic
sleep=time.sleep
N=12

def one(side,kind,phase,role,aba):
 h=P(tempfile.mkdtemp(dir=T));r=h/'r';r.mkdir();(h/'tmp').mkdir(); peer=h/'other'; binary=T/'bins'/side
 dist=P.cwd()/'plugins/claude-code/dist'; env=dict(PATH=str(h)+':'+os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(dist))
 label=':'.join(map(str,[kind,phase,role,aba,side])); print('START',label,flush=True)
 def git(*args):sp.run(['/usr/bin/git','-c','user.name=x','-c','user.email=x@example.org',*args],env=env,cwd=r,check=True)
 def write(f,text,root=r):
  p=root/f;p.parent.mkdir(parents=True,exist_ok=True); new=h/('new'+p.name);new.write_text(text);new.replace(p)
 def cli(*args,root=r,data=None):
  start=mono(); p=sp.run([binary,*args],text=True,input=data,env=env,cwd=root,capture_output=True,timeout=42)
  return p.returncode,p.stdout,p.stderr,round(mono()-start,3)
 def rows(sql,args=()):
  with contextlib.closing(sqlite3.connect(f'file:{r}/.git/squeal/store.sqlite?mode=ro',uri=True)) as db:return db.execute(sql,args).fetchall()
 def until(f,sec=16):
  end=mono()+sec
  while not f():
   if mono()>end:raise Exception('timeout',label,cli('status')[1][:700],events()[-10:],(h/'gitlog').read_text()[-360:] if (h/'gitlog').exists() else '')
   sleep(.004)
 def wait(args,root=r,ms='18000'):
  c,o,e,d=cli('status','--wait',ms,'--json',*args,root=root)
  try:
   v=json.loads(o); sel=v['selection']; files={(f.get('testFile') or f)['path']:f.get('verdict') if f['state']=='current' else f['state'] for f in sel['testFiles']};assert sel==v['wait']
  except Exception:print('invalid',label,c,o[-1100:],e);raise
  obs=[c,sel['result'],files,d,sel.get('reason'),sel.get('complete'),v.get('revision')];return obs
 def hook(name):
  data=dict(session_id=session,cwd=str(r),permission_mode='default',hook_event_name=name)
  if name=='SessionStart':data['source']='startup'
  if name=='Stop':data['stop_hook_active']=False
  c,o,e,d=cli('hook','claude-code','stop' if name=='Stop' else 'session-start',data=json.dumps(data));print('HOOK',label,name,c,d,(o+e).strip()[:440]);return c,d
 def events():return [ln.split() for ln in (h/'events').read_text().splitlines() if ln]
 def path(i):return f't/t{i}.test.mjs'
 def shared(v,root=r):write('shared.mjs',f'export default {v};',root)
 def cfg(bad=-1):write('vitest.config.mjs','export default {define:{__BAD__:'+str(bad)+'},test:{cache:false,include:["t/*.test.mjs"],maxWorkers:3,testTimeout:25000}};')
 def module(n):return ('out/' if kind=='ignored' else '')+f'{kind}{n}.mjs'
 def move(i,bad):
  if kind=='policy':
   if bad:setup['runner']['timeoutMs']=22000+int(i)
   else:setup['runner'].pop('timeoutMs')
   write('squeal.config.json',json.dumps(setup))
  elif kind=='config':cfg(int(i) if bad else -1)
  elif kind=='listed':
   if bad:write('out/'+i+'/bad','marker')
   else:(r/'out'/i/'bad').replace(h/('gone'+i))
  else:write(module(i),'export default '+str(int(bad))+';')
 def allpass(n):return {path(i):'pass' for i in range(n)}
 session=str(uuid.uuid4());vit=kind in ['config','listed']; timecase=kind=='time' or (kind=='config' and phase=='during');
 (h/'events').touch();(r/'node_modules').mkdir();write('.gitignore','node_modules/\nout/\n');write('package.json','{"name":"example","type":"module"}')
 if not timecase:
  wrapper='''#!/bin/sh
D=${0%/*}
case " $* " in *" status "*)
 echo "$(date +%s%3N) $*" >> "$D/gitlog"
 if test -f "$D/armed" && mkdir "$D/inside" 2>/dev/null; then
   for i in $(seq 1 250); do test -f "$D/continue" && break; sleep .01; done
 fi
 if test -f "$D/slow"; then sleep .055; fi;;
esac
exec /usr/bin/git "$@"
'''
  (h/'git').write_text(wrapper);(h/'git').chmod(0o755)
 if vit:(r/'node_modules/vitest').symlink_to(P.cwd()/'node_modules/vitest');cfg()
 setup={'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'tierSize':3},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True}}
 if phase=='limit':setup['runner']['timeoutMs']=2400
 if not vit:setup['nodeTest']=[{'name':'app','include':['t/*.test.mjs']}]
 write('squeal.config.json',json.dumps(setup));shared(1)
 for i in range(N):
  write(module(i),'export default 0;'); src=module(i)
  if kind=='helper':write(f'facade{i}.mjs',f'export {{default}} from "./{src}";');src=f'facade{i}.mjs'
  (r/'out'/str(i)).mkdir(parents=True)
  body="import {test} from 'vitest';" if vit else "import test from 'node:test';"
  body+=f"import v from '../shared.mjs';import x from '../{src}';import fs from 'node:fs';const i={i};"
  bad="JSON.parse(fs.readFileSync('squeal.config.json','utf8')).runner.timeoutMs===22000+i" if kind=='policy' else '__BAD__===i' if kind=='config' else "fs.readdirSync('out/'+i).includes('bad')" if kind=='listed' else 'x!==0'
  body+="""
  test('result'+i,async()=>{
    const log=s=>fs.appendFileSync('../events',s+' '+v+' '+i+' '+Date.now()+' '+process.pid+'\\n');
    const until=async f=>{for(let n=0;n<4000&&!f();n++)await new Promise(r=>setTimeout(r,5))};
    log('start');
    if(v===2){
      const starts=fs.readFileSync('../events','utf8').split('\\n').filter(l=>l.startsWith('start 2 '));
      if(starts.findIndex(l=>l.split(' ')[2]===String(i))>=COUNT-2)await until(()=>fs.existsSync('../read'+i)||fs.existsSync('../go'));
    }
    let bad=BAD;
    log(bad?'red':'green');
    if(v===2 && fs.existsSync('../read'+i))await until(()=>fs.existsSync('../free'+i)||fs.existsSync('../go'));
    if(v===2 && fs.existsSync('../fail'+i))bad=true;
    log(bad?'fail':'pass');if(bad)throw Error('RED'+i);
  });
  """.replace('BAD',bad).replace('COUNT',str(N));write(path(i),body)
 if timecase and role=='large':
  for n in range(46000):
   f=r/'src'/str(n//100)/f'm{n}.txt';f.parent.mkdir(exist_ok=True,parents=True);f.write_text('data')
 git('init','-qb','main');git('add','.');git('commit','-qm','seed')
 if phase=='peer':git('worktree','add','-q','--detach',peer);(peer/'node_modules').mkdir();(peer/'out').mkdir()
 def pending():return dict(rows('select path,pending from test_file_keys where revision>0 and pending is not null'))
 def recorded(i):return rows('select revision,outcome from results r join checks c on r.check_id=c.id where c.kind=\'test\' and c.test_path=? order by revision',(path(i),))
 def has(what,i):return any(s[:3]==[what,'2',i] for s in events())
 try:
  start=cli('start');assert start[0]==0,start
  seed=wait(['t']); assert seed[:3]==[0,'pass',allpass(N)],seed
  if phase=='hook':hook('SessionStart')
  if not timecase:(h/'slow').touch()
  shared(2)
  def starts():return list(dict.fromkeys(l[2] for l in events() if l[:2]==['start','2']))
  until(lambda:len(starts())>=N)
  a,b=starts()[-2:]; who=a if role=='A' else b
  until(lambda:len(pending()) in ([2,3] if vit else [2]),8)
  sleep(.04)
  for i in [a,b]:(h/('read'+i)).touch()
  until(lambda:all(has('green',i) for i in [a,b]))
  print('HELD',label,a,b,pending(),flush=True)
  want=allpass(N);extra=[];since=mono();hit=None
  def release(i):
   (h/('free'+i)).touch();until(lambda:has('pass',i) or has('fail',i),2)
  if phase=='during':pass
  elif phase=='look':
   (h/'armed').touch();release(a);release(b);until(lambda:(h/'inside').exists(),3)
  else:
   if phase=='fail':(h/('fail'+a)).touch()
   release(a);since=mono();sleep(.105 if phase in ('kill','stop') else .035 if not timecase else .012)
  if phase in ['during','between','look']:
   move(who,True)
   if aba:sleep(.013);move(who,False)
   else:want[path(who)]='fail'
   extra=[has('pass',a),has('pass',b),(h/'inside').exists(),recorded(who)]
   (h/'continue').touch()
  elif phase=='again':shared(3);sleep(.06);shared(4)
  elif phase=='removed':
   (r/path(b)).replace(h/'removed');del want[path(b)]
  elif phase=='drop':
   for i in [a,b]:write(path(i),"import test from 'node:test';test('gone',()=>{throw Error('DROPPED')})");want[path(i)]='fail'
  elif phase in ('visible','fail'):
   first=cli('status','--json'); initial=json.loads(first[1]).get('testFilesByPhase')
   until(lambda:len(recorded(a))>=2,9);hit=round(mono()-since,3);snap=cli('status','--json');extra=[recorded(a),initial,first[3],json.loads(snap[1]).get('testFilesByPhase'),snap[3]]
   if phase=='fail':want[path(a)]='fail'
  elif phase=='named':extra=wait([path(a)],ms='5500');hit=extra[3]
  elif phase=='hook':extra=hook('Stop');hit=extra[1]
  elif phase=='peer':
   shared(2,peer);extra=[cli('start',root=peer)[0],wait([path(a)],root=peer,ms='5500')];hit=round(mono()-since,3)
  elif phase in ('kill','stop'):
   extra=[recorded(a)]
   if phase=='stop':extra.append(cli('stop')[0])
   else:
    ids=[]
    for p in P('/proc').glob('[0-9]*/cmdline'):
     try:argv=p.read_bytes().split(b'\0')
     except OSError:continue
     if b'--serve-live-inherited' in argv and bytes(r/'.git') in argv:ids.append(int(p.parent.name))
    pid,=ids;os.kill(pid,signal.SIGKILL);sleep(.1)
   (h/'go').touch();extra.extend([recorded(a),cli('start')[0]])
  elif phase=='limit':
   sleep(3); extra=[recorded(a),recorded(b),cli('status')[1][:500]]
  elif phase=='runner':
   pid=int(next(l[4] for l in events() if l[:3]==['start','2',b]));os.kill(pid,signal.SIGKILL);sleep(.15);extra=[recorded(a)]
  else:raise ValueError(phase)
  (h/'go').touch()
  got=wait(['t']);ok=got[2]==want and got[0]==int('fail' in want.values()) and got[5]
  print('RESULT',label,'ok',ok,'response',hit,'extra',extra,'A',recorded(a),'B',recorded(b),'events',[l[:3] for l in events() if l[2] in [a,b] and l[0] in ('pass','fail')],'got',got if not ok else [got[0],got[3],got[6]],flush=True)
  return ok,hit,got[3]
 finally:
  (h/'go').touch();(h/'continue').touch()
  if phase=='peer':cli('stop',root=peer)
  cli('stop')

cases=[(k,ph,who,aba) for k in ('source','helper','config','listed') for ph in ('during','between','look') for who in ('A','B') for aba in [0,1]]
cases+=[('source',ph,'A',0) for ph in ('again','removed','drop','kill','stop','runner')]
cases+=[('time',ph,'small',0) for ph in ('visible','fail','named','hook','peer')]
cases+=[('time',ph,'large',0) for ph in ('visible','fail','named')]
cases+=[('source','limit','A',0)]
cases+=[('policy',ph,who,aba) for ph in ('during','between','look') for who in ('A','B') for aba in [0,1]]
cases+=[('time','visible','large',0),('time','visible','large',0),('time','visible','large',0)]
cases+=[('ignored',ph,who,aba) for ph in ('during','between','look') for who in ('A','B') for aba in [0,1]]
errors=0
for idx in map(int,sys.argv[1:]):
 case=cases[idx];res={}
 if errors>=8 and idx<48:
  print('SKIP',idx,'too many errors');continue
 for side in (['base','head'] if idx%2 else ['head','base']):
  try:res[side]=one(side,*case)
  except Exception:traceback.print_exc();errors+=1
 if len(res)==2:
  x,y=res['base'],res['head'];print('PAIR',idx,case,'ok',x[0],y[0],'diff',None if not x[1] or not y[1] else round(y[1]-x[1],3),'finalwait',round(y[2]-x[2],3),flush=True);errors+=int(not y[0])
raise SystemExit(errors)
