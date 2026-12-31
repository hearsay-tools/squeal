import subprocess as sp, socketserver, sqlite3, os, json, shutil, time, threading, traceback, re, sys, itertools, collections, tempfile, signal, concurrent.futures
from pathlib import Path
T=Path(os.environ['TMPDIR']); src=Path.cwd(); bins=T/'bins'; out=T/'out'; out.mkdir(exist_ok=True)
node=Path(shutil.which('node')).parent
cases='still edit create delete rename glob deep ignored gitignore exclude setting index head link restore policy env'.split()
phases='during fence after drop-during drop-fence drop-after'.split()
# One TCP rendezvous for an entire shard, so no change of test bytes between runs.
active={}
class Server(socketserver.ThreadingTCPServer):
 allow_reuse_address=True
class Conn(socketserver.StreamRequestHandler):
 def handle(self):
  msg=json.loads(self.rfile.readline()); p=Path(msg['cwd']).relative_to(T).parts[0]
  ctx=active[p]; ctx['runs'].append([time.monotonic(),msg['ok'],'/there/' in msg['cwd'],msg['s']]); ctx['seen'].set()
  ctx['go'].wait(12)
  try: self.wfile.write(b'ok\n')
  except OSError: pass
server=Server(('127.0.0.1',0),Conn); threading.Thread(target=server.serve_forever, daemon=True).start()
port=server.server_address[1]
# WorktreeEngine::foresee executes at State::Fence, before the observation.
def offsets(binary):
 a={}
 for line in sp.check_output(['nm',binary],text=True).splitlines():
  if 'closure' in line or 'NC' in line or 'squeal' not in line: continue
  for word,name,owner in [('foresee','fence','WorktreeEngine'),('attach','attach','Watch'),('loss','loss','WorktreeEngine'),('known','known','Listing'),('complete','complete','WorktreeEngine'),('membership','membership','Listing')]:
   if owner in line and re.search(r'\d'+word+r'(?:E|17h|$|B)',line): a.setdefault(name,[]).append(line.split()[0])
 print('symbols',binary.name,a,flush=True)
 return ''.join(f'{v} {k}\n' for k,vl in a.items() for v in vl)
