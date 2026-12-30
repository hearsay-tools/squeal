import json,os,pathlib,random,re,sqlite3,subprocess,sys,tempfile,time
T=pathlib.Path(os.environ['TMPDIR']);O=T/'results';O.mkdir(exist_ok=True)
def show(ref):return subprocess.check_output(['git','show',ref+':rust/crates/squeal-daemon/src/results/upgrade.rs']).decode()
a=show('4b16f11a5a');b=show('2399178caf')
old=re.search(r'"(DELETE FROM results WHERE substr\(run_id,33,1\).*?)",\s*\[\]',a,re.S).group(1)
new=re.search(r'const RESET: &str = "(.*?)";',b,re.S).group(1)
rows=[]
for seed in range(60):
 rng=random.Random(seed)
 d=pathlib.Path(tempfile.mkdtemp(prefix='sql-',dir=T));base=d/'base.db'
 db=sqlite3.connect(base)
 db.executescript('CREATE TABLE checks(id,kind,worktree_id);CREATE TABLE results(check_id,run_id,worktree_id,outcome,key);CREATE TABLE runs(id,worktree_id);CREATE TABLE meta(key PRIMARY KEY,value);CREATE INDEX results_by_check_time ON results(check_id);')
 if seed%2:db.execute('CREATE INDEX results_by_run ON results(run_id)')
 kinds=['file','test','lint','unknown',None]
 db.executemany('INSERT INTO checks VALUES(?,?,?)',[(i,rng.choice(kinds),'w'+str(i%2)) for i in range(20)]+[(3,'test','w1'),(4,None,'w0'),(None,'file','w1')])
 ids=[None,'','unknown','01234567-89ab-4cde-8567-89abcdef0123','0123456789abcdef0123456789abcdef-0','0123456789abcdef0123456789abcdef-01','z123456789abcdef0123456789abcdef-1','0123456789abcdef0123456789abcdef-','0123456789abcdef0123456789abcdef-1x',1,b'0123456789abcdef0123456789abcdef-3']
 ids += [('%032x'%rng.getrandbits(128))+'-'+str(rng.randrange(10**12)) for _ in range(20)]
 db.executemany('INSERT INTO runs VALUES(?,?)',[(r,'w0') for r in ids[::3]])
 db.executemany('INSERT INTO results VALUES(?,?,?,?,?)',[(rng.choice([None,*range(25)]),rng.choice(ids),'w'+str(rng.randrange(2)),rng.choice(['pass','fail','unknown']),str(i%17)) for i in range(1600)])
 db.commit();before=db.execute('SELECT rowid,* FROM results').fetchall();db.close()
 left=[]
 for name,sql in [('old',old),('new',new)]:
  db=sqlite3.connect(base);db.execute('BEGIN IMMEDIATE');db.execute(sql);left.append(db.execute('SELECT rowid,* FROM results').fetchall());db.rollback();db.close()
 # Kill an owned transaction after DELETE and mark, before commit; SQLite must roll back both.
 child_code='''import sqlite3,sys,time;d=sqlite3.connect(sys.argv[1]);d.execute('BEGIN IMMEDIATE');d.execute(sys.argv[2]);d.execute("INSERT INTO meta VALUES('mark','1')");print('inside',flush=True);time.sleep(60)'''
 child=subprocess.Popen([sys.executable,'-c',child_code,str(base),new],stdout=subprocess.PIPE,text=True)
 assert child.stdout.readline().strip()=='inside';child.kill();child.wait()
 db=sqlite3.connect(base);rolled=db.execute('SELECT rowid,* FROM results').fetchall()==before and db.execute('SELECT count(*) FROM meta').fetchone()[0]==0
 db.execute('BEGIN IMMEDIATE');db.execute(new);db.execute("INSERT INTO meta VALUES('mark','1')");db.commit();restart=db.execute('SELECT rowid,* FROM results').fetchall()==left[0];db.close()
 rows.append(dict(seed=seed,index=bool(seed%2),before=len(before),remaining=len(left[0]),equal=left[0]==left[1],rollback=rolled,restart=restart))
 import shutil;shutil.rmtree(d)
(O/'sql-equivalence.json').write_text(json.dumps(rows,indent=2));print(json.dumps({'stores':len(rows),'equal':sum(r['equal'] for r in rows),'rollback':sum(r['rollback'] for r in rows),'restart':sum(r['restart'] for r in rows)}))
assert all(r['equal'] and r['rollback'] and r['restart'] for r in rows)
