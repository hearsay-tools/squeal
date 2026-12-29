import os,subprocess,pathlib,tempfile,time,json,sqlite3,statistics
R=pathlib.Path.cwd(); B=R/'rust/target/debug/squeal'; S=R/'stable/plugins/claude-code/dist/cli/squeal.mjs'
with tempfile.TemporaryDirectory(prefix='review1131-perf-') as tmp:
 home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir();env=dict(os.environ,HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home))
 subprocess.run(['git','init','-q',str(repo)],check=True)
 (repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));(repo/'package.json').write_text('{}');(repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').symlink_to(R/'node_modules',True);(repo/'x.test.mjs').write_text("import {test} from 'node:test';test('perf',()=>{});")
 for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
 n=0
 for size in [1024,50*1024*1024]:
  for pair in range(3):
   for side in (['stable','head'] if pair%2==0 else ['head','stable']):
    n+=1;cli=[str(B)] if side=='head' else ['node',str(S)];log=open(home/f'{n}.log','wb');p=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log);time.sleep(1)
    subprocess.run(cli+['start'],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=30)
    # Same number of console writes for both sizes; vary only their payload.
    source="import {test} from 'node:test';test('perf',()=>{console.log('"+str(n)+"');for(let i=0;i<50;i++) console.log('x'.repeat("+str(size//50)+"));});"
    (repo/'x.test.mjs').write_text(source);t=time.monotonic();out=subprocess.run(cli+['status','x.test.mjs','--wait=60000','--json'],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=75);ms=(time.monotonic()-t)*1000
    subprocess.run(cli+['stop'],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=20)
    try:p.wait(timeout=10)
    except subprocess.TimeoutExpired:p.kill();p.wait()
    log.close();db=sqlite3.connect(repo/'.git/squeal/store.sqlite');run=db.execute('select id,log_dir from runs order by rowid desc limit 1').fetchone();db.close();d=pathlib.Path(run[1]);files=list(d.rglob('*')) if d.exists() else [];bytes_kept=sum(f.stat().st_size for f in files if f.is_file())
    print(json.dumps({'part':'per-run','side':side,'pair':pair,'requested_bytes':size,'ms':round(ms,3),'exit':out.returncode,'run':run[0],'retained':bytes_kept,'exists':d.exists()}),flush=True)
