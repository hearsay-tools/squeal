import sqlite3,pathlib,random,json,subprocess,shutil,tempfile,hashlib,time,sys
P=pathlib.Path('.review-1119')
SCHEMA=pathlib.Path('test/contracts/store/schema.sql').read_text()
SQL={n:(P/(n+'.sql')).read_text() for n in ('base','head')}
CUTOFF=1000000

def schema(db,kind='store.sqlite'):
 part=SCHEMA.split('-- database: '+kind+'\n',1)[1].split('-- database:',1)[0]
 db.executescript(part)

def fill(db,seed,rows=None,wtrees=None,history=None,mode=None):
 rng=random.Random(seed)
 n=wtrees or rng.randint(2,12)
 mains=list(range(n)) if mode=='many-main' else ([0] if mode not in ('no-main',) else [])
 if mode is None: mains=rng.sample(range(n),rng.randint(0,n))
 db.executemany("INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,?,?,1)",[(f'w{i}',f'/fiction/{i}','/fiction',int(i in mains)) for i in range(n)])
 count=rows or rng.randint(50,350)
 checks=max(3,count//(history or 15))
 db.executemany("INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (?,'test','p','a',?,0,1)",[(i,f'check-{i}') for i in range(1,checks+1)])
 db.executemany("INSERT INTO runs(id,worktree_id,revision,test_files,started_at,ended_at,end_state) VALUES (?,?,1,'[]',?,?,?)",[(f'r{i}',f'w{i%n}',1,rng.choice([None,1,CUTOFF+1]),rng.choice([None,'completed','cancelled'])) for i in range(10)])
 db.executemany("INSERT INTO failure_texts(id,errors) VALUES (?,'[]')",[(f'f{i}',) for i in range(8)])
 db.executemany("INSERT INTO imports VALUES (?,'','',1)",[(f'i{i}',) for i in range(8)])
 data=[]
 seen=set()
 for i in range(count):
  check=1+i%checks
  key=f'k{i//checks:07}' if rows else f'k{rng.randrange(40):07}'
  if (check,key) in seen: continue
  seen.add((check,key))
  wt=f'w{rng.randrange(n+3)}'
  if i%29==0: wt='import:i0'
  if mode=='no-main': wt='w1'
  if mode=='many-main': wt='w0'
  at=rng.choice([1,1,1,CUTOFF-1,CUTOFF,CUTOFF+1]) if not rows else 1+i//checks
  outcome=rng.choice(['pass','fail','skip'])
  data.append((check,key,outcome,rng.random(),rng.choice([None,'a']),rng.choice([None,1]),rng.choice([None,'fp']),rng.choice([None,'f0','f1']),wt,rng.choice([None,'sha']),f'r{i%10}',at,at))
 db.executemany("INSERT INTO results(check_id,key,outcome,duration_ms,location_path,location_line,fingerprint,failure_id,worktree_id,revision,commit_sha,dirty,run_id,recorded_at,last_used_at) VALUES (?,?,?,?,?,?,?,?,?,1,?,0,?,?,?)",data)
 if not rows:
  # Guaranteed boundary, equal timestamp tie, no-main check, mixed-key worktrees, import, NULL live key.
  for check,key,wt,at in [(checks+1,'boundary','w1',CUTOFF),(checks+2,'tie-old','w0',1),(checks+2,'tie-new','w0',1),(checks+3,'shared','w0',1),(checks+4,'shared','w1',1),(checks+5,'no-main','removed',1),(checks+6,'imported','import:i1',1)]:
   db.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (?,?,'pass',1,?,1,0,'r0',?,1)",(check,key,wt,at))
  db.executemany("INSERT INTO test_file_keys(worktree_id,project,path,key,revision) VALUES (?,'p',?,?,1)",[(f'w{rng.randrange(n+3)}',f'path{i}',rng.choice([None,'shared',f'k{rng.randrange(40):07}'])) for i in range(10)])
 db.commit()

def keep(db):
 mains={r[0] for r in db.execute('SELECT id FROM worktrees WHERE is_main=1')}
 live={r[0] for r in db.execute('SELECT id FROM worktrees')}
 used={key for wt,key in db.execute('SELECT worktree_id,key FROM test_file_keys') if wt in live and key is not None}
 newest={}
 rows=list(db.execute('SELECT rowid,check_id,key,worktree_id,recorded_at FROM results'))
 for rid,c,k,w,t in rows:
  if w in mains and (c not in newest or (t,rid)>newest[c][0]): newest[c]=((t,rid),k)
 used.update(k for _,k in newest.values())
 used.update(k for _,_,k,_,at in rows if at>=CUTOFF)
 return used

def dump(db):
 tables=[r[0] for r in db.execute("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")]
 out={}
 for t in tables:
  no_rowid='WITHOUT ROWID' in db.execute('SELECT sql FROM sqlite_schema WHERE name=?',(t,)).fetchone()[0]
  out[t]=sorted(db.execute(('SELECT *' if no_rowid else 'SELECT rowid,*')+' FROM "'+t+'"').fetchall(),key=repr)
 return out

def equivalent():
 with tempfile.TemporaryDirectory() as td:
  td=pathlib.Path(td)
  total=0
  for seed in range(1000):
   src=td/'source.sqlite'
   if src.exists(): src.unlink()
   db=sqlite3.connect(src);schema(db);fill(db,seed)
   expected=keep(db)
   before=dump(db);db.close()
   dumps=[];numbers=[]
   for name in ('base','head'):
    dest=td/(name+'.sqlite')
    shutil.copyfile(src,dest)
    d=sqlite3.connect(dest)
    keys=[r[0] for r in d.execute('SELECT DISTINCT key FROM results ORDER BY key')]
    due=[k for k in keys if d.execute(SQL[name],(CUTOFF,'[]',k)).fetchone()[0]]
    assert set(due)==set(keys)-expected,(seed,name,'oracle mismatch')
    d.executemany('DELETE FROM results WHERE key=?',[(k,) for k in due]);d.commit()
    snapshot=dump(d)
    # Every unchanged table and rowid, as well as result rows, is compared.
    for t,rs in before.items():
     if t!='results': assert snapshot[t]==rs,(seed,t)
    second=[k for (k,) in d.execute('SELECT DISTINCT key FROM results') if d.execute(SQL[name],(CUTOFF,'[]',k)).fetchone()[0]]
    assert second==[],(seed,name,'not idempotent',second)
    dumps.append(snapshot);numbers.append([len(before['results']),len(snapshot['results']),len(due),len(second)])
    if seed in (0,1,999): print(json.dumps({'kind':'same-rows','seed':seed,'variant':name,'counts':numbers[-1],'raw_results':snapshot['results'][:6]}),flush=True)
    d.close();dest.unlink()
   assert dumps[0]==dumps[1],seed
   total+=numbers[0][0]-numbers[0][1]
  print(json.dumps({'kind':'same-rows-summary','stores':1000,'mismatches':0,'oracle_mismatches':0,'second_pass_removed':0,'removed_results':total,'sqlite':sqlite3.sqlite_version}),flush=True)

if __name__=='__main__':equivalent()
