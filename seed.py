import sys,sqlite3,random,hashlib,os
from pathlib import Path
schema=Path('test/contracts/store/schema.sql').read_text().split('-- database: store.sqlite')[1].split('-- database:')[0]
def seed(path,n,files,size,seed,fuzz=False):
 rng=random.Random(seed)
 db=sqlite3.connect(path)
 db.executescript(schema+'\nPRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-32768;')
 key=lambda i: hashlib.sha256(f'{seed}-{i}'.encode()).hexdigest()
 trees=[key('t'+str(i))[:24] for i in range(31)]
 for i,t in enumerate(trees):
  if not fuzz: Path('/tmp/aging/'+t+'/.git').mkdir(parents=True,exist_ok=True)
  db.execute('INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,?,?,1)',(t,'/tmp/aging/'+t,'/tmp/aging',int(i < (rng.randrange(4) if fuzz else 1))))
 for i in range(files*size):
  db.execute('INSERT INTO checks VALUES (?,?,?,?,?,NULL,NULL,NULL,0,1)',(i,'test','p',f'{i//size}.ts',str(i)))
 for i in range(0,n,8):
  tree=trees[0] if not fuzz and (i < n//10 or i>=n-56) else rng.choice(trees[1:])
  run=key('r'+str(i))[:36]
  db.execute("INSERT INTO runs VALUES (?,?,1,'[]',NULL,'',?,?,'completed')",(run,tree,i,i))
  for j in range(i,min(i+8,n)):
   for k in range(size):
    if fuzz and rng.random()<.25: continue
    t=rng.choice(trees[:5]+['gone']) if fuzz else tree
    at=rng.randrange(10) if fuzz else j
    db.execute("INSERT INTO results VALUES (?,?,'pass',1,'test/path/file.test.ts',10,3,NULL,NULL,?,1,?,0,?,?,?)",((j%files)*size+k,key(j),t,'a'*40,run,at,at))
 for i,t in enumerate(trees):
  if not fuzz: Path('/tmp/aging/'+t+'/.git').mkdir(parents=True,exist_ok=True)
  for j in range(3 if fuzz else 1770):
   x=rng.randrange(n) if fuzz else (n-1-j%files if j<files else n+j)
   db.execute('INSERT INTO test_file_keys VALUES (?,?,?,?,1,NULL)',(t,'p',str(j),key(x)))
 db.commit(); db.close()
if __name__=='__main__': seed('/tmp/seed.db',20000,50,20,42)
if __name__=="__main__":
 for i in range(240): seed(f"/tmp/fuzz{i}.db",140+i%80,1+i%15,1+i%8,i,True)
