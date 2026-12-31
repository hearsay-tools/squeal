import concurrent.futures as cf, contextlib, sqlite3, os, time, subprocess as sp, tempfile, json, traceback, threading
from pathlib import Path
work=Path.cwd(); kit=Path(os.environ['RUNNER_TEMP']); lock=threading.Lock()
def say(*args):
 with lock: print(*args,flush=True)
js="""import fs from 'node:fs'; import {it,expect} from 'vitest';
it('tree',{timeout:30000}, async()=>{
const hold=async n=>{if(fs.existsSync('../'+n)){fs.writeFileSync('../'+n+'ready','');while(fs.existsSync('../'+n)) await new Promise(r=>setTimeout(r,5))}};
await hold('pre');
let bad=false;try{
READ
}catch(e){if(e.code!=='EACCES' && e.code!=='ENOENT')throw e;bad=true;}
fs.appendFileSync('../count',bad?'B':'G');await hold('post');expect(bad).toBe(WANT);});"""
flat="for(let d of ['src','src/a','src/a/deep','src/cache','src/cache/deep','src/empty'])fs.readdirSync(d);"
rec="bad=fs.readdirSync('src',{recursive:true}).some(n=>n.split('/').includes('bad')||n.endsWith('bad.out'));"
q="""SELECT c.kind,k.pending,substr(k.key,1,7),s.validity,s.outcome,r.outcome FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.project=c.project AND k.path=c.test_path LEFT JOIN results r ON r.check_id=c.id AND r.key=k.key WHERE c.test_path='a.test.mjs'"""
def run(side,case):
 with tempfile.TemporaryDirectory() as name:
  p=Path(name); root=p/'r'; src=root/'src'; test=root/'a.test.mjs'; count=p/'count'; stable=case.startswith('stable'); mount=None
  for d in ['home','tmp','r/node_modules','r/src/a/deep','other']:(p/d).mkdir(parents=True)
  env=dict(HOME=str(p/'home'),TMPDIR=str(p/'tmp'),XDG_RUNTIME_DIR=str(p/'home'),PATH=os.environ['PATH'],SQUEAL_RUNNER_HOST=str(work/'plugins/claude-code/dist/cli/squeal.mjs'))
  (root/'node_modules/vitest').symlink_to((work/'node_modules/vitest').resolve())
  (root/'package.json').write_text('{"type":"module"}')
  (root/'vitest.config.mjs').write_text("export default {test:{cache:false,include:['a.test.mjs']}};")
  cfg={'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False}}
  if case.startswith('pattern'):cfg['inputs']=['src/**','!src/cache/**']
  (root/'squeal.config.json').write_text(json.dumps(cfg))
  (src/'a/deep/item').write_text('x'); (p/'other/bad').write_text('x')
  if not stable:
   (src/'cache/deep').mkdir(parents=True);(src/'cache/deep/item.out').touch();(src/'empty').mkdir()
  def launch(args):return sp.Popen(args,cwd=root,env=env,stdout=sp.PIPE,stderr=sp.STDOUT,text=True)
  def finish(proc):
   text=proc.communicate(timeout=42)[0];return proc.returncode,text[-500:]
  def do(*args):
   rc,msg=finish(launch(args));assert rc==0,(args,rc,msg)
  def rows(sql):
   with contextlib.closing(sqlite3.connect(root/'.git/squeal/store.sqlite')) as db:return db.execute(sql).fetchall()
  def marks():return rows("SELECT key,value FROM meta WHERE key GLOB 'observed.*' OR key GLOB 'dev.inventory.recursive.*'")
  def read():return count.read_text() if count.exists() else ''
  def gate(g,proc):
   until=time.monotonic()+14
   while not (p/(g+'ready')).exists():
    if proc.poll()!=None or time.monotonic()>until: raise Exception((g,read(),finish(proc),marks()))
    time.sleep(.01)
  def bind(d):
   nonlocal mount
   do('sudo','mount','--bind',p/'other',d);mount=d
  def unbind():
   nonlocal mount
   do('sudo','umount',mount);mount=None
  cmd=kit/'stable/plugins/claude-code/bin/squeal' if stable else kit/side/'squeal'
  def cli(*args):return finish(launch([cmd,*args]))
  control=case in ('gain','stable','both-gain','marked')
  both="fs.readdirSync('src');fs.readdirSync('src/a',{recursive:true});" if 'both' in case else ''
  initial=rec if stable or case=='marked' else ("if(fs.existsSync('../flat')){"+flat+"}else{"+both+rec+"}")
  (p/'flat').touch()
  test.write_text(js.replace('READ',initial).replace('WANT','false'))
  do('git','init','-qb','main');(root/'.git/info/exclude').write_text('node_modules/\nsrc/cache/\n*.out\n');do('git','add','-A');do('git','-c','user.name=probe','-c','user.email=validity@example.com','commit','-qm','seed')
  try:
   do(cmd,'start');seed=cli('run','--all','--force','--wait','15000');st=cli('status','--wait','12000',test.name);cli('stop')
   if not read() or st[0]!=0:raise Exception(('seed',seed,st,read(),marks()))
   marker=marks()
   if case in ('gain','stable','stable-edit'):say('SEED',side,case,read(),marker,rows(q))
   assert any('recursive.' in k for k,v in marker)==(case=='marked'),marker
   (p/'flat').unlink()
   assert 'src/a/deep/' in str(marker),marker
   count.unlink();cmd=kit/side/'squeal'; must=case.startswith('transient') or case.endswith('-gone')
   both="fs.readdirSync('src');fs.readdirSync('src/a',{recursive:true});" if 'both' in case else ''
   if not control:test.write_text(js.replace('READ',both+rec).replace('WANT',str(must).lower())+'\n// after restart\n')
   deep=src/'a/deep'; cache=src/'cache/deep'; empty=src/'empty'; swap=src/'swap'
   if case=='link-gone':swap.symlink_to(p/'other')
   if case=='filelink-gone':(src/'bad').symlink_to('a/deep/item')
   if case=='mount-gone':bind(empty)
   if case=='denied-gone':cache.chmod(0)
   if case=='dir-gone':(deep/'bad').mkdir()
   if case=='replace-gone':(empty/'bad').touch()
   if case=='repo-gone':do('git','init','-q',empty);(empty/'bad').touch()
   if case=='ignored-gone':(cache/'bad.out').touch()
   if not control:
    do('git','add',test.name);do('git','-c','user.name=probe','-c','user.email=validity@example.com','commit','-qm','walk')
   for g in ('pre','post'):(p/g).touch()
   do(cmd,'start');proc=launch([cmd,'run','--all','--force','--wait','15000'] if control else [cmd,'status','--wait','15000',test.name]);gate('pre',proc)
   startkey=rows("SELECT substr(key,1,7) FROM test_file_keys WHERE path='a.test.mjs'")
   if case=='transient-bind':bind(empty)
   if case=='transient-deep':bind(deep)
   if case=='transient-cache':bind(cache)
   if case=='transient-dir':(deep/'bad').mkdir()
   if case=='transient-cache-dir':(cache/'bad').mkdir()
   if case=='transient-file':(deep/'bad').touch()
   if case=='transient-link':swap.symlink_to(p/'other')
   if case=='transient-denied':deep.chmod(0)
   (p/'pre').unlink();gate('post',proc)
   if case in ['stable-edit','new','both','pattern','transient-file']:(deep/'bad').touch() if case!='transient-file' else (deep/'bad').unlink()
   elif case=='empty':(empty/'bad').mkdir()
   elif case=='ignored':(cache/'bad.out').touch()
   elif case=='ignored-gone':(cache/'bad.out').unlink()
   elif case=='ignored-dir':(cache/'bad').mkdir()
   elif case in ['dir-gone','transient-dir']:(deep/'bad').rmdir()
   elif case=='transient-cache-dir':(cache/'bad').rmdir()
   elif case in ['transient-bind','transient-deep','transient-cache','mount-gone']:unbind()
   elif case=='mount':bind(empty)
   elif case=='denied-gone':cache.chmod(0o755)
   elif case=='transient-denied':deep.chmod(0o755)
   elif case=='denied':deep.chmod(0)
   elif case=='transient-link':swap.unlink()
   elif case=='link-gone':swap.unlink();swap.mkdir()
   elif case=='filelink-gone':(src/'bad').unlink()
   elif case=='link':empty.rmdir();empty.symlink_to(p/'other')
   elif case=='filelink':(src/'bad').symlink_to('a/deep/item')
   elif case=='dangling':(src/'bad').symlink_to('no-such')
   elif case=='repo':do('git','init','-q',empty);(empty/'bad').touch()
   elif case in ['replace-gone','repo-gone']:empty.rename(p/'old');empty.mkdir()
   elif case=='replace':empty.rename(p/'old');empty.mkdir();(empty/'bad').touch()
   elif not control:raise Exception(case)
   (p/'post').unlink();runout=finish(proc);status=cli('status',test.name);snapshot=rows(q);seen=read();cli('stop')
   oracle,detail=finish(launch(['node','node_modules/vitest/vitest.mjs','run',test.name]));assert oracle in [0,1] and len(read())==len(seen)+1,(read(),seen,detail)
   actual=read()[-1];assert (oracle==0)==(must==(actual=='B')),(detail,actual,must)
   verdict='WRONG' if status[0] in (0,1) and status[0]!=oracle else 'WITHHELD' if status[0] not in (0,1) else 'MATCH'
   say('ROW',side,case,seen,actual,runout[0],status[0],oracle,verdict,snapshot,'started',startkey)
   if verdict=='WRONG' or case in ['gain','stable']:say('DETAIL',side,case,runout,status,marks())
  finally:
   for g in ('pre','post'):(p/g).unlink(missing_ok=True)
   if mount:unbind()
   if (src/'cache/deep').exists():(src/'cache/deep').chmod(0o755)
   if (src/'a/deep').exists():(src/'a/deep').chmod(0o755)
   cli('stop')
cases='gain stable transient-bind stable-edit new empty ignored ignored-gone ignored-dir dir-gone replace-gone replace transient-dir transient-cache-dir transient-file transient-deep transient-cache mount mount-gone denied denied-gone transient-denied link link-gone filelink filelink-gone dangling transient-link repo repo-gone pattern both both-gain marked'.split()
def one(args):
 try:run(*args);return 0
 except Exception as e:say('ERROR',args,traceback.format_exc()[-1250:]);return 1
with cf.ThreadPoolExecutor(3) as pool:
 for group in [cases[:4],cases[4:]]:
  errors=sum(pool.map(one,[(side,case) for case in group for side in ['base','head']]))
  assert errors==0,errors
