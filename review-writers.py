import os,sys,time,json,subprocess as sp,sqlite3,ctypes,resource,traceback
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
ROOT=Path.cwd(); TMP=Path(os.environ['TMPDIR']); HOST=ROOT/'plugins/claude-code/dist/cli/squeal.mjs'; VITEST=ROOT/'node_modules/vitest/vitest.mjs'
now=time.monotonic

def make(name,files,config):
 p=TMP/name; p.mkdir(); r=p/'r'; r.mkdir(); (p/'h').mkdir(); (p/'t').mkdir()
 env=dict(HOME=str(p/'h'),XDG_RUNTIME_DIR=str(p/'h'),TMPDIR=str(p/'t'),PATH=os.environ['PATH'],SQUEAL_RUNNER_HOST=str(HOST),GIT_NO_REPLACE_OBJECTS='1')
 settings={'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'tierSize':2},'baseline':{'onStart':'lookup-only'}} | config
 files.update({'package.json':'{"type":"module","devDependencies":{"vitest":"5.0.3"}}','squeal.config.json':json.dumps(settings),'vitest.config.mjs':"export default {test:{cache:false,include:['*.test.mjs'],testTimeout:60000,maxWorkers:2}};",'.gitignore':'node_modules\n'})
 for i in range(1010):files['pad%d.test.mjs'%i]="import {it} from 'vitest';it('pad',()=>{});"
 for f,s in files.items():(r/f).write_text(s)
 for args in [['init','-qb','main'],['add','-A'],['-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','initial']]:sp.run(['git',*args],cwd=r,env=env,check=True)
 (r/'node_modules').mkdir(); (r/'node_modules/vitest').symlink_to(ROOT/'node_modules/vitest')
 return p,r,env

def wait_list(r,expected=1011):
 end=now()+90
 while now()<end:
  try:
   db=sqlite3.connect('file:'+str(r/'.git/squeal/store.sqlite')+'?mode=ro',uri=True); n=db.execute('select count(key) from test_file_keys').fetchone()[0]; db.close()
   if n>=expected:return n
  except sqlite3.Error:pass
  time.sleep(.25)
 raise ValueError('no listing')

def cell(side,kind,d):
 assert ctypes.CDLL(None).prctl(36,1,0,0,0)==0
 name=side+kind+str(d); tests={}; inputs={}
 def test(f,reads='',writes='',slow=True):
  if reads:inputs[f+'.test.mjs']=[x+'.txt' for x in reads]
  code="import {it,expect} from 'vitest';import n from './common.mjs';import {appendFileSync as log,readFileSync as read,writeFileSync as put} from 'node:fs';it('ok',async()=>{log('../starts',Date.now()+' "+f+" '+n+'\\n');"
  for x in reads:code+=f"read('{x}.txt');"
  if slow:code+="await new Promise(r=>setTimeout(r,1500));"
  for x in writes:code+=f"put('{x}.txt',String(Date.now()));"
  if slow:code+="await new Promise(r=>setTimeout(r,5000));"
  tests[f+'.test.mjs']=code+"expect(n).toBeGreaterThanOrEqual(0)})"
 test('common',slow=False);test('a',slow=False)
 if kind in ('s','b'):test('self','s','s')
 if kind in ('x','b'):test('writer','','x');test('reader','x')
 names=list(tests);p,r,env=make(name,tests|{'common.mjs':'export default 0','s.txt':'0','x.txt':'0'},{'inputs':inputs})
 def sq(*args):return sp.run([TMP/side,*args],cwd=r,env=env,text=True,capture_output=True,timeout=100)
 ts=[]
 try:
  a=sq('start');print('START',name,a.returncode,a.stdout[:160],a.stderr[:160],flush=True);wait_list(r);time.sleep(1)
  t=now();print('READY',name,flush=True)
  for i in range(10):
   time.sleep(max(0,t+i*d-now()));(p/'next').write_text('export default '+str(i+1));ts.append(time.time());(p/'next').replace(r/'common.mjs')
  time.sleep(300);ts.append(time.time())
  q=sq('status',*names);print('STATUS',name,q.returncode,q.stdout[:1000],q.stderr[:400],flush=True)
 except Exception:
  traceback.print_exc();print('FAILED',name,sq('status','--full').stdout[:1300],flush=True);raise
 finally:
  z=sq('stop');print('STOP',name,z.returncode,flush=True)
 until=now()+5
 while now()<until:
  try:
   if not os.waitpid(-1,os.WNOHANG)[0]:time.sleep(.1)
  except ChildProcessError:break
 usage=resource.getrusage(resource.RUSAGE_CHILDREN);cpu=usage.ru_utime+usage.ru_stime
 marks=ts[:10]+[ts[9]+60*i for i in range(1,5)]+[ts[-1]]
 rows=[s.split() for s in (p/'starts').read_text().splitlines()];res={}
 for f in names:
  f=f.split('.')[0];starts=[float(ms)/1000 for ms,who,v in rows if who==f];res[f]=[sum(l<=ms<h for ms in starts) for l,h in zip(marks,marks[1:])]
 print('COUNTS',name,round(cpu,2),json.dumps(res),flush=True)
 a=sp.run(['node',VITEST,'run',*names],env=env,cwd=r,text=True,capture_output=True,timeout=90);print('JUDGE',name,a.returncode,(a.stdout+a.stderr)[-600:],flush=True)
 if a.returncode:raise ValueError(name)

def run(i,kind,d):
 time.sleep(i*3)
 for side in ['base','head']:
  a=sp.run([sys.executable,__file__,side,kind,str(d)])
  if a.returncode:return False
 return True
if __name__=='__main__':
 if len(sys.argv)>1:cell(*sys.argv[1:3],int(sys.argv[3]))
 else:
  with ThreadPoolExecutor(9) as ex:
   futures=[ex.submit(run,j*3+i,k,d) for j,d in enumerate([45,15,5]) for i,k in enumerate('sxb')];assert all([f.result() for f in futures])