breaks={b:offsets(bins/b) for b in ['33b','e0a']}
limit=int(Path('/proc/sys/fs/inotify/max_queued_events').read_text())
print('limit',limit,flush=True)
def project(root,home,runner,remote,case,git):
 vt=runner=='vitest'
 def write(path,s):
  file=root/path; file.parent.mkdir(parents=True,exist_ok=True); file.write_text(s)
 git('init','-q','-b','main')
 cfg={'coverage':{'enabled':False},'lint':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'observe':{'runtimeInputs':True},'inputs':['data/**']}
 if not vt and case!='raw':cfg['inputs']+=['read/**','rows/**','tree/**','glob/**']
 if not vt: cfg['nodeTest']=[{'name':'app','include':['**/*.test.mjs']}]
 write('squeal.config.json',json.dumps(cfg)); write('package.json','{"type":"module","private":true}'); write('package-lock.json','{"lockfileVersion":3}')
 if not vt: (root/'node_modules').mkdir()
 if vt:
  write('vitest.config.mjs',"export default {define:{__VALUE__: '1'},test:{cache:false,include:['*.test.mjs']}};")
  for place in [root,home/'there']:
   (place/'node_modules').mkdir(parents=True); (place/'node_modules/vitest').symlink_to((src/'node_modules/vitest').resolve())
 write('.gitignore','node_modules/\n*.tmp\n*.hide\n')
 write('rows/a','old'); write('tree/t/base','old'); write('data/v','old'); write('glob/a.mjs','export default 1;'); write('read/live','old'); write('read/bad','bad')
 if case=='link': (root/'read/link').symlink_to('live')
 write('noiseA','')
 head="import {test} from 'vitest'; const names=Object.keys(import.meta.glob('./glob/**/*.mjs')); const env=__VALUE__;" if vt else "import {test} from 'node:test'; const names=fs.globSync('glob/**/*.mjs'); const env=1;"
 # Nodes missing after deletion are recorded as values, not uncaught errors.
 body='''
import fs from 'node:fs'; import net from 'node:net';
const read=p=>{try{return fs.readFileSync(p,'utf8')}catch{return '-'}};
test('probeX',async()=>{
const s=[read('read/live'),fs.readdirSync('rows').sort().join(','),fs.readdirSync('tree',{recursive:true}).sort().join(','),names.length,env,LINK];
const ok=s.join('|')==='old|a|t,t/base|1|1|old';
await new Promise((resolve,reject)=>{const c=net.connect(PORT,'127.0.0.1',()=>c.write(JSON.stringify({cwd:process.cwd(),ok,s})+'\\n'));c.on('error',reject);c.on('data',()=>{c.end();resolve()})});
if(!ok)throw Error('wrong sample '+s.join('|'));
});'''.replace('PORT',str(port)).replace('LINK',"read('read/link')" if case=='link' else "'old'")
 if not vt and case!='raw':
  write('extra.mjs','export default 1;');body=body.replace('const s=[',"await import('./'+['extra.mjs'].join(''));const s=[")
 write('a.test.mjs',head+body)
 if case=='env' and not vt:
  write('launch.cjs',"process.env.PROBE='1';"); cfg['nodeTest'][0]['argv']=['--require','./launch.cjs']; write('squeal.config.json',json.dumps(cfg));write('a.test.mjs',head.replace('env=1','env=Number(process.env.PROBE)')+body)
 git('add','-A'); git('commit','-qm','first')
 if case=='exclude': write('.git/info/exclude','data/x\n');write('data/x','new')
 if case=='setting': (home/'extra').write_text('data/x\n');git('config','core.excludesFile',str(home/'extra'));write('data/x','new')
 if case in ('gitignore','index'):write('data/x.hide','new')
 if remote:
  (home/'there').mkdir(exist_ok=True)
  ssh=home/'ssh';ssh.write_text('''#!/bin/sh
set -eu
HOME="${0%/*}/there"
export HOME
cd "$HOME"
for cmd;do :;done
exec sh -c "$cmd"
''');ssh.chmod(0o755)
  lane=dict(target='fake',runners=[runner],lanes='all',start='eager',planning='remote',environmentMode='remote-key',whenLost='not-run',diskCheck=dict(enabled=False))
  write(home/'.config/squeal/pools.json',json.dumps(dict(repositories={str(root):lane})))
 def mutate():
  if case in ('edit','raw'): write('read/live','bad')
  if case=='create': write('rows/b','new')
  if case=='delete': (root/'read/live').unlink()
  if case=='rename': (root/'rows/a').rename(root/'rows/c')
  if case=='glob': write('glob/sub/extra.mjs','export default 2;')
  if case=='deep': write('tree/t/deeper/name','new')
  if case=='ignored': write('rows/x.tmp','new')
  if case=='gitignore': write('.gitignore','node_modules/\n*.tmp\n')
  if case=='exclude': write('.git/info/exclude','')
  if case=='setting': git('config','core.excludesFile','/dev/null')
  if case=='index': git('add','-f','data/x.hide')
  if case=='head': git('commit','--allow-empty','-qm','next')
  if case=='link': (root/'read/tmp').symlink_to('bad'); (root/'read/tmp').replace(root/'read/link')
  if case=='restore': write('read/live','bad');time.sleep(.02);write('read/live','old')
  if case=='policy': cfg['inputs'].append('extra.mjs' if not vt else 'rows/**');write('squeal.config.json',json.dumps(cfg))
  if case=='env':
   if vt: write('vitest.config.mjs',(root/'vitest.config.mjs').read_text().replace("'1'","'2'"))
   else: write('launch.cjs',"process.env.PROBE='2';")
 return mutate
