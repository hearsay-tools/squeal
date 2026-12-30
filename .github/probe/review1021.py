import sys,os,subprocess as sp,sqlite3,json,tempfile,pathlib,time,traceback
P=pathlib.Path
T=P(os.environ['TMPDIR']); mode=sys.argv[1]; jest=mode=='jest'
runner='jest' if jest else 'vitest'
lib=((P(os.environ['JEST']) if jest else P.cwd())/'node_modules'/runner).resolve(strict=True)
entry=lambda k:(P.cwd()/'stable/plugins/claude-code' if k=='stable' else T/'kits'/k)/'dist/cli/squeal.mjs'
pre="const fs=require('node:fs'),path=require('node:path'),{execFileSync}=require('node:child_process');" if jest else "import {test} from 'vitest';import fs from 'node:fs'; import path from 'node:path'; import {execFileSync} from 'node:child_process';"
suffix='.test.cjs' if jest else '.test.mjs'
KIND={'control':'true','exists':"fs.existsSync('.git')",'kind':"!!fs.statSync('.git')",'child':"!!execFileSync('git',['rev-parse','HEAD'])",'top':"fs.readdirSync('.').includes('.git')"}
WALK='''let d=path.resolve('a/b');while(d!==path.dirname(d)&&!fs.existsSync(path.join(d,'.git')))d=path.dirname(d);
let dir=path.join(d,'.git');if(fs.statSync(dir).isFile())dir=path.resolve(d,fs.readFileSync(dir,'utf8').trim().slice(8));
const head=fs.readFileSync(path.join(dir,'HEAD'),'utf8').trim();'''
LOOK={'walk':"head!=='ref: refs/heads/bad'",'pointer':"fs.readFileSync('.git','utf8').startsWith('gitdir: ')",'real':"!!fs.realpathSync('.git')"}
FACTS={'ref':"fs.readFileSync('.git/'+head.slice(5),'utf8').trim()===init",'command':"execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim()===init",'logs':"!fs.readFileSync('.git/logs/HEAD','utf8').includes('second')",'config':"fs.readFileSync('.git/config','utf8').includes('allowed = yes')",'index':"fs.readFileSync('.git/index').readUInt32BE(4)===2",'listed':"!fs.readdirSync('.git').includes('packed-refs')",'packed':"!fs.existsSync('.git/packed-refs')",'branch':"head==='ref: refs/heads/main'",'only-list':"!fs.readdirSync('.git').includes('packed-refs')",'only-child':"execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim()===init"}
class Suite:
 def __init__(self,ops):
    self.h=h=P(tempfile.mkdtemp(dir=T,prefix='rv-')); self.ops=ops
    self.env=dict(HOME=str(h),PATH=os.environ['PATH'],TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    for sub in ['tmp','main','runs','main/a/b']: (h/sub).mkdir(parents=True)
    self.r=self.main=h/'main'; self.db=self.main/'.git/squeal/store.sqlite'; self.git('init','-q','-b','main'); self.git('config','test.allowed','yes')
    def W(n,t): (self.main/n).write_text(t)
    W('a/b/kept','abc'); W('.gitignore','node_modules\n');W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('package-lock.json','{"name":"w","lockfileVersion":3,"requires":true,"packages":{"":{"name":"w","version":"1.0.0"}}}')
    config=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))
    if jest:
        config['jest']=[dict(name='kit',config='jest.config.cjs')];W('jest.config.cjs',"module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.cjs']};")
    else: W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
    W('squeal.config.json',json.dumps(config))
    for n,expr in ops.items():
        walk=WALK if n in ['walk','branch','ref'] else "fs.statSync('.git');" if n in FACTS and not n.startswith('only-') else ''
        init="const init=fs.readFileSync("+json.dumps(str(h/'init'))+",'utf8').trim();" if 'init' in expr else ''
        W(n+suffix, pre+"\ntest('assertion',()=>{fs.appendFileSync("+json.dumps(str(h/'runs'/n))+",'x');"+walk+init+"if(!("+expr+"))throw Error('wrong-"+n+"');});\n")
    self.git('add','-A'); self.git('commit','-qm','initial'); (h/'init').write_text(self.git('rev-parse','HEAD')); self.install(); self.baseline=self.count()
 def install(self):
    (self.r/'node_modules').mkdir(); (self.r/'node_modules'/runner).symlink_to(lib)
 def git(self,*a): return sp.check_output(['git',*a],env=self.env,cwd=self.r,text=True).strip()
 def tree(self,b):
    self.r=self.main; self.git('worktree','add','-q','-b',b,self.h/b);self.r=self.h/b;self.install()
 def call(self,*args):
    c=sp.run([*self.cmd,*args],cwd=self.r,env=self.env,capture_output=True,text=True,timeout=125,stdin=sp.DEVNULL)
    out=(c.stdout+c.stderr).strip(); print('CLI',self.k,self.r.name,*args,'exit',c.returncode,out[:900] if c.returncode else out[:185]);return c.returncode
 def start(self,k):
    self.k=k; self.env['SQUEAL_RUNNER_HOST']=str(entry(k)); self.cmd=['node',str(entry(k))] if k=='stable' else [str(T/'kits'/k/'squeal')]; self.call('start')
 def stop(self): self.call('stop');time.sleep(1)
 def count(self): return {n:p.stat().st_size if (p:=self.h/'runs'/n).exists() else 0 for n in self.ops}
 def sample(self,label,force=False):
    rc=self.call('run','--all',*(['--force'] if force else []),'--wait','65000');time.sleep(1)
    end=self.count();delta={n:end[n]-self.baseline[n] for n in end};self.baseline=end
    print('SAMPLE',self.k,label,'exit',rc,'total',sum(delta.values()),'histogram',{x:list(delta.values()).count(x) for x in set(delta.values())})
    with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
        keys={f.split('.')[0]:k for f,k in db.execute('select path,key from test_file_keys join worktrees on worktree_id=id where root=?',(str(self.r),))}
        rows=list(db.execute("select test_path,kind,outcome,validity from known_states s join checks c on s.check_id=c.id join worktrees w on w.id=s.worktree_id where root=? and kind='test'",(str(self.r),)))
        if len(end)<40: print('OBS',db.execute("select value from meta where key like 'observed.%'").fetchall())
    print('STATES',len(rows),[(p,o,v) for p,k,o,v in rows if len(end)<40 or o!='pass' or v!='current'][:18]);print('ROWS',[(n,delta[n],keys.get(n,'?')) for n in end]);return keys,delta,rc

