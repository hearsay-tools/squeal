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
def digest(t):return hashlib.sha256(t.encode()).hexdigest()
def sig(p,names,changed=None,env='hereunit'):
 ps=sorted(set(names),key=lambda x:x.encode('utf-16be'));h=digest(obj(ps))[:32]
 k=digest(obj(['squeal-check-key/2',env,'unit',p,''])+'\0'+''.join(x+'\0'+('c' if x==changed else 'b')*40+'\0' for x in ps));return h,k
P='t.ts';I='imp.js';R='run.json';N='é.json';X='new.js'
def feed(db,own,observed):
 db.execute('delete from own');db.executemany('insert into own values(?,?)',[(p,' '.join(lst)) for p,lst in own.items() if lst is not None]);db.execute("delete from meta where key='observed.unit'")
 if observed is not None:db.execute("insert into meta values('observed.unit',?)",[obj(observed)])
 db.commit()
def create(name,own,observed,require=False):
 db=fresh('move-'+name);db.execute('create table own(path text,inputs text)');feed(db,own,observed);b=fixture([('unit',p) for p in own],[])
 for f,r in zip(b['testFiles'],b['results']):
  p=f['path'];lst=sorted([p]+([I] if require else []));f['closure']['paths']=lst;f['observed']={};f['key']=r['key']=sig(p,lst,None,'ciunit')[1];r['outcome']='pass'
 close(db,b)
def invoke(v,mode='next'):
 return int(subprocess.check_output([root/v,'move',v+'.db','source','export.gz',mode],text=True).splitlines()[0])
def start(v,n=1):
 shutil.copyfile('seed.db',v+'.db');assert invoke(v,'initial')==n;return sqlite3.connect(v+'.db')
def row(db,p=P):return db.execute('select list,key,refused from import_rekeys where path=?',[p]).fetchone()
def verify(db,p,whole,ref=None):
 actual=row(db,p)
 if ref=='unlisted':return actual==('',None,ref)
 h,k=sig(p,whole);expect=(h,None if ref else k,ref)
 if actual!=expect:return False
 if ref:return True
 assert db.execute('select results.outcome from results join checks on checks.id=results.check_id where test_path=? and key=?',[p,k]).fetchall()==[('pass',)]
 for x in whole:
  altered=sig(p,whole,x)[1];assert altered!=k and not db.execute('select 1 from results where key=?',[altered]).fetchall()
 return True
for name,o0,r0,o1,r1,due,required,missing in [
 ('add-import',[P,I],[R],[P,I,X],[R],1,0,0),('drop-import',[P,I],[R],[P],[R],1,0,0),('first-observation',[P,I],None,[P,I],[R],1,0,0),('another-observation',[P,I],[R],[P,I],[R,N],1,0,0),('exchange',[P,I],[R],[P,I],[N],1,0,0),('empty',[P,I],[R],[P,I],[],1,0,0),('removed',[P,I],[R],[P,I],None,1,0,0),('file-only',[],None,[],None,0,0,0),('own-no-self',[I],[R],[I],[R],0,0,0),('self-explicit',[I],[R],[I,P],[R],0,0,0),('self-omitted',[P,I],[R],[I],[R],0,0,0),('unchanged',[P,I],[R],[I,P,I],[R,R],0,0,0),('masked',[I,P],[R],[P,I,R],None,0,0,0),('missing-then-listed',None,[R],[P,I],[R],1,0,0),('wait',[P,I],[R],None,[R],0,0,0),('missing-export-input',[P,I],[R],[P],[R],1,1,1),('restored-export-input',[P],[R],[P,I],[R],1,1,0),('newly-observed-import',[P,I],[],[P],[I],0,0,0)]:
 def obs(r):return {P:r,'outside.ts':['foo']} if r is not None else None
 create(name,{P:o0},obs(r0),required);runs=[]
 for v in ['base','head']:
  db=start(v);before=row(db);assert verify(db,P,[P]+(o0 or [])+(r0 or []),'unlisted' if o0 is None else 'list' if required and I not in o0 else None),(name,v,before)
  feed(db,{P:o1},obs(r1));whole=[P]+(o1 or [])+(r1 or [])
  if name=='exchange' and v=='head':
   assert invoke(v,'plant')==0 and not verify(db,P,whole);print('planted skipped observation replacement caught by stored list/key mismatch',row(db),sig(P,whole))
  n=invoke(v);runs.append(n);after=row(db)
  if v=='head':assert n==due,(name,n,due)
  ok=after==before if o1 is None else verify(db,P,whole,'list' if missing else None)
  print(name,v,n,'stored-ok',ok,'refused',after[2]);assert ok or v=='base';db.close()
 print('pair',name,'base,head',runs);os.chdir(root)
for in_export in [True,False]:
 own={f't{i}.ts':[f't{i}.ts',I] for i in range(40)};observed={p:[R] for p in own};p='mover.ts'
 if in_export:own[p]=[p,'old.js']
 create(str(in_export),own,observed)
 for v in ['base','head']:
  db=start(v,len(own));runs=[]
  for i in range(10):
   moved={**own,p:[p,'old.js' if i%2 else X]};feed(db,moved,observed);runs.append(invoke(v));assert all(verify(db,f,moved[f]+observed.get(f,[])) for f in own)
  print('ten changes, mover exported?',in_export,v,'take calls',sum(n>0 for n in runs),'file takes',sum(runs),runs);assert sum(runs)==(400 if v=='base' else 0)+10*int(in_export);db.close()
 os.chdir(root)
