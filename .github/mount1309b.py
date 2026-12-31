import concurrent.futures as cf, contextlib, sqlite3, os, time, subprocess as sp, tempfile, json, traceback, threading
from pathlib import Path
work=Path.cwd(); kit=Path(os.environ['RUNNER_TEMP']); lock=threading.Lock()
def say(*args):
 with lock: print(*args,flush=True)
# The test passes only if its recursive read of src has a name `bad`, once want.mjs says so.
js="""import fs from 'node:fs'; import {it,expect} from 'vitest'; import {want} from './want.mjs';
it('tree',{timeout:30000}, async()=>{
const hold=async n=>{if(fs.existsSync('../'+n)){fs.writeFileSync('../'+n+'ready','');while(fs.existsSync('../'+n)) await new Promise(r=>setTimeout(r,5))}};
await hold('pre');let bad=false;
if(fs.existsSync('../flat')){for(const d of ['src','src/a','src/a/deep','src/cache','src/cache/deep','src/empty'])fs.readdirSync(d);}
else bad=fs.readdirSync('src',{recursive:true}).some(n=>n.split('/').includes('bad'));
fs.appendFileSync('../count',bad?'B':'G');await hold('post');expect(bad).toBe(want);});
"""
q="""SELECT c.kind,substr(k.key,1,7),s.validity,s.outcome,r.outcome FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.project=c.project AND k.path=c.test_path LEFT JOIN results r ON r.check_id=c.id AND r.key=k.key WHERE c.test_path='a.test.mjs'"""
def run(side,case,n):
 with tempfile.TemporaryDirectory() as name:
  p=Path(name); root=p/'r'; src=root/'src'; test=root/'a.test.mjs'; want=root/'want.mjs'; count=p/'count'; mount=None
  for d in ['home','tmp','r/node_modules','r/src/a/deep','r/src/cache/deep','r/src/empty','other']:(p/d).mkdir(parents=True)
  env=dict(HOME=str(p/'home'),TMPDIR=str(p/'tmp'),XDG_RUNTIME_DIR=str(p/'home'),PATH=os.environ['PATH'],SQUEAL_RUNNER_HOST=str(work/'plugins/claude-code/dist/cli/squeal.mjs'))
  (root/'node_modules/vitest').symlink_to((work/'node_modules/vitest').resolve())
  (root/'package.json').write_text('{"type":"module"}')
  (root/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['a.test.mjs']}};")
  (root/'squeal.config.json').write_text(json.dumps({'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False}}))
  (src/'a/deep/item').write_text('x');(p/'other/bad').write_text('x');(src/'cache/deep/item.out').touch()
  test.write_text(js);want.write_text('export const want=false;\n')
  def launch(args):return sp.Popen(args,cwd=root,env=env,stdout=sp.PIPE,stderr=sp.STDOUT,text=True)
  def finish(proc):
   text=proc.communicate(timeout=45)[0];return proc.returncode,text[-600:]
  def do(*args):
   rc,msg=finish(launch(args));assert rc==0,(args,rc,msg)
  def rows(sql):
   with contextlib.closing(sqlite3.connect(root/'.git/squeal/store.sqlite')) as db:return db.execute(sql).fetchall()
  def marked():return bool(rows("SELECT 1 FROM meta WHERE key GLOB 'dev.inventory.recursive.*' AND value LIKE '%src/%'"))
  def read():return count.read_text() if count.exists() else ''
  def gate(g,proc):
   until=time.monotonic()+20
   while not (p/(g+'ready')).exists():
    if time.monotonic()>until: raise Exception(('gate',g,read(),rows(q)))
    time.sleep(.01)
  cmd=kit/side/'squeal'
  def cli(*args):return finish(launch([cmd,*args]))
  (root/'.git').mkdir() if False else do('git','init','-qb','main')
  (root/'.git/info/exclude').write_text('node_modules/\nsrc/cache/\n*.out\n');do('git','add','-A')
  do('git','-c','user.name=probe','-c','user.email=validity@example.com','commit','-qm','seed')
  unmarked=case.startswith('unmarked')
  try:
   if unmarked:(p/'flat').touch()
   do(cmd,'start');cli('run','--all','--force','--wait','15000');st=cli('status','--wait','15000',test.name)
   # The mark is written after the result.
   until=time.monotonic()+15
   while not unmarked and not marked() and time.monotonic()<until:time.sleep(.1)
   st=cli('status','--wait','15000',test.name)
   seeded=(read(),st[0],marked(),rows(q))
   assert st[0]==0 and marked()!=unmarked,seeded
   restart=unmarked or 'restart' in case
   if restart:
    cli('stop')
    if unmarked:(p/'flat').unlink()
   for g in ('pre','post'):(p/g).touch()
   count.unlink()
   (test if 'testedit' in case else want).write_text(js.replace('toBe(want)','toBe(true)') if 'testedit' in case else 'export const want=true;\n')
   if restart:do(cmd,'start')
   proc=launch([cmd,'status','--wait','30000',test.name]);gate('pre',proc)
   key=lambda:rows("SELECT substr(key,1,7) FROM test_file_keys WHERE path='a.test.mjs'")[0][0]
   k0=key();m0=marked();empty=src/'empty'
   if 'mount' in case:do('sudo','mount','--bind',p/'other',empty);mount=empty
   if 'file' in case:(empty/'bad').touch()
   (p/'pre').unlink();gate('post',proc)
   if mount:do('sudo','umount',mount);mount=None
   if 'file' in case:(empty/'bad').unlink()
   (p/'post').unlink();waited=finish(proc);status=cli('status',test.name);snap=rows(q);seen=read()
   time.sleep(5);later=cli('status',test.name);k1=key();cli('stop');seen2=read()
   oracle,detail=finish(launch(['node','node_modules/vitest/vitest.mjs','run',test.name]))
   assert oracle==1 and read()==seen2+'G',(oracle,read(),seen2,detail)
   word=lambda s:'WRONG' if s==0 else 'MATCH' if s==1 else 'WITHHELD'
   say('ROW',side,case,n,'seed',seeded[:3],'mark at launch',m0,'saw',seen,seen2,'exit',waited[0],status[0],later[0],'vitest',oracle,word(status[0]),'later',word(later[0]),'keys',k0,k1,snap)
   if n==1:say('DETAIL',side,case,status)
  finally:
   for g in ('pre','post'):(p/g).unlink(missing_ok=True)
   if mount:do('sudo','umount',mount)
   cli('stop')
def one(args):
 try:run(*args);return 0
 except Exception:say('ERROR',args,traceback.format_exc()[-1500:]);return 1
plan=[(c,n) for c in ['marked-mount','marked-mount-testedit','marked-restart-mount','unmarked-mount'] for n in (1,2,3)]+[(c,1) for c in ['marked-control','marked-file','unmarked-control','unmarked-file']]
with cf.ThreadPoolExecutor(3) as pool:
 errors=sum(pool.map(one,[(side,c,n) for c,n in plan for side in ('base','head')]))
say('ERRORS',errors)
raise SystemExit(errors!=0)
