"""Independent ready timings, rollback readers and disk-backed reset cost."""
from common1188 import *
import re

def save(name,value):
 (O/name).write_text(json.dumps(value,indent=2));print(name,json.dumps(value),flush=True)

def ordinary():
 fixtures={};rows=[];empty=[];rollback=[]
 try:
  for label in BINS:
   for harness in ['claude-code','codex']:
    d,trees,env=fixture();fixtures[label,harness]=(d,trees,env)
    empty.append(dict(label=label,harness=harness,**hook(label,trees[0],env,harness,'session-start','prime')))
  time.sleep(5)
  for n in range(30):
   for label in (list(BINS) if n%2==0 else list(BINS)[::-1]):
    for harness in ['claude-code','codex']:
     d,trees,env=fixtures[label,harness]
     rows.append(dict(label=label,harness=harness,round=n,**hook(label,trees[0],env,harness,'session-start','warm-'+str(n))))
  # A real prepared native store remains readable by both older clients.
  d,trees,env=fixtures['b','claude-code'];stop_own(d)
  for label in ['b','base','stable']:
   r=run(BINS[label]+['status','--json'],trees[0],env,timeout=15)
   rollback.append(dict(label=label,rc=r.returncode,out=r.stdout.decode(errors='replace'),err=r.stderr.decode(errors='replace')))
 finally:
  for d,trees,env in fixtures.values():stop_own(d);shutil.rmtree(d,ignore_errors=True)
 save('ready-pairs.json',rows);save('empty-starts.json',empty);save('rollback-clients.json',rollback)

def disk():
 d=P(tempfile.mkdtemp(prefix='disk-',dir=T));path=d/'store.db';db=sqlite3.connect(path)
 schema=(T/'b/test/contracts/store/schema.sql').read_text().split('-- database: store.sqlite\n')[1].split('-- database: ')[0]
 db.executescript(schema);db.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'file','p','x','x',0,0)")
 # Stable-format history dominates. 1/100 rows have untrusted beta run IDs.
 count=196608;blob='x'*16384
 db.executemany("INSERT INTO results(check_id,key,outcome,duration_ms,location_path,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES(1,?,'pass',0,?,'w',0,0,?,0,0)",((str(i),blob,'0123456789abcdef0123456789abcdef-'+str(i) if i%100==0 else '01234567-89ab-4cde-8567-89abcdef0123') for i in range(count)))
 db.commit();db.close();size=path.stat().st_size
 oldsrc=sp.check_output(['git','show','4b16f11a5a:rust/crates/squeal-daemon/src/results/upgrade.rs']).decode()
 newsrc=sp.check_output(['git','show','2399178caf:rust/crates/squeal-daemon/src/results/upgrade.rs']).decode()
 old=re.search(r'"(DELETE FROM results WHERE substr\(run_id,33,1\).*?)",\s*\[\]',oldsrc,re.S).group(1)
 new=re.search(r'const RESET: &str = "(.*?)";',newsrc,re.S).group(1)
 samples=[]
 for n in range(3):
  for label,sql in ([('old',old),('new',new)] if n%2==0 else [('new',new),('old',old)]):
   if hasattr(os,'posix_fadvise'):
    fd=os.open(path,os.O_RDONLY);os.posix_fadvise(fd,0,0,os.POSIX_FADV_DONTNEED);os.close(fd)
   db=sqlite3.connect(path);db.execute('PRAGMA cache_size=-4096');db.execute('PRAGMA mmap_size=0')
   plan=db.execute('EXPLAIN QUERY PLAN '+sql).fetchall();db.execute('BEGIN IMMEDIATE');start=time.monotonic();db.execute(sql);ms=(time.monotonic()-start)*1000
   removed=db.execute('SELECT changes()').fetchone()[0];db.rollback();db.close();samples.append(dict(label=label,round=n,ms=round(ms,2),removed=removed,plan=plan))
 save('disk-reset.json',dict(bytes=size,rows=count,cache_kib=4096,samples=samples))
 shutil.rmtree(d)

if __name__=='__main__':
 ordinary();disk()
