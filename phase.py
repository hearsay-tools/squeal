from review1272 import *
# Crash a separate instance of the unmodified test binary inside the inventory writer.
# Limit the debugger and all SQLite reads to this isolated instance's own fixture.
work=T/'crash';work.mkdir();g=work/'break.gdb'
g.write_text('''set pagination off
set confirm off
set print thread-events off

set disable-randomization off
break unlooked.rs:62
run
python
import sqlite3,os,glob,gdb
for i in range(40):
 roots=glob.glob(os.environ["TMPDIR"]+"/.tmp*/repo/.git/squeal/store.sqlite")
 if len(roots)!=1:break
 with sqlite3.connect("file:"+roots[0]+"?mode=ro",uri=True) as db:
  rows=db.execute("select key,value from meta where key glob 'dev.ledger.*.folders'").fetchall()
  passes=db.execute("select distinct worktree_id from known_states join checks on check_id=checks.id where test_path='list.test.mjs' and validity='current' and outcome='pass'").fetchall()
 print("publication",i,rows,passes)
 if len(passes)>=2 and len(rows)==2:break
 gdb.execute("continue")
end
bt 6
info args
signal SIGKILL
''')
env=os.environ.copy();env.update(TMPDIR=str(work),HUNT_ONLY='restart',HUNT_SEED='1',HUNT_STEPS='6')
cmd=['gdb','-q','-nx','-batch','-x',str(g),'--args',env['program'],'hunt::random_steps','--exact','--ignored','--nocapture']
r=subprocess.run(cmd,cwd=W/'rust/crates/squeal-daemon',env=env,timeout=125);log('debugger',r.returncode)
roots=list(work.glob('*/repo/.git/squeal/store.sqlite'));log('recovery',list(map(str,roots)));assert len(roots)==1
p=Project('head','recovery');p.db=roots[0];top=p.db.parents[3];log('integrity',p.sql('pragma integrity_check'))
for which in ['repo','peer']:
 p.root=top/which;p.case='recovery '+which;d=p.root/'.build/listed';log(which,'before',os.listdir(d));(d/'late').touch();log(which,'after',os.listdir(d),p.git('status','--porcelain'))
for which in ['repo','peer']:
 p.root=top/which;p.case='recovery '+which
 def short(label):log(p.case,label,p.sql("select key,value from meta where key glob 'dev.ledger.*.folders' or key glob 'dev.ledger.*.unlooked'"),p.sql('select id,registered_at from worktrees'),p.sql("select worktree_id,key,revision,pending from test_file_keys where path='list.test.mjs'"),p.sql("select worktree_id,validity,outcome from known_states join checks on check_id=checks.id where test_path='list.test.mjs'"))
 short('stopped');p.hold.touch();p.run('start');p.run('status','list.test.mjs');short('held');p.close();p.run('status','--wait','20000','list.test.mjs');short('settled');p.run('stop')
