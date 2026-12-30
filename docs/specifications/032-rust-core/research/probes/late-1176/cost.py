"""Silent public-hook CPU over ten 2,600-file edits.
Manual test policy isolates publication/hook cost from execution; no result lands.
The companion Rust cost1176 probe measures logical rows/bytes separately.
"""
import argparse,json,os,resource,shutil,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('beta');p.add_argument('fixed');p.add_argument('out');a=p.parse_args()
base=Path(tempfile.mkdtemp(prefix='late-cost-',dir=os.environ['TMPDIR']));rows=[]
DB=r'''import sqlite3,json,sys
c=sqlite3.connect(sys.argv[1],timeout=5)
q=sys.argv[2];print(json.dumps(c.execute(q).fetchall()))
c.close()
'''
try:
 for side,entry in [('beta',a.beta),('fixed',a.fixed)]:
  home=base/side/'home';tmp=base/side/'tmp';root=base/side/'repo'
  for d in [home,tmp,root,home/'run']:d.mkdir(parents=True,exist_ok=True)
  env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'XDG_RUNTIME_DIR':str(home/'run'),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'data'),'LANG':'C.UTF-8','GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','CLAUDE_PLUGIN_DATA':str(home/'plugin'),'CLAUDE_PLUGIN_ROOT':str(Path.cwd()/'plugins/claude-code' if side=='fixed' else Path(entry).resolve().parents[1])};os.chmod(home/'run',0o700)
  def call(args,data=None):
   r=subprocess.run([str(Path(entry).resolve())]+args,cwd=root,env=env,input=data,text=True,capture_output=True,timeout=60)
   assert r.returncode==0,(side,args,r.stdout,r.stderr);return r
  def hook(name,event):
   return call(['hook','claude-code',name],json.dumps({'session_id':'cost','cwd':str(root),'source':'startup','prompt':'edit','hook_event_name':event,'tool_calls':[{'tool_name':'Read'}]}))
  for args in [['init','-qb','main'],['config','user.name','Probe'],['config','user.email','probe@example.invalid']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  (root/'package.json').write_text('{"name":"cost","private":true}')
  (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'unit','include':['*.test.cjs']}],'checks':[{'name':'held','runner':'nodeTest','at':'manual'}],'inputs':{'*.test.cjs':['shared.cjs']},'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}))
  (root/'shared.cjs').write_text('exports.value=0;\n')
  for n in range(2600):(root/('x%04d.test.cjs'%n)).write_text("require('./shared.cjs');require('node:test')('ok',()=>{});\n")
  for args in [['add','.'],['commit','-qm','fixture']]:subprocess.run(['git']+args,cwd=root,env=env,check=True,capture_output=True)
  try:
   call(['start'])
   dbs=list(root.rglob('store.sqlite'));assert len(dbs)==1,dbs;db=dbs[0]
   def sql(q):
    r=subprocess.run(['python3','-c',DB,str(db),q],text=True,capture_output=True,check=True);return json.loads(r.stdout) if r.stdout else None
   def ready(after):
    deadline=time.monotonic()+40
    while time.monotonic()<deadline:
     r=sql("SELECT coalesce(max(number),0),(SELECT count(key) FROM test_file_keys),(SELECT value FROM meta WHERE key LIKE 'refined.%' LIMIT 1) FROM revisions")
     rev,count,refined=r[0]
     if rev>after and count==2600 and refined is not None and int(refined)>=rev:return rev
     time.sleep(.15)
    raise AssertionError(('not refined',side,r))
   # Startup listing, then a public hook registers the consumer.
   deadline=time.monotonic()+40
   while sql('SELECT count(key) FROM test_file_keys')[0][0]!=2600:
    assert time.monotonic()<deadline;time.sleep(.15)
   status=json.loads(call(['status','--full','--json']).stdout);assert status['available']
   hook('session-start','SessionStart');hook('user-prompt-submit','UserPromptSubmit')
   rev=sql('SELECT coalesce(max(number),0) FROM revisions')[0][0]
   # One unmeasured warm edit precedes the paired ten edits.
   (root/'shared.cjs').write_text('exports.value=-1;\n');rev=ready(rev);hook('post-tool-batch','PostToolBatch')
   for i in range(10):
    (root/'shared.cjs').write_text('exports.value='+str(i+1)+';\n');rev=ready(rev)
    marks=sql("SELECT value FROM meta WHERE key LIKE 'rekeyed.%'")
    affected=len([k for k in json.loads(marks[0][0]) if '\x00' in k]) if marks else 0
    hook('post-tool-batch','PostToolBatch')
    # CLI CPU includes its children. Daemon CPU is measured independently.
    def daemon_pids():
     found=[]
     for proc in Path('/proc').iterdir():
      if not proc.name.isdigit():continue
      try:
       if any(os.readlink(fd) in [str(db),str(db)+'-wal',str(db)+'-shm'] for fd in (proc/'fd').iterdir()):found.append(proc)
      except OSError:pass
     assert found,('no store-owning daemon',side)
     return found
    owners=daemon_pids()
    def daemon_cpu():
     # Process totals retain CPU from retired worker threads. /task schedstat
     # races a thread exit and loses retired-thread CPU from the difference.
     total=0
     for proc in owners:
      fields=(proc/'stat').read_text().rsplit(')',1)[1].split()
      total+=int(fields[11])+int(fields[12])
     return total*1000/os.sysconf('SC_CLK_TCK')
    before=resource.getrusage(resource.RUSAGE_CHILDREN);dc=daemon_cpu();start=time.monotonic()
    for _ in range(10):
     r=hook('post-tool-batch','PostToolBatch');assert not r.stdout.strip(),(side,'not silent',r.stdout)
    elapsed=(time.monotonic()-start)*1000;dc=daemon_cpu()-dc;after=resource.getrusage(resource.RUSAGE_CHILDREN)
    row={'side':side,'edit':i,'files':2600,'attributed_files':affected,'attribution_value_bytes':len(marks[0][0].encode()) if marks else 0,'silent_hooks':10,'cli_cpu_ms':(after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime)*1000,'daemon_cpu_ms':dc,'wall_ms':elapsed};rows.append(row);print(json.dumps(row),flush=True)
    if side=='fixed':assert affected==2600,row
  finally:call(['stop'])
finally:
 Path(a.out).mkdir(parents=True,exist_ok=True);(Path(a.out)/'cost-observations.json').write_text(json.dumps(rows,indent=2)+'\n');shutil.rmtree(base)
