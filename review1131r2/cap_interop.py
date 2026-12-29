"""Independent real-daemon cap/stable takeover probe; run only on GitHub.
Usage: python cap_interop.py HEAD_BIN STABLE_CLI_MJS NODE_MODULES
Stable -> candidate cleanup -> stable -> candidate, one shared SQLite store.
"""
import json, os, sqlite3, subprocess, sys, tempfile, time
from pathlib import Path
HEAD=Path(sys.argv[1]).resolve(); STABLE=Path(sys.argv[2]).resolve(); MODULES=Path(sys.argv[3]).resolve()
def row(**v): print(json.dumps(v),flush=True)
def used(db): return db.execute('SELECT (page_count-freelist_count)*page_size FROM pragma_page_count,pragma_freelist_count,pragma_page_size').fetchone()[0]
with tempfile.TemporaryDirectory(prefix='review1133-interop-') as tmp:
 home=Path(tmp); root=home/'repo'; root.mkdir(); runtime=home/'runtime'; runtime.mkdir()
 env=dict(os.environ,HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(runtime),XDG_CONFIG_HOME=str(home/'.config')); env.pop('HSQ_TASK_ID',None)
 subprocess.run(['git','init','-q',str(root)],check=True)
 (root/'node_modules').symlink_to(MODULES,target_is_directory=True)
 (root/'.gitignore').write_text('node_modules\n'); (root/'package.json').write_text('{}')
 (root/'x.test.mjs').write_text("import {test} from 'node:test';test('probe',()=>console.log('kept output'))")
 config={'coverage':{'enabled':False},'complexity':{'enabled':False},'nodeTest':[{'name':'app','include':['*.test.mjs']}],'store':{'retentionDays':7}}
 (root/'squeal.config.json').write_text(json.dumps(config))
 subprocess.run(['git','add','.'],cwd=root,check=True)
 subprocess.run(['git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed'],cwd=root,check=True)
 log=open(home/'daemon.log','wb'); daemon=None
 def cli(impl,*args): return subprocess.run(([str(HEAD)] if impl=='head' else ['node',str(STABLE)])+list(args),cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=30)
 def start(impl):
  global daemon
  daemon=subprocess.Popen(([str(HEAD)] if impl=='head' else ['node',str(STABLE)])+['daemon','.'],cwd=root,env=env,stdout=log,stderr=log);time.sleep(.7)
  cli(impl,'start')
  out=cli(impl,'status','x.test.mjs','--wait=15000','--json');row(stage=impl,status_exit=out.returncode)
  assert out.returncode==0,(out.stdout+out.stderr).decode(errors='replace')
 def stop(impl):
  cli(impl,'stop')
  try: daemon.wait(timeout=10)
  except subprocess.TimeoutExpired: daemon.kill();daemon.wait()
 try:
  start('stable');stop('stable')
  dbpath=root/'.git/squeal/store.sqlite'; db=sqlite3.connect(dbpath)
  live={r[0] for r in db.execute('SELECT DISTINCT key FROM test_file_keys WHERE key IS NOT NULL')}; assert live
  now=int(time.time()*1000)
  for i in range(120):
   failure=f'review-cold-failure-{i}'
   db.execute("INSERT INTO failure_texts(id,summary,errors) VALUES (?,hex(zeroblob(8192)),'[]')",(failure,))
   db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (?,?,'fail',1,?,'review-gone',1,0,'review-cold-run',?,?)",(100000+i,f'review-cold-{i}',failure,now,i))
  db.commit();before=used(db)
  db.execute('SAVEPOINT cap');db.execute("DELETE FROM results WHERE key GLOB 'review-cold-*'");db.execute("DELETE FROM failure_texts WHERE id GLOB 'review-cold-failure-*'");minimum=used(db);db.execute('ROLLBACK TO cap');db.execute('RELEASE cap')
  cap=(before+minimum)//2;assert cap>minimum and cap<before
  config['store']['maxSizeMb']=cap/1048576.;(root/'squeal.config.json').write_text(json.dumps(config))
  db.execute("INSERT OR REPLACE INTO meta(key,value) VALUES ('prune:last-at','0')");db.commit();db.close()
  start('head'); deadline=time.monotonic()+120
  while time.monotonic()<deadline:
   db=sqlite3.connect(dbpath);after=used(db);cold=db.execute("SELECT count(*) FROM results WHERE key GLOB 'review-cold-*'").fetchone()[0];db.close()
   if after<=cap: break
   time.sleep(.5)
  stop('head')
  assert after<=cap,dict(before=before,after=after,cap=cap,cold=cold)
  db=sqlite3.connect(dbpath);left={r[0] for r in db.execute('SELECT DISTINCT key FROM results')};db.close();assert live<=left
  row(stage='cap',before=before,after=after,cap=cap,cold_remaining=cold,current_keys=len(live),lost_current=len(live-left))
  start('stable');stop('stable');start('head');stop('head')
  row(stage='done',stable_takeovers=2,head_sessions=2)
 finally:
  if daemon and daemon.poll() is None: daemon.kill();daemon.wait()
  log.close()
