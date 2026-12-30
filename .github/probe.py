import collections,contextlib,json,os,shutil,sqlite3,subprocess as sp,sys,tempfile,time,random
from pathlib import Path
side,case=sys.argv[1:]
B=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR'])); cli=B.parent/'bin/squeal'; H=B/'h'; H.mkdir(); R=B/'r'; R.mkdir(mode=0o700)
env=dict(HOME=str(H),PATH=os.environ['PATH'],TMPDIR=str(B),XDG_RUNTIME_DIR=str(R),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(Path('plugins/claude-code/dist/cli/squeal.mjs').resolve()),**{f'GIT_{a}_{b}':'x@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
start=time.monotonic()
def say(*args): print(side,case,round(time.monotonic()-start,2),*args,flush=True)
def call(t,*args,ok=True,text=None,timeout=140):
 p=sp.run(args,cwd=t,env=env,capture_output=True,text=True,input=text,timeout=timeout)
 if ok and p.returncode: raise RuntimeError((t.name,args,p.returncode,p.stdout[-800:],p.stderr[-800:]))
 return p.returncode,(p.stdout+p.stderr).strip()
def git(t,*args): return call(t,'git',*args)
def sql(q,*args):
 with contextlib.closing(sqlite3.connect(f'file:{db}?mode=ro',uri=True)) as c: return c.execute(q,args).fetchall()
def write(t,i): (t/'src.mjs').write_text(f'export const i = {i};\n')
def make(t,n,body,policy):
 t.mkdir(); (t/'.gitignore').write_text('node_modules/\n'); (t/'package.json').write_text('{"type":"module"}')
 (t/'squeal.config.json').write_text(json.dumps(dict(coverage=dict(enabled=False),lint=dict(enabled=False),**policy)))
 (t/'vitest.config.mjs').write_text("export default {test:{cache:false,maxWorkers:4,testTimeout:90000,include:['*.test.mjs']}};")
 write(t,0); (t/'via.mjs').write_text("export {i} from './src.mjs';")
 for j in range(n):
  (t/f'f{j:03}.test.mjs').write_text("""import {test,expect} from 'vitest';import {i} from './via.mjs'; import {appendFileSync,existsSync} from 'node:fs'; import {setTimeout as delay} from 'node:timers/promises';
test('evidence',async()=>{const [who,file]=import.meta.url.split('/').slice(-2); const last=file==='LAST'; if (last) await delay(350); if(i)appendFileSync('../starts',`${who} ${file} ${i} ${process.pid}\\n`);
BODY
expect(i).toBeGreaterThanOrEqual(0)})""".replace('BODY',body).replace('LAST',f'f{n-1:03}.test.mjs'))
 git(t,'init','-q','-b','main');git(t,'add','.');git(t,'commit','-qm','initial')
def modules(t):
 m=t/'node_modules';m.mkdir();(m/'vitest').symlink_to(Path('node_modules/vitest').resolve())
def setup(n,body='',policy={}):
 global trees,a,b,c,db,N,last
 N=n;last=f'f{N-1:03}.test.mjs';trees=[B/x for x in 'abc'];a,b,c=trees;db=a/'.git/squeal/store.sqlite'; make(a,n,body,policy)
 for t in (b,c):git(a,'worktree','add','-q','--detach',t)
 for t in trees:
  modules(t);say('start',t.name,call(t,cli,'start',ok=False)); rc,s=call(t,cli,'run','--all','--wait','110000',ok=False);say('warm',t.name,rc,s[-400:]);assert not rc
 say('warm states',states());assert all(len(curr(t))==n for t in trees)
def curr(t):return dict(sql("select k.path,k.key from test_file_keys k join worktrees w on w.id=k.worktree_id join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id and s.worktree_id=w.id where w.root=? and s.validity='current' and k.pending is null and k.key is not null",str(t)))
def states():return [(Path(w).name,p,v,o,n) for w,p,v,o,n in sql('select w.root,k.pending,s.validity,s.outcome,count(*) from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path left join known_states s on s.check_id=c.id and s.worktree_id=w.id group by 1,2,3,4')]
def wait(pred,sec=70):
 end=time.monotonic()+sec
 while not pred():
  if time.monotonic()>end: raise RuntimeError(('wait',states(),sql('select value from meta where key like "claim-wait:%"')))
  time.sleep(.1)
def starts():return [x.split() for x in (B/'starts').read_text().splitlines()] if (B/'starts').exists() else []
def runs():
 rows=sql('select w.root,r.revision,r.end_state,r.test_files from runs r join worktrees w on w.id=r.worktree_id where r.started_at>=? order by r.started_at',at)
 total=collections.Counter();freq=collections.Counter()
 for w,rev,e,fs in rows:
  files=[f['path'] for f in json.loads(fs)]; total[Path(w).name]+=len(files);freq.update(files);say('run',Path(w).name,rev,e,len(files),files[:2],last in files)
 say('distribution',total,sum(total.values()),len(freq),collections.Counter(freq.values()),'actual starts',len(starts()))
def count():
 global at
 setup(160);old=curr(a);time.sleep(1); at=time.time()*1000
 for t in trees:write(t,1)
 for t in trees:git(t,'commit','-qam','together')
 wait(lambda: all(len(k:=curr(t))==N and all(k[p]!=old[p] for p in k) for t in trees),160)
 time.sleep(1);say('end states',states());runs();assert curr(a)==curr(b)==curr(c)
def finish():
 for t in trees:
  if t.exists():say('stop',t.name,call(t,cli,'stop',ok=False)[0])
if case=='count':count();finish()
