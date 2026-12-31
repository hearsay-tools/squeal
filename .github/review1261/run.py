import sys,sqlite3,os,shutil,hashlib,random,json,subprocess,gzip,itertools,re,collections,pathlib
root=pathlib.Path(os.environ['TMPDIR']);os.chdir(root)
schema=(root/'schema.sql').read_text().split('\n-- database: ')[1].split('\n',1)[1]
method='static imports plus declared inputs'
projects=['unit','Web','web','']
paths=['Case.ts','case.ts',"O'Reilly \"É\".ts",'汉字 💻.test.ts','dir/with spaces.ts','e\u0301.ts','é.ts','a%_[].ts']+[f't/{i}.test.ts' for i in range(24)]
def obj(s):return json.dumps(s,ensure_ascii=False,separators=(',',':'))
def key(proj,p,env,obs):
 parts=obj(['squeal-check-key/2',env,proj,p,''])+'\0'
 for x in sorted([p]+(['runtime.js'] if obs else []),key=lambda x:x.encode('utf-16be')):
  parts+=x+'\0'+('a' if x=='runtime.js' else 'b')*40+'\0'
 return hashlib.sha256(parts.encode()).hexdigest()
def descriptor(pr):return dict(keyFormat=21,project=pr,runnerName='vitest',runnerVersion='4.1.10',adapterVersion='7',nodeVersion='v24.22.1',platform='linux',arch='x64',installedDependencies='deps',env=dict(names=[],hash='none'),config={},files=[],ci=False,browser=False)
def fixture(files,startup,foreign=False):
 b=dict(format='squeal-results/1',header=dict(keyFormat=21,createdAt=1,dirty=False,commit=('f' if foreign else 'a')*40,squealVersion='0.1.812',source=dict(kind='github',repository='other/repo' if foreign else 'demo/unit')),testFiles=[],results=[],observedStartup=[dict(project=pr,paths=['setup.js']) for pr in startup],environments=[dict(project=pr,hash='ci'+pr,descriptor=descriptor(pr)) for pr in sorted(set(pr for pr,p in files))])
 for i,(pr,p) in enumerate(files):
  obs=i%3!=1; k=key(pr,p,'ci'+pr,obs)
  b['testFiles'].append(dict(project=pr,path=p,key=k,closure=dict(paths=sorted([p]+(['runtime.js'] if obs else []),key=lambda x:x.encode('utf-16be')),method=method,complete=True),observed={m:['runtime.js'] for m in ['observed','observedDirect','observedModules']} if obs else {}))
  b['results'].append(dict(project=pr,testPath=p,key=k,kind='file',fullName=None,location=None,outcome='pass' if i%7!=4 else 'skip',durationMs=2.5))
 return b
def init():
 db=sqlite3.connect('seed.db'); db.executescript(schema);db.execute('pragma journal_mode=wal')
 for pr in projects:
  db.execute('insert into environments values (?,?,1)',('here'+pr,obj(descriptor(pr))))
  db.execute('insert into worktree_environment_hashes values (?,?,?,1)',('w',pr,'here'+pr))
 return db
def check(db,pr,p,test=False):
 return db.execute('insert into checks(project,test_path,kind,full_name,templated,first_seen_at) values(?,?,?,?,0,1)',(pr,p,'test' if test else 'file','t' if test else '')).lastrowid
def state(db,w,c,outcome,validity): db.execute('insert into known_states(worktree_id,check_id,outcome,validity) values(?,?,?,?)',(w,c,outcome,validity))
def close(db,b):
 db.commit();db.close();pathlib.Path('export.gz').write_bytes(gzip.compress(obj(b).encode(),mtime=0))
def fresh(name):os.mkdir(name);os.chdir(name);return init()
def run(v,mode,change='none'):
 target=v+mode+'.db';shutil.copyfile('seed.db',target)
 s=subprocess.check_output([root/v,mode,target,root/(v+'.source'),'export.gz',change],text=True).strip()
 return s,target