def snap(db):
 if not db.exists():return None
 try:
  conn=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True,timeout=.3)
  try:
   conn.execute('BEGIN')
   get=lambda q:conn.execute(q).fetchall()
   return dict(keys=get('select path,key,pending from test_file_keys order by path'),state=get('select full_name,outcome,validity,pending_phase from known_states join checks on check_id=id order by full_name'),rows=get('select full_name,key,outcome from results join checks on check_id=id order by full_name,key'))
  finally: conn.close()
 except sqlite3.Error:return None
def current(s):
 return bool(s and s['keys'] and all(k and not p for _,k,p in s['keys']) and s['state'] and all(not p and v=='current' for _,o,v,p in s['state']))
def cli(result):
 return [(code,re.findall(r'Known failures: \d+|all [0-9]+ test files? current|[0-9]+ of [0-9]+ test files? (?:are )?current|(?:PASS|FAIL|UNKNOWN), (?:current|stale|unknown)|\b(?:PASS|FAIL|UNKNOWN)\b|[0-9]+ (?:passed|failed|not current|pending|unknown)',text)[:6]) for code,text in result]
def one(sha,runner,remote,case,phase):
 st=time.monotonic(); home=Path(tempfile.mkdtemp(dir=T,prefix='p')); root=home/'work';root.mkdir(); binary=bins/sha
 ctx=active[home.name]=dict(runs=[],go=threading.Event(),seen=threading.Event())
 lab=f'{runner}-{int(remote)}-{case}-{phase}-{sha}'
 env=dict(PATH=f'{home}:{node}:/usr/bin:/bin',HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',SQUEAL_RUNNER_HOST=str(src/'plugins/claude-code/dist/cli/squeal.mjs'),GIT_AUTHOR_NAME='P',GIT_COMMITTER_NAME='P',GIT_AUTHOR_EMAIL='t@example.org',GIT_COMMITTER_EMAIL='t@example.org',GIT_AUTHOR_DATE='2026-01-02T00:00:00Z',GIT_COMMITTER_DATE='2026-01-02T00:00:00Z')
 def run(*cmd):
  p=sp.run(cmd,cwd=root,env=env,capture_output=True,text=True,timeout=12); return p.returncode,p.stdout+p.stderr
 def git(*args):
  code,text=run('/usr/bin/git',*args);assert not code,text
 def read(name):return (home/name).read_text() if (home/name).exists() else ''
 mutate=project(root,home,runner,remote,case,git)
 (home/'git').write_text('#!/bin/sh\ncase " $* " in *" status "*) echo git >> "${0%/*}/asks";; esac\nexec /usr/bin/git "$@"\n'); (home/'git').chmod(0o755)
 if phase=='cold':mutate()
 if phase in ('cold','pre'):ctx['go'].set()
 fence=phase.endswith('fence'); loss=phase.startswith('drop'); debug=fence or loss
 cmd=[str(binary),'daemon','.']
 if debug:
  (home/'breaks').write_text(breaks[sha]); cmd=['gdb','-q','-nx','--batch','-ex','set pagination off','-ex','set print thread-events off','-ex','set debuginfod enabled off','-ex','set follow-fork-mode parent','-ex','handle SIGPIPE nostop noprint pass','-ex','starti','-ex','source '+str(T/'gate.py'),'-ex','continue','--args']+cmd
 asked=[]; threads=[]; probe_at=None; interim=None
 def ask():
  begin=time.monotonic()
  try: a=run(binary,'status','--wait','7000','a.test.mjs')
  except Exception as x: a=(-1,str(x))
  asked.append([begin,time.monotonic(),*a])
 def queue(count):
  for i in range(count):
   th=threading.Thread(target=ask);threads.append(th);th.start()
 log=open(home/'log','w'); p=sp.Popen(cmd,cwd=root,env=env,stdout=log,stderr=sp.STDOUT,start_new_session=True)
 db=root/'.git/squeal/store.sqlite'; error=''; when=None; result=[]; tr=[]; history=[]; e=None; startlooks=0; wait=10 if os.getenv('SMOKE') else 19
 try:
  until=st+wait
  while not ctx['seen'].wait(.04) and p.poll() is None and time.monotonic()<until: pass
  if not ctx['runs']:raise RuntimeError('no test')
  startlooks=read('asks').count('git')
  if phase not in ('cold','pre'):
   if fence:
    (home/'arm').touch();ctx['go'].set();until=time.monotonic()+5
    while not (home/'here').exists() and time.monotonic()<until:time.sleep(.005)
    if not (home/'here').exists(): raise RuntimeError('fence not reached')
   if phase.endswith('after'):
    ctx['go'].set(); time.sleep(.42)
   if loss:
    pid=int(read('pid'))
    if not fence:
     os.kill(pid,signal.SIGUSR1)
     while not (home/'here').exists() and time.monotonic()<until:time.sleep(.003)
     if not (home/'here').exists():raise RuntimeError('no pause')
    # More events than fit before the owner can drain. Rename back to the original name.
    a=root/'noiseA';b=root/'noiseB'
    for i in range(limit//4+60): os.rename(a,b);os.rename(b,a)
   when=time.monotonic();mutate()
   if phase.startswith('crowd-'):
    queue(4); time.sleep(.10)
   (home/'release').touch();ctx['go'].set()
  last=None;calm=time.monotonic();until=calm+wait
  while time.monotonic()<until:
   e=snap(db); now=time.monotonic()
   if (e,len(ctx['runs']))!=last:
    last=(e,len(ctx['runs']));calm=now;history.append((now,e,len(ctx['runs'])))
   if phase not in ('pre','cold') and case in ('gitignore','exclude','index','setting','head') and not threads and now-when>.8:
    interim=e;probe_at=now;queue(1)
   if case in ('gitignore','exclude','index','setting','head') and phase not in ('pre','cold') and not threads:
    time.sleep(.05);continue
   if any(th.is_alive() for th in threads):
    calm=now;time.sleep(.05);continue
   if current(e) and now-calm>.65:break
   if e and e['state'] and now-calm>9 and all(not s[-1] for s in e['state']):break
   if p.poll() is not None:break
   time.sleep(.052)
  if not current(e):error='unsettled'
 except Exception as x: error=repr(x)
 finally:
  ctx['go'].set();(home/'release').touch()
  for th in threads: th.join()
  before=snap(db);looks=read('asks').count('git')-startlooks
  try:
   result=[run(binary,*a) for a in [('status',),('status','a.test.mjs'),('why','probeX')]]
   if error:result.append(run(binary,'status','--full'))
   if p.poll() is None: run(binary,'stop')
  finally:
   try:p.wait(.6)
   except sp.TimeoutExpired:
    os.killpg(p.pid,signal.SIGTERM)
    try:p.wait(2)
    except sp.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait()
  log.close()
 trace=read('trace').splitlines(); tr=[s.split()[-1] for s in trace if ctx['runs'] and float(s.split()[0])>ctx['runs'][0][0]]
 runs=ctx['runs']; after=snap(db)
 if any(r[2]!=remote for r in runs):error+=' wrong-location'
 doc=dict(asked=asked,interim=interim,probe_at=probe_at,id=lab,runs=runs,mutation=when,trace=trace,history=history,before=before,after=after,result=result,error=error,log=read('log')[-1800:],looks=looks)
 (out/(lab+'.json')).write_text(json.dumps(doc))
 print(lab,'sec',round(time.monotonic()-st,2),'git',looks,'tr',','.join(tr[:24]),'runs',''.join('P' if r[1] else 'F' for r in runs),'dt',round(when-runs[0][0],3) if runs and when else '-', 'state', (before or {}).get('state'),'rows',[(k[:9],o) for _,k,o in (before or {}).get('rows',[])], 'cli',cli(result)[:3],error,flush=True)
 if os.getenv('SMOKE') and (error or case=='edit'):
  print('DETAIL',lab,read('log')[-1250:],runs[:4],str(result)[:1800],flush=True)
 return doc
