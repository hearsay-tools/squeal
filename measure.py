import json,os,subprocess as sp,sys,time,shutil,contextlib,sqlite3
from pathlib import Path
side=sys.argv[1]; root=Path(os.environ['RUNNER_TEMP']); d=Path(os.environ['TMPDIR']); t=d/'project'; log=root/'out'/f'{side}.log'; exe=root/side
exe.with_suffix(".log").symlink_to(log)
h=d/'home'; h.mkdir(); x=d/'xdg'; x.mkdir(mode=0o700)
env=dict(HOME=str(h),PATH=os.environ['PATH'],TMPDIR=str(d),XDG_RUNTIME_DIR=str(x),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'),REVIEW_TRACE=str(log))
def sq(*args):
 p=sp.run([exe,*args],cwd=t,env=env,capture_output=True,text=True,timeout=60); print(args,p.returncode,(p.stdout+p.stderr)[-500:])
def git(*args):sp.run(['git','-c','user.name=probe','-c','user.email=probe@example.org',*args],cwd=t,env=env,check=True)
def wait(pred,sec=150):
 end=time.monotonic()+sec
 while not pred():
  if time.monotonic()>end: raise ValueError('timeout')
  time.sleep(.15)
def cpu():
 processes={}; selected=set()
 for p in Path('/proc').glob('[0-9]*'):
  with contextlib.suppress(OSError,ValueError):
   f=(p/'stat').read_text().rsplit(')',1)[1].split(); pid=p.name
   processes[pid]=(f[1],sum(map(int,f[11:15])),int(f[21]))
   if os.readlink(p/'exe')==str(exe):selected.add(pid)
 assert selected, 'daemon not found'
 while True:
  plus={k for k,v in processes.items() if v[0] in selected}-selected
  if not plus: break
  selected.update(plus)
 return [sum(processes[k][1] for k in selected)/os.sysconf('SC_CLK_TCK'),sum(processes[k][2] for k in selected)/256]
source=t/'src/runners/vitest/index.ts'; own=source.with_name('index.test.ts'); y=t/'test/before.mjs'; slow=t/'test/zzreview.test.ts'
y.write_text('export default 1;'); own.write_text("import {it} from 'vitest';import './index.js';it('own',()=>{});\n")
for i in range(7): (t/f'test/aa{i}.test.ts').write_text("import './before.mjs';import {it} from 'vitest';it('a',()=>{});")
slow.write_text("""import './before.mjs';import {it} from 'vitest';import {writeFileSync} from 'node:fs';it('held',async()=>{writeFileSync('../entered','1');await new Promise(r=>setTimeout(r,1800));throw Error('real failure');});""")
git('add','test','src');git('commit','-qm','fixture')
state=t/'.git/squeal'; sq('start')
try:
 wait(lambda:log.exists() and 'list false' in log.read_text(),240)
 time.sleep(2)
 with sqlite3.connect(f'file:{state}/store.sqlite?mode=ro',uri=True) as db:n=db.execute('select count(*) from test_file_keys').fetchone()[0]
 print('files',n);assert n>=1500
 y.write_text('export default 2;'); wait(lambda:(d/'entered').exists(),90)
 c0=cpu();start=time.monotonic(); edits=[]; mem=[]
 for i in range(30):
  time.sleep(max(0,start+i*10-time.monotonic()));p=[source,own][i%2]
  with p.open('a') as f:f.write(f'// edit {i}\n')
  edits.append(time.time());mem.append(cpu()[1]);print(side,i,edits[-1],len(log.read_text().splitlines()))
 time.sleep(max(0,start+300-time.monotonic()));c1=cpu();time.sleep(50);c2=cpu()
 result=dict(n=n,edits=edits,cpu=c1[0]-c0[0],tail=c2[0]-c1[0],mem=mem)
 print(result);(root/'out'/f'{side}.json').write_text(json.dumps(result))
finally:
 sq('status');sq('stop');print(log.read_text()[-1500:] if log.exists() else 'no trace')
 for f in (state/'logs').glob('*.log'):print(f.name,f.read_text(errors='replace')[-350:])
