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
nsets=0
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
v=sys.argv[1]; tool=root/(v+'swap');cli=pathlib.Path(sys.argv[2]);home=root/('h'+v);home.mkdir(mode=0o700)
env=dict(SQUEAL_RUNNER_HOST=os.environ['SQUEAL_RUNNER_HOST'],GIT_NO_REPLACE_OBJECTS='1',PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home))
def launch(db,b,wd,real):
 h=hashlib.sha256(b.read_bytes()).hexdigest()
 p=subprocess.Popen([tool,db,b,real,h],cwd=wd,env=env,stdout=subprocess.PIPE,stdin=subprocess.PIPE,text=True)
 line=p.stdout.readline();print(v,real,line.strip());assert line.startswith('CUT'),p.wait();return p
def release(p):
 text=p.communicate('go\n',timeout=25)[0];print(v,text.strip());assert not p.returncode

def demo():
 if v=='base':
  db=init();c=check(db,'unit','Case.ts');state(db,'A',c,'fail','current')
  db.execute('insert into test_files values (?,?,?,?,?,1,?)',('unit','Case.ts',obj(['Case.ts']),1,method,'A'))
  close(db,fixture([('unit','Case.ts')],['unit']))
 file=root/(v+'swap.db');shutil.copyfile(root/'seed.db',file)
 p=launch(file,root/'export.gz',root,'fixture')
 d=sqlite3.connect(file);state(d,'B',1,'fail','current');k=key('unit','Case.ts','hereunit',False)
 d.execute("insert into test_file_keys values ('B','unit','Case.ts',?,2,NULL)",(k,));d.execute("insert into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) values(1,?,'fail',2,'B',2,0,'late',3,4)",(k,));d.commit()
 d.execute("update known_states set validity='stale' where worktree_id='A'"); d.commit();release(p)
 print(v,'swap',d.execute("select key,value from meta where key like 'observed%'").fetchall(),d.execute("select refused,key from import_rekeys").fetchall(),d.execute('select outcome,key from results').fetchall());d.close()
 if v=='head':print('swap changed tables',compare('baseswap.db','headswap.db'))
 if v=='head':
  dbs=[sqlite3.connect(x+'swap.db') for x in ('base','head')];q='select * from results order by check_id,key';cs=[d.execute(q) for d in dbs];columns=[col[0] for col in cs[0].description];diffs=set()
  for a,b in itertools.zip_longest(*cs):
   assert a and b;changed={col:(x,y) for col,x,y in zip(columns,a,b) if x!=y};print('column comparison',a[columns.index('outcome')],changed);diffs.update(changed)
  for d in dbs:d.close()
  assert diffs=={'recorded_at','last_used_at'} and compare('baseswap.db','headswap.db')==['results']
demo()
def say(wd,*args):
 out=subprocess.run(args,cwd=wd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=60)
 print(v,wd.name,pathlib.Path(args[0]).name,' '.join(str(x) for x in args[1:]),out.returncode,out.stdout[:650]);return out.returncode
def git(wd,*args):assert say(wd,'git','-c','user.name=R','-c','user.email=r@example.org',*args)==0
def call(wd,*args):return say(wd,cli,*args)
def status(tag):
 d=sqlite3.connect(file);print(v,tag,'states',d.execute("select s.worktree_id,validity,outcome,origin_worktree,count(*) from known_states s join checks c on s.check_id=c.id where c.test_path='x.test.mjs' group by 1,2,3,4").fetchall(),'keys',d.execute("select worktree_id,key from test_file_keys where path='x.test.mjs'").fetchall(),'map',d.execute("select key,value from meta where key like 'observed%.app'").fetchall());d.close()
fromdir=home/'from';fromdir.mkdir();(fromdir/'node_modules').mkdir();git(fromdir,'init','-q')
(fromdir/'squeal.config.json').write_text(obj(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],coverage=dict(enabled=False),baseline=dict(onStart='lookup-only'))))
(fromdir/'runtime.mjs').write_text('export default 1;')
(fromdir/'x.test.mjs').write_text("""import {test} from 'node:test';import fs from 'node:fs';test('answer',async()=>{if(fs.existsSync(process.env.HOME+'/red'))throw Error('red');await import(['.','runtime.mjs'].join('/'));});""")
(fromdir/'y.test.mjs').write_text("import {test} from 'node:test';test('anchor',()=>{});")
git(fromdir,'add','.');git(fromdir,'commit','-qm','tests');b=home/'donor.gz'
try:
 assert call(fromdir,'start')==0;assert call(fromdir,'run','--all','--force','--wait','20000')==0
finally:call(fromdir,'stop')
assert call(fromdir,'export','--out',b)==0
print('donated',json.loads(gzip.decompress(b.read_bytes()))['testFiles'])
(home/'red').touch();a=home/'a';w=home/'w';peer=home/'b';git(home,'clone','-q',fromdir,a);git(a,'worktree','add','-q','--detach',w);git(a,'worktree','add','-q','--detach',peer)
for wd in [a,w,peer]:(wd/'node_modules').mkdir()
file=a/'.git/squeal/store.sqlite'
try:
 assert call(a,'start')==0;assert call(a,'run','--all','--force','--wait','20000')==1
 status('before');p=launch(file,b,w,'real')
 try:
  assert call(peer,'start')==0;assert call(peer,'run','--all','--force','--wait','20000')==1
  status('both');(a/'x.test.mjs').rename(a/'gone.mjs');call(a,'status','--wait','20000','y.test.mjs');call(a,'run','--all','--wait','20000');status('after removal')
 finally:release(p)
 status('imported');call(peer,'status','x.test.mjs');status('first sync');call(a,'stop');call(peer,'stop');call(peer,'start');call(peer,'status','--wait','20000','x.test.mjs');status('restart');call(peer,'run','--all','--force','--wait','20000');status('forced')
finally:
 call(a,'stop');call(peer,'stop')