stats=collections.Counter();tot=collections.Counter();nsets=0
# SQLite chooses fresh random bytes for closure and worktree invalidation tokens. Check their changes and format too.
def compare(a,b):
 global nsets
 dbs=[sqlite3.connect(x) for x in [a,b,'seed.db']]; diffs=[]
 tables=[list(d.execute("select name from sqlite_schema where type='table' order by name")) for d in dbs];assert tables[0]==tables[1]==tables[2]
 for t, in tables[0]:
  q=f'select * from "{t}"'; n=len(dbs[0].execute(q).description); order=','.join(str(i+1) for i in range(n));
  if t=='meta':
   rows=[dict(d.execute(q)) for d in dbs];
   for k in set(rows[0])|set(rows[1]):
    if k=='closure-writes' or k.startswith('states-marker.'):
     for m in rows[:2]:
      if k in m and rows[2].get(k)!=m[k]:
       assert re.fullmatch('[a-f0-9]{16}',m[k]);m[k]='NEW-NONCE'
   if rows[0]!=rows[1]:diffs.append(t)
  else:
   one,two=[d.execute(q+' order by '+order) for d in dbs[:2]]
   if any(x!=y for x,y in itertools.zip_longest(one,two)):diffs.append(t)
  nsets+=1
 for d in dbs:d.close()
 return diffs
def pair(mode,change='none'):
 x,a=run('base',mode,change);y,b=run('head',mode,change)
 diff=compare(a,b);assert not diff,(os.getcwd(),mode,diff)
 if change!='other.sql':assert x==y,(x,y)
 if mode=='dry':assert not compare(b,'seed.db')
 d=sqlite3.connect(b);stats[mode]+=1
 tot.update(dict(d.execute("select coalesce(refused,'rekeyed'),count(*) from import_rekeys group by refused")))
 if mode=='queued' and change.endswith('.sql'):
  print('race',change,x,y,'current failures',d.execute("select count(*) from known_states where validity='current' and outcome='fail'").fetchone()[0], 'placement', d.execute('select refused from import_rekeys order by path limit 2').fetchall())
  if change in ['run.sql','peer.sql','edit.sql','map.sql']:assert x==y=='steps=2'
  if change in ['run.sql','peer.sql']:
   assert not d.execute("select 1 from meta where key='observed.unit' and json_type(value,'$.\"Case.ts\"') is not null").fetchall()
   assert d.execute("select refused from import_rekeys where path='Case.ts'").fetchone()==('list',)
   assert d.execute("select outcome from results join test_file_keys using(key) where path='Case.ts'").fetchall()==[('fail',)]
  if change=='other.sql':assert not d.execute("select 1 from meta where key='observedStartup.unit'").fetchall()
 d.close();return b
for i in range(24):
 db=fresh('random'+str(i)); r=random.Random(126100+i);files=[]
 for pr in projects:
  for j,p in enumerate(paths):
   if j<8 or (j!=31 and r.randrange(2)):files.append((pr,p))
   if j==0 or r.randrange(4)==0:continue
   c=check(db,pr,p); cs=[c,check(db,pr,p,True)] if r.randrange(2) else [c]
   for cid in cs:
    for w in ['w','x','y','orphan','w"雪']:
     if r.randrange(3)==0:state(db,w,cid,r.choice(['pass','fail','skip']),r.choice(['stale','pending','current']))
   if j%9==0:db.execute('insert into test_files values (?,?,?,?,?,1,?)',(pr,p,obj([p]),1,method,'local'))
   if j==7:
    db.execute("insert into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) values(?,?,'fail',2,'w',2,0,'run',3,4)",(c,key(pr,p,'ci'+pr,True)))
  db.execute('insert into meta values (?,?)',('observed.'+pr,obj({paths[3]:['mine.ts'],'not-in-export':['only']})))
 r.shuffle(files);close(db,fixture(files,projects+['absent']));pair('queued');pair('cli');
 if i<3:pair('dry')
 os.chdir(root)
