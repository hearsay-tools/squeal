import os,sqlite3,time,shutil,json,subprocess as sp,hashlib,contextlib,concurrent.futures as cf
from pathlib import Path as P
T=P(os.environ['TMPDIR']); root=P.cwd(); main=T/'tree'; main.mkdir()
V='test/v.test.js'; N='nt/n.test.mjs'; P1='py/tests/test_one.py'; V2='test/other.test.js'; N2='nt/m.test.mjs'
shared='src/shared.mjs'; x='src/x.mjs'; core='py/app/core.py'; ign='node_modules/\n__pycache__/\n.pytest_cache/\nhidden/\n'; lock='package-lock.json'; cfg='squeal.config.json'; vcfg='vitest.config.mjs'
js=lambda n:f'export default {n};\n'; py=lambda n:f'n = {n}\n'; vconf=lambda n:f'export default {{define:{{__CONF__:"{n}"}},test:{{cache:false,include:["test/*.test.js"]}}}};\n'
vit=lambda f:f'''import {{expect,test}} from 'vitest';import n from '../{f}';test('even',()=>expect(n%2+__CONF__%2).toBe(0));\n'''
node=lambda f:f'''import {{test}} from 'node:test';import n from '../{f}';import assert from 'node:assert';test('even',()=>assert.equal(n%2,0));\n'''
policy=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False),nodeTest=[dict(name='nt',include=['nt/*.test.mjs'])],pytest=[dict(name='py',cwd='py',python=str(T/'venv/bin/python'),include=['tests/test_*.py'])])
files={'.gitignore':ign,'package.json':'{"type":"module","name":"sample","private":true}',lock:'{"lockfileVersion":3}',cfg:json.dumps(policy),vcfg:vconf(2),shared:js(2),x:js(4),V:vit(shared),N:node(shared),V2:vit(x),N2:node(x),'py/pyproject.toml':'[project]\nname="tiny"\nversion="0"\n[tool.pytest.ini_options]\npythonpath=["."]\ntestpaths=["tests"]\n','py/app/__init__.py':'',core:py(2),P1:'from app.core import n\ndef test_one():\n    assert n%2==0\n'}
def put(tree,f,data):
    p=tree/f; p.parent.mkdir(parents=True,exist_ok=True); p.write_text(data)
