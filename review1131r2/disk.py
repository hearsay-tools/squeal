"""Confined tmpfs real-daemon disk cases; raw rows, no verdict inferred from exits alone."""
import os,sys,time,json,sqlite3,subprocess,pathlib,shutil,signal,threading,resource
R=pathlib.Path.cwd();side,layout=sys.argv[1:];STORE=pathlib.Path('/tmp/r2-store');SCRATCH=pathlib.Path('/tmp/r2-scratch')
cli={'head':[str(R/'review-bins/squeal')],'base':[str(R/'base-bins/squeal')],'stable':['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}[side]
def emit(**x):print(json.dumps(x),flush=True)
def free(p):s=os.statvfs(p);return s.f_bavail*s.f_frsize
def fill(p,target):
 with p.open('wb',buffering=0) as f:
  while free(p.parent)>target:
   try:f.write(b'x'*min(1024*1024,max(4096,free(p.parent)-target)))
   except OSError:break
for case in ['original','full-before','free-again']+(['copy-pressure'] if layout=='cross' else []):
 for repeat in range(10):
  home=STORE/f'{case}-{repeat}';home.mkdir();repo=home/'repo';repo.mkdir();scratch=(home/'scratch' if layout=='same' else SCRATCH/f'{case}-{repeat}');scratch.mkdir();filler=home/'filler'
  env=dict(os.environ,HOME=str(home),TMPDIR=str(scratch),XDG_RUNTIME_DIR=str(scratch),XDG_CONFIG_HOME=str(home/'.config'));env.pop('HSQ_TASK_ID',None)
  subprocess.run(['git','init','-q',str(repo)],check=True)
  (repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').mkdir();(repo/'package.json').write_text('{}');(repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));test=repo/'x.test.mjs'
  def edit(n,tag):
   code=f"import {{test}} from 'node:test';test('disk',()=>{{for(let i=0;i<{n};i++)console.log('{tag}'+ 'x'.repeat({1024*1024 if n==32 else 128}))}});"
   with test.open('r+' if test.exists() else 'w') as f:f.seek(0);f.write(code.ljust(1024));f.truncate(1024)
  edit(0,'warm')
  for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
  logpath=R/f'disk-{side}-{layout}-{case}-{repeat}.log';log=logpath.open('wb');p=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True)
  def call(args,timeout=35):
   try:
    x=subprocess.run(cli+args,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout);return x.returncode,(x.stdout+x.stderr).decode(errors='replace')
   except subprocess.TimeoutExpired:return 124,'CLI timeout'
  try:
   time.sleep(.5);start,_=call(['start']);warm,warmtext=call(['status',test.name,'--wait=15000','--json'])
   if warm!=0:emit(side=side,layout=layout,case=case,repeat=repeat,fixture_error='warmup',exit=warm,status=warmtext);continue
   if case in ['full-before','free-again']:fill(filler,0)
   else:
    with filler.open('wb') as f:
     for _ in range(44 if case=='copy-pressure' else 20):f.write(b'x'*1048576)
   before=free(home);edit(32 if case in ['original','copy-pressure'] else 1,f'{case}-{repeat}')
   if case=='free-again':threading.Timer(2,lambda:filler.unlink(missing_ok=True)).start()
   t=time.monotonic();code,status=call(['status',test.name,'--wait=15000','--json']);elapsed=time.monotonic()-t;log.flush();after=free(home)
   dbpath=repo/'.git/squeal/store.sqlite';runs=[];dberror=None
   try:
    db=sqlite3.connect('file:'+str(dbpath)+'?mode=ro',uri=True);runs=db.execute('select id,log_dir,end_state from runs order by rowid').fetchall();db.close()
   except sqlite3.Error as e:dberror=str(e)
   archived=repo/'.git/squeal/runs';ids={r[0] for r in runs};partial=[str(x.relative_to(archived)) for x in archived.rglob('.saving')] if archived.exists() else [];orphans=[x.name for x in archived.iterdir() if x.name not in ids] if archived.exists() else []
   kept=sum(r[2] is not None for r in runs)>=2;diagnostic=logpath.read_text(errors='replace');alive=p.poll() is None and 'quarantined registration' not in diagnostic
   filler.unlink(missing_ok=True);edit(1,f'recovered-{repeat}');recovery,recoverytext=call(['status',test.name,'--wait=15000','--json']);manual=None
   if recovery!=0:call(['start']);manual,_=call(['status',test.name,'--wait=15000','--json'])
   emit(side=side,layout=layout,case=case,repeat=repeat,start=start,warm=warm,exit=code,current_result_kept=kept,daemon_lives=alive,partial_files=partial,unreferenced_dirs=orphans,missing_dirs=sum(bool(path) and not pathlib.Path(path).exists() for _,path,end in runs if end is not None),free_before=before,free_after=after,wall_ms=round(elapsed*1000,3),recovery_exit=recovery,recovery_after_start=manual,dberror=dberror,status=status[:3500] if code else '',diagnostics=diagnostic[-3000:] if not alive or code else '')
  finally:
   try:call(['stop'],10)
   except Exception:pass
   try:os.killpg(p.pid,signal.SIGKILL)
   except ProcessLookupError:pass
   p.wait();log.close();shutil.rmtree(home,ignore_errors=True)
   if layout=='cross':shutil.rmtree(scratch,ignore_errors=True)
