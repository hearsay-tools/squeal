import os,subprocess as sp,sys,sqlite3,time,json,re,tempfile,gzip,hashlib,random,statistics,contextlib,traceback
from pathlib import Path
from time import monotonic as now,sleep
TMP=Path(os.environ['TMPDIR']).resolve()
assert TMP!=Path('/tmp')
bins=TMP/'bins'
dist=Path('plugins/claude-code/dist').resolve()
N=42

def run(w,*args,ok=(0,),more={}):
    p=sp.run(args,cwd=w,env={**env,**more},capture_output=True,text=True,timeout=60)
    if p.returncode not in ok: raise Exception((w.name,args,p.returncode,p.stdout[-750:],p.stderr[-1350:]))
    return p.stdout if '--json' in args else p.stdout+p.stderr

def git(w,*args): return run(w,'git',*args).strip()
def name(i):return f't{i}.test.mjs'
def uid(w):return hashlib.sha256(str(w.resolve()).encode()).hexdigest()[:16]
def test(i,bad=False,learn=False,tail=''):
    t=f'''import test from 'node:test';
import value from './p{i}.mjs';
'''
    if learn:t+=f"const stem='./d'; const dyn=await import(stem+'{i}.mjs');\n"
    return t+f"test('item{i}',()=>{{if(value!==1||{str(bad).lower()}"+('||dyn.default!==1' if learn else '')+") throw Error('red')});\n"+tail

def wait(f,secs=12):
    end=now()+secs
    while True:
        v=f()
        if v:return v
        if now()>end:raise Exception('not settled '+str(f))
        sleep(.01)

def make(root,dynamic=False):
    global env,up,a,b,ci,rootdir
    rootdir=root; d=root/'donor'; up=root/'up'; d.mkdir(); (d/'node_modules').mkdir()
    env=dict(HOME=str(root),TMPDIR=str(root),XDG_RUNTIME_DIR=str(root),PATH=os.environ['PATH'],SQUEAL_CI_DIST=str(dist),SQUEAL_RUNNER_HOST=str(dist/'cli/squeal.mjs'),GIT_NO_REPLACE_OBJECTS='1')
    git(d,'config','--global','user.email','test@example.org');git(d,'config','--global','user.name','probe')
    git(d,'init','-qb','main');git(d,'init','--bare','-qb','main',up);git(d,'remote','add','origin',up)
    config={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'shared':{'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':90}}}
    (d/'squeal.config.json').write_text(json.dumps(config));(d/'.gitignore').write_text('node_modules/\nignored\n')
    (d/'package.json').write_text('{"name":"fixture","private":true}')
    for i in range(N):
        (d/name(i)).write_text(test(i,learn=dynamic and i==38))
        for p in 'pd':(d/f'{p}{i}.mjs').write_text('export default 1;\n')
    ci={}
    for k in [0,1]:
        if k:
            (d/name(40)).write_text(test(40,True));(d/name(41)).write_text(test(41,tail='// B\n'))
        git(d,'add','.');git(d,'commit','-qm',str(k));git(d,'push','-q','origin','main'); git(d,'remote','set-head','origin','--auto')
        commit=git(d,'rev-parse','HEAD'); parts=root/('parts'+str(k));out=root/('result'+str(k)+'.gz')
        more=dict(CI='true',SQUEAL_TEST_SETTLED_MS='-Infinity')
        v=run(d,bins/'head','ci','record','--shard=1/1','--out',parts,'--','sh','-c','exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr *.test.mjs',more=more,ok=(k,))
        print('record',k,v[-420:]); print('export',run(d,bins/'head','ci','export','--parts',parts,'--out',out,more=more)[-550:]);
        data=json.loads(gzip.decompress(out.read_bytes())); ci[k]={t['path']:t for t in data['testFiles']}
        print('bundle',k,len(ci[k]),len(data['results']),out.stat().st_size,ci[k].get(name(0)))
        assert len(ci[k])==N-k and (name(40) in ci[k])==(not k)
        print(run(d,bins/'head','ci','publish',out)[-320:]);
        if k:
            b=commit; data['results'][0]['outcome']='fail'; malformed=root/'bad.gz';malformed.write_bytes(gzip.compress(json.dumps(data).encode()));
            for version in ('base','head'):
                msg=run(d,bins/version,'ci','publish',malformed,ok=(1,));print('reject',version,msg[:210]);assert 'malformed' in msg
        else:a=commit

def fresh(w):
    s=run(w,'node','--test','--test-isolation=none','--test-reporter=tap',*[name(i) for i in range(N)],ok=(0,1))
    out={name(int(idx)):'pass' if kind=='ok' else 'fail' for kind,idx in re.findall(r'^(ok|not ok) \d+ - item(\d+)\b',s,re.M)}
    assert len(out)==N,(s[:450],s[-280:]);return out

def compare(actual,expected):return [(f,actual.get(f),expected.get(f)) for f in set(actual)|set(expected) if actual.get(f)!=expected.get(f)]

