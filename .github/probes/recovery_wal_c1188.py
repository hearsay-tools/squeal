"""Shipping binaries: a real crash WAL delays the read-only damage probe,
then a corrupt code store requires rotation. No test-only daemon gate."""
from control1188 import *
from cold1188 import request, wait
rows=[]
for label in ['c','base']:
 d,trees,env=fixture(); root=trees[0];db=root/'.git/squeal/store.sqlite';x={'label':label}
 try:
  x['prime']=hook('c',root,env,'claude-code','session-start','old');time.sleep(2);stop_own(d)
  c=sqlite3.connect(db);c.execute("DELETE FROM meta WHERE key='dev.upgrade.032-1108'");c.execute("INSERT OR REPLACE INTO meta VALUES('remote-machine:old','{}')");c.commit();c.close()
  code='''import sqlite3,sys,time
d=sqlite3.connect(sys.argv[1]);d.execute('PRAGMA journal_mode=WAL');d.execute('PRAGMA wal_autocheckpoint=0');d.execute('PRAGMA synchronous=NORMAL')
d.execute("INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'file','node','x.test.mjs','x',0,0)")
d.executemany("INSERT INTO results(check_id,key,outcome,duration_ms,location_path,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES(1,?,'pass',0,?,'foreign',0,0,'01234567-89ab-4cde-8567-89abcdef0123',0,0)",((str(i),'x'*32768) for i in range(65536)))
d.commit();print('committed',flush=True);time.sleep(90)
'''
  child=sp.Popen([shutil.which('python3'),'-c',code,str(db)],env=env,stdout=sp.PIPE,text=True);assert child.stdout.readline().strip()=='committed';child.kill();child.wait()
  x['wal_bytes']=P(str(db)+'-wal').stat().st_size
  damaged=root/'.git/squeal/code.sqlite';before=bytes([42])*500;damaged.write_bytes(before)
  if hasattr(os,'posix_fadvise'):
   for path in [db,P(str(db)+'-wal')]:
    fd=os.open(path,os.O_RDONLY);os.posix_fadvise(fd,0,0,os.POSIX_FADV_DONTNEED);os.close(fd)
  x['start']=hook(label,root,env,'claude-code','session-start','new')
  (root/'x.test.mjs').write_text(FAIL)
  wait(lambda:request(d/'run',root)[4]=='ready',90)
  by=time.monotonic()+12;x['automatic']=[]
  while time.monotonic()<by:
   try:x['automatic']=query(db,"SELECT worktree_id,revision FROM results WHERE outcome='fail'")
   except sqlite3.Error:pass
   if x['automatic']:break
   time.sleep(.1)
  x['stats_before_next_hook']=request(d/'run',root,7)
  x['later']=[]
  for n in range(8):
   time.sleep(1);x['later'].append(hook(label,root,env,'claude-code','post-tool-batch','new'))
  x['after_next_hooks']=query(db,"SELECT worktree_id,revision FROM results WHERE outcome='fail'")
  saves=list(damaged.parent.glob('code.sqlite.corrupt-*'));x['saved_bytes_match']=sum(p.read_bytes()==before for p in saves if not p.name.endswith(('-wal','-shm')))==1
 except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
 finally:
  x['logs']={str(p.relative_to(root)) : p.read_text(errors='replace')[-6000:] for p in (root/'.git/squeal/logs').rglob('*') if p.is_file() and p.stat().st_size<1000000}
  stop_own(d);shutil.rmtree(d,ignore_errors=True)
 rows.append(x);(O/'recovery-wal.json').write_text(json.dumps(rows,indent=2));print(json.dumps(x),flush=True)
