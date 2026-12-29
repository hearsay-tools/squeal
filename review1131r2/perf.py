import os,subprocess,pathlib,tempfile,time,json,sqlite3,signal,resource,shutil
R=pathlib.Path.cwd();layout=__import__('sys').argv[1]
clis={'head':[str(R/'review-bins/squeal')],'base':[str(R/'base-bins/squeal')],'stable':['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}
def cpu(p):
 try:
  fields=pathlib.Path(f'/proc/{p.pid}/stat').read_text().split();return sum(int(fields[n]) for n in [13,14,15,16])/os.sysconf('SC_CLK_TCK')
 except FileNotFoundError:return None
for size in [1024,50*1024*1024]:
 for pair in range(3):
  for side in (['stable','base','head'] if pair%2==0 else ['head','base','stable']):
   with tempfile.TemporaryDirectory(prefix='r2perf-',dir='/tmp/r2-store') as tmp:
    home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir();scratch=home/'scratch' if layout=='same' else pathlib.Path('/tmp/r2-scratch')/home.name;scratch.mkdir();cli=clis[side]
    env=dict(os.environ,HOME=str(home),TMPDIR=str(scratch),XDG_RUNTIME_DIR=str(scratch),XDG_CONFIG_HOME=str(home/'.config'));env.pop('HSQ_TASK_ID',None)
    subprocess.run(['git','init','-q',str(repo)],check=True)
    (repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));(repo/'package.json').write_text('{}');(repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').mkdir();test=repo/'x.test.mjs';test.write_text("import {test} from 'node:test';test('perf',()=>{});")
    for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
    log=(R/f'perf-{layout}-{side}-{size}-{pair}.log').open('wb');p=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True)
    def call(args):return subprocess.run(cli+args,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=75)
    try:
     time.sleep(.5);call(['start']);warm=call(['status',test.name,'--wait=15000','--json'])
     c=cpu(p);t=time.monotonic();test.write_text("import {test} from 'node:test';test('perf',()=>{console.log('pair-"+str(pair)+"');for(let i=0;i<50;i++) console.log('x'.repeat("+str(size//50)+"));});")
     out=call(['status',test.name,'--wait=60000','--json']);wall=time.monotonic()-t;donecpu=cpu(p);call(['stop']);p.wait(timeout=15);log.close()
     db=sqlite3.connect(repo/'.git/squeal/store.sqlite');run=db.execute('select id,log_dir from runs order by rowid desc limit 1').fetchone();db.close();d=pathlib.Path(run[1]);files=list(d.rglob('*')) if d.exists() else [];bytes_kept=sum(f.stat().st_size for f in files if f.is_file());partial=[str(f.relative_to(d)) for f in files if f.name=='.saving']
     print(json.dumps({'part':'per-run','layout':layout,'side':side,'pair':pair,'requested_bytes':size,'wall_ms':round(wall*1000,3),'daemon_cpu_s':round(donecpu-c,6) if c is not None and donecpu is not None else None,'warm':warm.returncode,'exit':out.returncode,'retained':bytes_kept,'exists':d.exists(),'partials':partial}),flush=True)
    finally:
     try:os.killpg(p.pid,signal.SIGKILL)
     except ProcessLookupError:pass
     p.wait();log.close()
     if layout=='cross':shutil.rmtree(scratch,ignore_errors=True)