print('random seeds 126100..126123',stats,tot,'tables checked',nsets)
for name in ['empty','startup','foreign','new','many']:
 db=fresh(name)
 if name!='new':state(db,'unregistered',check(db,'unit','other.ts'),'fail','current')
 files=[] if name in ['empty','startup'] else [('unit',p) for p in paths]
 if name=='many':
  files=[('unit',f'{i}.ts') for i in range(33001)]
  for i in [0,499,500,999,1000,32766,32767,33000]:state(db,'last',check(db,'unit',f'{i}.ts'),'fail','current')
 close(db,fixture(files,[] if name=='empty' else ['unit','web'],name=='foreign'))
 change='foreign' if name=='foreign' else 'none'
 for m in ['queued','cli']:
  b=pair(m,change);d=sqlite3.connect(b);print(name,m,'files',len(files),'results',d.execute('select count(*) from results').fetchone()[0], 'startup', d.execute("select key from meta where key like 'observedStartup.%'").fetchall());d.close()
 os.chdir(root)
for name in ['run','peer','edit','map','other','startup-only','held']:
 db=fresh(name);cid=check(db,'unit','Case.ts');other=check(db,'unit','outside.ts');k=key('unit','Case.ts','hereunit',False)
 files=[('unit','Case.ts'),('unit','case.ts'),('unit','other2.ts')];state(db,'w',cid,'fail','current' if name=='edit' else 'stale')
 if name=='startup-only':files=[]
 owner='peer' if name=='peer' else 'w'
 sql=f"""INSERT OR REPLACE INTO known_states(worktree_id,check_id,outcome,validity) VALUES('{owner}',1,'fail','current');
 INSERT INTO test_file_keys VALUES('{owner}','unit','Case.ts','{k}',2,NULL);
 INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES(1,'{k}','fail',2,'{owner}',2,0,'late',3,4);"""
 if name=='held':sql=sql.replace(k,key('unit','Case.ts','ciunit',True))
 if name=='edit':sql="UPDATE known_states SET validity='stale' WHERE check_id=1;"
 if name=='map':sql="INSERT INTO meta VALUES('observed.unit','{\"Case.ts\":[\"local.ts\"]}');"
 if name in ['other','startup-only']:sql="INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES('z',2,'pass','current');"
 change=name+'.sql';pathlib.Path(change).write_text(sql);close(db,fixture(files,['unit']));b=pair('queued',change)
 if name=='held':
  d=sqlite3.connect(b);assert d.execute('select outcome from results where check_id=1').fetchall()==[('fail',)];d.close()
 if name=='run':
  _,fault=run('head','fault',change);diff=compare(b,fault);d=sqlite3.connect(fault)
  bad=d.execute("select results.outcome, import_rekeys.refused from import_rekeys join results using(key) where path='Case.ts'").fetchall(); d.close()
  print('planted stale admission',diff,'new pass at rekey',bad);assert 'results' in diff and bad==[('pass',None)]
  shutil.copyfile(b,'bad.db');d=sqlite3.connect('bad.db');d.execute("update results set outcome='pass' where run_id='late'");d.commit();d.close();assert compare(b,'bad.db')==['results'];print('planted overwrite caught')
 os.chdir(root)
print('MATCH',stats,tot,'compared table pairs including controls',nsets)
db=fresh('timing');db.executemany("insert into checks(id,kind,project,test_path,full_name,templated,first_seen_at) values (?,'file','unit',?,'',0,1)",((i,f'file{i}.ts') for i in range(1,20001)))
for i in range(12):db.execute("insert into known_states(worktree_id,check_id,outcome,validity) select ?,id,'pass',case when id%2=0 then 'current' else 'stale' end from checks",(f'holder{i}',))
close(db,fixture([('unit',f'file{i}.ts') for i in range(1,65)],['unit']))
for v in ['base','head']:print(v,run(v,'perf')[0])
