import pathlib,sqlite3,sys,subprocess,json,time
from corpus import schema,fill,P
case=sys.argv[1]
shape={
 'few-short':(4,8,None,None), 'few-long':(4,1024,None,None),
 'many-short':(128,8,None,None), 'many-long':(128,1024,None,None),
 'many-main':(128,8,'many-main',None), 'no-main':(128,1024,'no-main',None),
 'analyzed':(128,1024,None,'fresh'), 'stale-stats':(128,1024,'many-main','stale'),
}[case]
w,h,mode,stats=shape
path=P/'cost.sqlite'
db=sqlite3.connect(path);schema(db)
if stats=='stale':
 fill(db,12,rows=800,wtrees=2,history=8)
 db.execute('ANALYZE');db.execute('DELETE FROM results');db.execute('DELETE FROM checks');db.execute('DELETE FROM runs');db.execute('DELETE FROM imports');db.execute('DELETE FROM failure_texts');db.execute('DELETE FROM worktrees');db.commit()
fill(db,17,rows=400000,wtrees=w,history=h,mode=mode)
if mode=='many-main':
 db.execute("UPDATE results SET key=key||':'||check_id");db.commit()
if stats=='fresh': db.execute('ANALYZE')
keys=[k for k, in db.execute('SELECT DISTINCT key FROM results ORDER BY key')]
# Equal fixed sample of keys, includes oldest/newest rows and intervening history.
selected=[keys[round(i*(len(keys)-1)/31)] for i in range(32)] if len(keys)>32 else keys
(P/'keys.txt').write_text('\n'.join(selected)+'\n')
db.execute('PRAGMA wal_checkpoint(TRUNCATE)');db.close()
print(json.dumps({'kind':'shape','case':case,'worktrees':w,'history_per_check':h,'results':400000,'stats':stats or 'absent','mode':mode,'selected':len(selected)}),flush=True)
for repeat in range(1,4):
 for name in (['base','head','stable'] if repeat!=2 else ['stable','head','base']):
  subprocess.run(['rust/target/debug/review-1119',str(path),str(P/(name+'.sql')),str(P/'keys.txt'),str(repeat)],check=True,timeout=300)
