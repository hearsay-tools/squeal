"""Stop a real daemon in the successful first renameat2's syscall-exit window."""
import os,subprocess,pathlib,tempfile,time,json,sqlite3,signal,sys
R=pathlib.Path.cwd();side=sys.argv[1];cli={'head':[str(R/'review-bins/squeal')],'base':[str(R/'base-bins/squeal')],'stable':['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}[side]
for repeat in range(3):
 with tempfile.TemporaryDirectory(prefix='r2crash-') as tmp:
  home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir();env=dict(os.environ,HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),XDG_CONFIG_HOME=str(home/'.config'));env.pop('HSQ_TASK_ID',None)
  subprocess.run(['git','init','-q',str(repo)],check=True);(repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').mkdir();(repo/'package.json').write_text('{}');(repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));(repo/'x.test.mjs').write_text("import {test} from 'node:test';test('crash',()=>console.log('kept-before-kill'))")
  for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
  log=(R/f'crash-{side}-{repeat}.log').open('wb');trace=R/f'trace-{side}-{repeat}.log';p=subprocess.Popen(['strace','-f','-qq','-e','trace=renameat2','-e','inject=renameat2:delay_exit=5000000:when=1','-o',str(trace),*cli,'daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True)
  def call(args,timeout=30):return subprocess.run(cli+args,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
  request=None;new=None
  try:
   time.sleep(.5);call(['start']);request=subprocess.Popen(cli+['status','x.test.mjs','--wait=15000','--json'],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
   deadline=time.monotonic()+20;saved=[];rows=[];dbpath=repo/'.git/squeal/store.sqlite';runs=repo/'.git/squeal/runs'
   while time.monotonic()<deadline:
    saved=list(runs.rglob('.saving')) if runs.exists() else []
    if dbpath.exists():
     try:
      db=sqlite3.connect('file:'+str(dbpath)+'?mode=ro',uri=True);rows=db.execute("select id,log_dir from runs where end_state='completed'").fetchall();db.close()
     except sqlite3.Error:pass
    if saved or (side!='head' and rows):break
    time.sleep(.005)
   at_cut={'rows':len(rows),'saving_files':[str(x.relative_to(runs)) for x in saved],'saving_bytes':[x.stat().st_size for x in saved]}
   try:os.killpg(p.pid,signal.SIGKILL)
   except ProcessLookupError:pass
   p.wait()
   if request:
    try:request.communicate(timeout=20)
    except subprocess.TimeoutExpired:request.kill();request.communicate()
   new=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True);time.sleep(.5);call(['start']);out=call(['status','x.test.mjs','--wait=15000','--json']);why=call(['why','crash','--include-logs','--json'])
   db=sqlite3.connect(dbpath);after_rows=db.execute("select id,log_dir from runs where end_state='completed'").fetchall();db.close()
   try:whydata=json.loads(why.stdout);logdata=whydata.get('runLog')
   except ValueError:logdata=None
   print(json.dumps({'side':side,'repeat':repeat,'cut':at_cut,'status_after_restart':out.returncode,'completed_after_restart':len(after_rows),'same_run_ids':{r[0] for r in rows}=={r[0] for r in after_rows},'log_after_restart':logdata,'remaining_saving':[str(x.relative_to(runs)) for x in runs.rglob('.saving')] if runs.exists() else [],'trace':trace.read_text(errors='replace')[-2500:]}),flush=True)
   call(['stop'])
  finally:
   for proc in [p,new]:
    if proc:
     try:os.killpg(proc.pid,signal.SIGKILL)
     except ProcessLookupError:pass
     proc.wait()
   if request and request.poll() is None:request.kill();request.wait()
   log.close()
