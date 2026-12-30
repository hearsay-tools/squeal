"""Synthetic crash WAL and the updater's checkpoint-before-switch contract."""
from control1188 import *
rows=[]
for flush in [False,True]:
 d,trees,env=fixture();root=trees[0];db=root/'.git/squeal/store.sqlite';x=dict(flush_before_start=flush)
 try:
  x['prime']=hook('a',root,env,'claude-code','session-start','old');time.sleep(2);stop_own(d)
  c=sqlite3.connect(db);c.execute("DELETE FROM meta WHERE key='dev.upgrade.032-1108'");c.execute("INSERT OR REPLACE INTO meta VALUES('remote-machine:old','{}')");c.commit();c.close()
  code='''import sqlite3,sys,time
d=sqlite3.connect(sys.argv[1]);d.execute('PRAGMA journal_mode=WAL');d.execute('PRAGMA wal_autocheckpoint=0');d.execute('PRAGMA synchronous=NORMAL')
d.execute("INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'file','node','x.test.mjs','x',0,0)")
d.executemany("INSERT INTO results(check_id,key,outcome,duration_ms,location_path,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES(1,?,'pass',0,?,'foreign',0,0,'01234567-89ab-4cde-8567-89abcdef0123',0,0)",((str(i),'x'*32768) for i in range(16384)))
d.commit();print('committed',flush=True);time.sleep(90)
'''
  child=sp.Popen([shutil.which('python3'),'-c',code,str(db)],env=env,stdout=sp.PIPE,text=True);assert child.stdout.readline().strip()=='committed';child.kill();child.wait()
  x['wal_bytes_before']=P(str(db)+'-wal').stat().st_size
  if flush:
   began=time.monotonic();c=sqlite3.connect(db);x['checkpoint']=c.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchone();c.close();x['flush_ms']=round((time.monotonic()-began)*1000,2)
  x['wal_bytes_at_start']=P(str(db)+'-wal').stat().st_size if P(str(db)+'-wal').exists() else 0
  if hasattr(os,'posix_fadvise'):
   for path in [db,P(str(db)+'-wal')]:
    if path.exists():
     fd=os.open(path,os.O_RDONLY);os.posix_fadvise(fd,0,0,os.POSIX_FADV_DONTNEED);os.close(fd)
  x['start']=hook('a',root,env,'claude-code','session-start','new');time.sleep(2)
  x['next']=hook('a',root,env,'claude-code','post-tool-batch','new')
 except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
 finally:stop_own(d);shutil.rmtree(d,ignore_errors=True)
 rows.append(x);(O/'wal-starts.json').write_text(json.dumps(rows,indent=2));print(json.dumps(x),flush=True)
# The fixed plugin seed is 0.1.368, so use the committed 0.1.812 runtime directly.
d,trees,env=fixture();correct=[]
try:
 hook('stable',trees[0],env,'codex','session-start','prime');time.sleep(3)
 for n in range(30):correct.append(hook('stable',trees[0],env,'codex','session-start','correct-'+str(n)))
finally:stop_own(d);shutil.rmtree(d,ignore_errors=True)
(O/'stable-codex-812.json').write_text(json.dumps(correct,indent=2))