class Clone:
    def __init__(self,version,label,peer=True):
        self.v=version;self.cli=bins/version; self.dir=rootdir/label; self.dir.mkdir();self.x=x=self.dir/'x';self.y=y=self.dir/'y'; self.ws=[x];self.live=[];self.db=None
        git(self.dir,'clone','-q',up,x);git(x,'switch','-qc','first',a); (x/'node_modules').mkdir()
        if self.dir.name.endswith('cost'):
            self.log=self.dir/'takes'
            git(x,'commit','-qm','own','--allow-empty')
            bound=self.dir/'bin';bound.mkdir();cmd=bound/'git'
            cmd.write_text(f'''#!/bin/sh
if [ "$1" = ls-tree ] && [ "$4" = --full-tree ] && [ "$5" = {a} ]; then
    echo t >> {self.log}
fi
exec /usr/bin/git "$@"
''');cmd.chmod(0o755);self.path=env['PATH'];env['PATH']=str(bound)+':'+self.path
        if peer:
            git(x,'worktree','add','-qb','peer',y,a);(y/'node_modules').mkdir();git(y,'commit','-qm','peer','--allow-empty');self.ws.append(y)
        self.store=x/'.git/squeal/store.sqlite'
    def start(self,w):
        self.live.append(w); self.s(w,'start')
    def stop(self,w):
        self.s(w,'stop'); self.live.remove(w)
    def __enter__(self):
        try:
            for w in self.ws:self.start(w)
            wait(lambda:self.store.exists());self.db=sqlite3.connect(self.store,timeout=4,isolation_level=None)
            wait(lambda: self.one("select count(*) from sqlite_schema where name='import_rekeys'") and self.one('select count(*) from import_rekeys')>=N*len(self.ws))
            wait(lambda:all(len(self.states(w))==N for w in self.ws))
            wait(lambda: self.one("select count(*) from meta where key like 'importing:%'")==0)
            self.initial={(wid,k):li for wid,k,li in self.Q('select worktree_id,path,list from import_rekeys')}
            self.results={}
            if self.dir.name.endswith('cost'):
                assert self.log.read_text().split()==['t']
            assert self.one('select count(*) from runs')==0
            return self
        except:
            self.diagnostic();self.__exit__();raise
    def diagnostic(self):
        for w in self.live:
            try:
                s=self.status(w); print('diag',self.v,w.name,{k:s.get(k) for k in ['revision','refinedRevision','testFileCounts','imports','knownFailures','notes']})
            except Exception as e: print(e)
        if self.db:
            for q in ['select count(*) from runs','select count(*) from known_states','select refused,count(*) from import_rekeys group by refused',"select substr(value,1,700) from meta where key like 'notes.%'"]:
                try:print(q,self.Q(q))
                except Exception as e:print(e)
    def __exit__(self,*args):
        if args and args[0]:self.diagnostic()
        for w in self.live.copy()[::-1]:self.stop(w)
        if self.db:self.db.close()
        self.s(self.x,"remove",ok=(0,1))
        if hasattr(self,'path'):env['PATH']=self.path
    def s(self,w,*args,ok=(0,)):return run(w,self.cli,*args,ok=ok)
    def status(self,w):return json.loads(self.s(w,'status','--json',ok=(0,1,3)))
    def Q(self,q,*args):return self.db.execute(q,args).fetchall()
    def one(self,q,*args):return self.Q(q,*args)[0][0]
    def states(self,w):return dict(self.Q("select c.test_path,s.outcome from known_states s join checks c on s.check_id=c.id where s.worktree_id=? and c.kind='test' and s.validity='current'",uid(w)))
    def key(self,w,i):return self.one('select max(key) from test_file_keys where worktree_id=? and path=?',uid(w),name(i))
    def origin(self,w,i):return self.one("select max(coalesce(s.origin_worktree,'local')) from known_states s join checks c on s.check_id=c.id where s.worktree_id=? and c.test_path=? and c.kind='test' and s.validity='current'",uid(w),name(i))
    def takes(self):return len(self.log.read_text().split())-1 if self.dir.name.endswith('cost') else 'n/a'
    def local(self):
        rows=self.Q("select distinct r.worktree_id,r.run_id,c.test_path,r.key from results r join checks c on r.check_id=c.id join runs u on u.id=r.run_id where c.kind='test' order by r.recorded_at")
        for row in rows:self.results[row]=True
        return list(self.results)
    def ready(self,w,i,prev):return self.key(w,i)!=prev and self.states(w).get(name(i))
    def edit(self,w,i,content):
        old=self.key(w,i); t=now(); (w/name(i)).write_text(content)
        status=json.loads(self.s(w,'status','--wait','12000',name(i),'--json',ok=(0,1,3)))
        if not self.ready(w,i,old): print('EDITWAIT',self.v,i,status.get('wait'),status.get('selection'),status.get('notes'))
        wait(lambda:self.ready(w,i,old),3);return round((now()-t)*1000)
    def matches(self,w,i):return self.one('select count(*) from import_rekeys join test_file_keys using(worktree_id,project,path,key) where path=? and worktree_id=?',name(i),uid(w))
    def idle(self):return self.one('select count(*) from runs where ended_at is null')==0 and all(len(self.states(w))==N for w in self.live)
    def cpu(self):
        pids=[]
        for p in Path('/proc').iterdir():
            try:
                if p.name.isdigit() and (p/'exe').readlink()==self.cli: pids.append(p)
            except OSError:continue
        print('PROCS',[(p.name,(p/'cmdline').read_bytes()[:120]) for p in pids]);pids.sort(key=lambda p:len(list((p/'task').iterdir())),reverse=True);pids=pids[:1]
        assert len(pids)==1,pids
        def ms(p):return round(sum(map(int,(p/'stat').read_text().rsplit(')',1)[1].split()[11:13]))*1000/os.sysconf('SC_CLK_TCK'))
        return [ms(pids[0]),sum(ms(p) for p in (pids[0]/'task').iterdir() if (p/'comm').read_text().strip()=='shared-results')]