def facts(k):
 s=Suite({**FACTS,'control':'true'}); s.start(k)
 try:
    s.sample('first');print('original',s.git('rev-parse','HEAD'))
    s.git('commit','--allow-empty','-qm','second');print('next',s.git('rev-parse','HEAD')); s.git('config','test.allowed','no');s.git('update-index','--index-version=4')
    print('index',int.from_bytes((s.r/'.git/index').read_bytes()[4:8],'big'));s.sample('commit-config-index');s.git('pack-refs','--all'); print('packed', (s.r/'.git/packed-refs').exists());s.sample('packed');s.stop();s.start(k);s.sample('restarted');s.sample('ground-truth',True)
 finally: s.stop()
def linked(k):
 s=Suite({**KIND,**LOOK});s.tree('one');s.start(k)
 try:
    first=s.sample('one')[0];s.tree('two');s.start(k);second=s.sample('two')[0];print('DIFF TREES',[n for n in first if first[n]!=second.get(n)])
    if k=='base':return
    s.git('commit','--allow-empty','-qm','next');s.git('status');s.sample('commit');s.git('checkout','-qb','three');s.sample('three');s.git('checkout','-q','--detach');s.sample('detach');s.git('checkout','-q','three');s.sample('back');s.git('checkout','-q','--ignore-other-worktrees','one');other=s.sample('same-branch')[0];print('DIFF SAME BRANCH',[n for n in first if first[n]!=other.get(n)])
    s.git('checkout','-qb','bad');s.sample('planted-bad-branch');s.call('status','--wait','15000','walk'+suffix)
 finally:
    s.stop();s.r=s.h/'one';s.stop()
def store(first,bulk=False):
 s=Suite({f't{i:03}':'true' for i in range(200)} if bulk else {**KIND,**LOOK});
 if not bulk:s.tree('side')
 before={}
 for k in ([first,'head'] if bulk else [first,'head','stable','head']):
    s.start(k)
    try:
        keys,delta,rc=s.sample('plain' if bulk else 'store');print('MOVED',first,k,'count',len(keys),'different',[n for n in before if before[n]!=keys.get(n)],'runs',sum(delta.values()));before=keys
        if bulk and k=='head':
            x=dict(keys);x['t005']='fault';print('INJECTED KEY DIFF',[n for n in keys if x[n]!=keys[n]])
            s.sample('plain-force',True)
    finally:s.stop()
# Row 1021, note 2: one stable store, put back at its own path, then the first switch to base and to head.
def switch(_):
 import shutil
 s=Suite({**KIND,**LOOK});s.tree('side')
 s.start('stable')
 try:s.sample('stable');s.sample('stable again')
 finally:s.stop()
 keep=str(s.h)+'-keep';sp.check_call(['cp','-a',str(s.h),keep]);start=dict(s.baseline)
 for k in ('base','head','base','head'):
    shutil.rmtree(s.h);sp.check_call(['cp','-a',keep,str(s.h)]);s.baseline=dict(start)
    s.start(k)
    try:s.sample('from-stable');s.sample('from-stable again')
    finally:s.stop()
errors=[]
for fn,arg in {'facts':[(facts,k) for k in ('base','head','stable')],'linked':[(linked,k) for k in ('base','head')],'jest':[(linked,k) for k in ('base','head')],'switch':[(switch,0)],'stores':[(store,'base'),(store,'stable'),(lambda x:store(x,True),'base')]}[mode]:
 try:fn(arg)
 except Exception as e:traceback.print_exc();errors.append(str(e))
if errors:raise Exception(errors)