for f,v in files.items():put(main,f,v)
def git(d,*args):sp.run(['git',*args],cwd=d,check=True,env=dict(GIT_NO_REPLACE_OBJECTS='1',PATH='/usr/bin:/bin',HOME=str(T)))
git(main,'init','-q','-b','main');git(main,'add','.');git(main,'-c','user.name=probe','-c','user.email=test@example.org','commit','-qm','seed')
# A distinct node_modules per tree. One immutable Vitest installation.
(main/'node_modules').mkdir();(main/'node_modules/vitest').symlink_to(root/'node_modules/vitest',target_is_directory=True)
steps=[('initial',''),(shared,js(3)),(shared,js(6)),(x,js(7)),(x,js(8)),(core,py(113)),(core,py(2020)),('src/z.mjs',js(10)),('rename','src/z.mjs:src/Å.mjs'),('src/Å.mjs',js(11)),(V2,vit('src/Å.mjs')),(N2,node('src/Å.mjs')),('src/Å.mjs',js(13)),('src/Å.mjs',js(14)),(V2,vit(x)),(N2,node(x)),('unlink','src/Å.mjs'),('unlink','src/Å.mjs'),('nt/extra.test.mjs',node(shared)),('rename','nt/extra.test.mjs:nt/more.test.mjs'),('unlink','nt/more.test.mjs'),('data/token','a'),(cfg,json.dumps({**policy,'inputs':['data/**']})),('data/token','b'),(cfg,json.dumps(policy)),(lock,'{"lockfileVersion":3,"name":"sample"}'),('.gitignore',ign+'output/\n'),('output/a','ignored'),('.gitignore',ign),(vcfg,vconf(3)),(vcfg,vconf(4)),('link','alias:src'),('link','chain:alias'),('link','hidden/inner:../src'),('alias2/z.mjs',js(6)),(shared,js(15)),('unlink','alias'),('unlink','hidden/inner'),('unlink','chain'),(shared,js(16)),('nest/a.mjs',js(32)),(V2,vit("nest/a.mjs")),("init","nest"),('nest/b.mjs',js(18)),('nest/a.mjs',js(24)),('movegit','nest'),('unlink','nest/b.mjs'),(V2,vit(x)),("unlink","nest/a.mjs"),('src/unused','file'),('folder','src/unused'),('src/unused/a','x'),('restart',''),(V2,vit(shared)),(shared,js(27)),(shared,js(28))]
class Side:
    def __init__(self,id,binary,cold=False):
        self.id=id; self.d=T/id; self.d.mkdir(); self.w=self.d/'w'; self.cli=T/binary/'squeal'; self.db=self.w/'.git/squeal/store.sqlite'
        self.env=dict(GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',LANG='C.UTF-8',PATH=f"{P(shutil.which('node')).parent}:/usr/bin:/bin",SQUEAL_RUNNER_HOST=str(root/'plugins/claude-code/dist/cli/squeal.mjs'),PYTHONDONTWRITEBYTECODE='1')
        for k,f in [('HOME','h'),('XDG_RUNTIME_DIR','r'),('TMPDIR','t')]:
            (self.d/f).mkdir(mode=0o700);self.env[k]=str(self.d/f)
        if not cold:shutil.copytree(main,self.w,symlinks=True)
    def call(self,*args):
        p=sp.run([self.cli,*args],cwd=self.w,env=self.env,timeout=100,capture_output=True,text=True)
        if p.returncode not in ([0,1] if args[0]=='status' else [0]):print('EXIT',self.id,args,p.returncode,p.stdout[-1500:],p.stderr[-800:])
        return p
    def mutate(self,n,act,val):
        w=self.w
        if act=='restart':self.stop();self.start()
        elif act=='unlink':(w/val).unlink()
        elif act=='folder':(w/val).unlink();(w/val).mkdir()
        elif act=='rename':f,to=val.split(':');(w/f).rename(w/to)
        elif act=='link':
            f,to=val.split(':');(w/f).parent.mkdir(exist_ok=True);(w/f).symlink_to(to)
        elif act=='init':git(w/val,'init','-q')
        elif act=='movegit':(w/val/'.git').rename(self.d/'saved')
        elif act!='initial':put(w,act,val)
    def start(self):
        p=self.call('start');assert p.returncode==0,(self.id,p.stdout,p.stderr)
    def stop(self):
        p=self.call('stop');assert p.returncode==0,(self.id,p.stdout,p.stderr)
    def read(self):return contextlib.closing(sqlite3.connect(f'file:{self.db}?mode=ro',uri=True))
    def snap(self):
        with self.read() as db:
            db.execute('BEGIN')
            keys={(p,f):(k,pending) for p,f,k,pending in db.execute('select project,path,key,pending from test_file_keys')}
            states=list(db.execute("select c.project,c.test_path,c.kind,c.full_name,s.outcome from checks c join known_states s on s.check_id=c.id where s.validity='current' order by 1,2,3,4,5"))
            return keys,states
    def wait(self):
        paths=sorted(str(p.relative_to(self.w)) for d,ptr in [('test','*.test.js'),('nt','*.test.mjs'),('py/tests','test_*.py')] for p in (self.w/d).glob(ptr))
        p=self.call('status','--wait','20000',*paths)
        deadline=time.monotonic()+4
        while True:
            keys,states=self.snap()
            if set(paths)=={f for _,f in keys}=={f for _,f,_,_,_ in states} and all(k and not pending for k,pending in keys.values()):break
            if time.monotonic()>deadline:
                print('UNSETTLED',self.id,keys,states,p.stdout[-1800:],p.stderr[-1000:],self.call('status','--full').stdout[-1400:]);break
            time.sleep(.15)
        return keys,states,p.returncode
    def cold(self,c):
        # Reproduce the same disk (including the original index), not any store, result, walk or key.
        def ignore(folder,ls):return {'squeal'} if P(folder)==self.w/'.git' else {'.pytest_cache','__pycache__','.vite','.vite-temp'}
        shutil.copytree(self.w,c.w,symlinks=True,dirs_exist_ok=True,ignore=ignore)
        for f in files:
            if not (self.w/f).exists() and (c.w/f).exists():(c.w/f).unlink()
        c.db.parent.mkdir(exist_ok=True,mode=0o700)
        with self.read() as src,contextlib.closing(sqlite3.connect(c.db)) as dest:
            src.execute('BEGIN')
            dest.executescript("pragma page_size=4096; pragma auto_vacuum=incremental; pragma journal_mode=wal; pragma foreign_keys=1;")
            for sql, in src.execute("select sql from sqlite_schema where sql is not null and name not like 'sqlite_%' order by type!='table'"): dest.execute(sql)
            dest.execute('pragma user_version=1');dest.executemany('insert into meta(key,value) values (?,?)',src.execute("select key,value from meta where key like 'observed%' or key like 'globListings%' or key like 'dev.inventory.recursive.%'"));dest.commit()
        c.start()
        try:return c.wait()
        finally:c.stop()
a,b=Side('a','base'),Side('b','head'); data=[];diff=0
try:
    with cf.ThreadPoolExecutor(2) as pool:
        list(pool.map(lambda s:s.start(),[a,b]))
        for n,(act,val) in enumerate(steps):
            print('BEGIN',n,act,val if act in ['link','rename','unlink'] else '')
            for side in [a,b]:side.mutate(n,act,val)
            time.sleep(.55)
            x,y=pool.map(lambda s:s.wait(),[a,b]); c=Side('c'+str(n),'base',True)
            if n==0:print('WARM',x,y)
            z=a.cold(c)
            row=[(sorted((p,f,k,w) for (p,f),(k,w) in keys.items()),states,exitcode) for keys,states,exitcode in (x,y,z)]
            data.append(row); (T/'B.json').write_text(json.dumps(data,ensure_ascii=False))
            print('STEP',n,act,'files',len(x[0]),'current',len(x[1]),'exit',[p[2] for p in row],'fail',[s[1] for s in x[1] if s[-1]=='fail'],'match',x==y,y==z)
            if n==0:print('FIRST',row[0]);assert all(len(p[0])==5 and len(p[1])>=5 for p in row)
            if x!=y or x!=z or x[2] not in [0,1]:
                diff+=1
                for label,obs in [('HEAD',y),('COLD',z)]:
                    for k in sorted(x[0].keys()|obs[0].keys()):
                        if x[0].get(k)!=obs[0].get(k):print('KEY',n,label,k,x[0].get(k),obs[0].get(k))
                    if x[1]!=obs[1]: print('STATE',n,label,x[1],obs[1])
finally:
    a.stop();b.stop()
print('FINISHED',len(data),'differences',diff)
