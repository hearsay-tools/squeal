"""Reopen populated, invalidated beta evidence with beta255 and stable clients."""
from control1188 import *
from cold1188 import request,wait
d,trees,env=fixture();root=trees[0];dbpath=root/'.git/squeal/store.sqlite';daemon=None;x={}
def q(sql):
 with sqlite3.connect(dbpath) as db:return db.execute(sql).fetchall()
def status(label):
 r=run(BINS[label]+['status','--json'],root,env,timeout=20)
 return dict(rc=r.returncode,body=json.loads(r.stdout),stderr=r.stderr.decode(errors='replace'))
try:
 for tree in trees:
  cfg=json.loads((tree/'squeal.config.json').read_text());cfg['baseline']['onStart']='lookup-then-run-missing';cfg['coverage']={'enabled':False};(tree/'squeal.config.json').write_text(json.dumps(cfg))
 log=open(d/'daemon.log','wb');daemon=sp.Popen([str(T/'b-squeal'),'daemon',str(root)],cwd=root,env=env,stdout=log,stderr=log)
 wait(lambda:request(d/'run',root)[4]=='ready')
 for n,tree in enumerate(trees):hook('b',tree,env,'claude-code','session-start','old-'+str(n))
 wait(lambda:q("SELECT count(*) FROM results WHERE outcome='pass'")[0][0]>0)
 x['before_results']=q('SELECT run_id,outcome,worktree_id FROM results');x['before_meta']=q("SELECT key FROM meta WHERE key GLOB 'dev.results.*'")
 request(d/'run',root,8);daemon.wait(timeout=15);daemon=None
 with sqlite3.connect(dbpath) as db:
  db.execute("DELETE FROM meta WHERE key='dev.upgrade.032-1108'");db.execute("INSERT OR REPLACE INTO meta VALUES('remote-machine:old','{}')")
 daemon=sp.Popen([str(T/'b-squeal'),'--serve-live',str(root/'.git')],cwd=root,env=env,stdout=log,stderr=log)
 wait(lambda:request(d/'run',root)[4]=='ready')
 x['after_reset_results']=q('SELECT run_id,outcome,worktree_id FROM results');x['mark']=q("SELECT value FROM meta WHERE key='dev.upgrade.032-1108'")
 request(d/'run',root,8);daemon.wait(timeout=15);daemon=None
 x['rollback_before_hooks']={label:status(label) for label in ['b','base','stable']}
 x['base_start']=hook('base',root,env,'claude-code','session-start','rollback-base')
 wait(lambda:q("SELECT count(*) FROM results WHERE outcome='pass'")[0][0]>0)
 x['base_result']=status('base');stop_own(d)
 x['stable_start']=hook('stable',root,env,'claude-code','session-start','rollback-stable');time.sleep(3)
 (root/'x.test.mjs').write_text(FAIL)
 x['stable_telling']=[]
 for n in range(15):
  time.sleep(1);out=hook('stable',root,env,'claude-code','post-tool-batch','rollback-stable');x['stable_telling'].append(out)
  if 'cold-unique-marker' in out['out']:break
 x['stable_result']=status('stable')
 assert x['before_results'] and not x['after_reset_results']
 assert all(z['rc']==0 and z['body']['available'] for z in x['rollback_before_hooks'].values())
 assert all(z['body']['breakdown']['currentByOutcome']['pass']==0 for z in x['rollback_before_hooks'].values())
 assert any('cold-unique-marker' in z['out'] for z in x['stable_telling'])
except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
finally:
 if daemon:
  try:request(d/'run',root,8);daemon.wait(timeout=15)
  except Exception:daemon.kill();daemon.wait()
 stop_own(d);shutil.rmtree(d,ignore_errors=True)
(O/'rollback-populated.json').write_text(json.dumps(x,indent=2));print(json.dumps(x),flush=True)
