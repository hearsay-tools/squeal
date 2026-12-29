import concurrent.futures as cf
import itertools, json, os, pathlib, random, subprocess as sp, sys, tempfile, time, threading

VERSION = os.environ['VERSION']
SOURCE = pathlib.Path(os.environ['SOURCE']).resolve()
CLI = ['node', '--disable-warning=ExperimentalWarning', str(SOURCE/'plugins/claude-code/dist/cli/squeal.mjs')] if VERSION == 'stable' else [str(SOURCE/'rust/target/debug/squeal')]
POOL = cf.ThreadPoolExecutor(4)

def clean(v):
    if isinstance(v, dict):
        volatile={'waitedMs','observedAt','startedAt','finishedAt','durationMs','pid','revision','id','key','worktreeRoot','askedAt','since','elapsedMs','heartbeatAt','updatedAt','lastHeartbeatAt','recordedAt','currentAt','dirtyObservedAt','worktreeId','head'}
        return {k: clean(x) for k,x in v.items() if k not in volatile}
    if isinstance(v,list): return [clean(x) for x in v]
    return v

def emit(kind, **fields):
    print(json.dumps(dict(kind=kind, version=VERSION, **fields), sort_keys=True), flush=True)

class Repo:
    def __init__(self, tier='edit', earlier='none', active=True, sibling=False, overlap=False):
        self.tmp = tempfile.TemporaryDirectory(prefix='sq1140-')
        self.home = pathlib.Path(self.tmp.name)
        self.root = self.home/'repo'; self.root.mkdir()
        self.env = dict(PATH=os.environ['PATH'], HOME=str(self.home), TMPDIR=str(self.home), XDG_RUNTIME_DIR=str(self.home), GIT_NO_REPLACE_OBJECTS='1')
        self.git('init','-q')
        (self.root/'node_modules').mkdir()
        self.tier=tier
        config={'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'},'nodeTest':[{'name':'app','include':['*.test.mjs']}]}
        if tier=='idle':
            config['nodeTest']=[{'name':'app','include':['fast.test.mjs']},{'name':'later','include':['left.test.mjs'],'slow':True}]
            config['slow']={'trigger':'idle','quietMs':0}
        else:
            config['checks']=[{'name':'suite','runner':'nodeTest','at':tier,'tests':['left.test.mjs']}]
            if overlap: config['checks'].append({'name':'other','runner':'nodeTest','at':'edit','tests':['*.test.mjs']})
        (self.root/'squeal.config.json').write_text(json.dumps(config))
        (self.root/'.gitignore').write_text('node_modules/\n')
        self.write('fast',False,0)
        self.write('left', earlier in ['fail','currentfail'],0)
        self.commit('initial')
        self.call('start')
        if active: self.hook('session-start','SessionStart'); self.hook('user-prompt-submit','UserPromptSubmit')
        self.call('status','--wait=15000','fast.test.mjs','--json')
        self.seed_result=None
        if earlier!='none':
            self.seed_result=self.run_file('left')
            expected=1 if earlier in ['fail','currentfail'] else 0
            assert self.seed_result['code']==expected, ('seed-run',tier,earlier,self.seed_result)
            assert self.counts().get('repo-left.starts',0)>0, ('seed-did-not-run',tier,earlier)
        if earlier!='currentfail': self.write('left',False,1)
        # A synchronized read must observe the edit before measuring the wait.
        self.call('status','left.test.mjs','--json')

    def git(self,*args,root=None):
        return sp.run(['git',*args],cwd=root or self.root,env=self.env,text=True,capture_output=True,timeout=20)
    def commit(self,msg,root=None):
        self.git('add','.',root=root)
        return self.git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm',msg,root=root)
    def call(self,*args,root=None,payload=None):
        try:
            p=sp.run(CLI+list(args),cwd=root or self.root,env=self.env,input=payload,text=True,capture_output=True,timeout=35)
            try: value=json.loads(p.stdout)
            except ValueError: value=None
            return dict(code=p.returncode,text=p.stdout,stderr=p.stderr,json=value)
        except sp.TimeoutExpired as e: return dict(code=124,text=str(e),stderr='',json=None)
    def hook(self,name,event,root=None):
        return self.call('hook','claude-code',name,root=root,payload=json.dumps({'cwd':str(root or self.root),'session_id':'review','hook_event_name':event,'source':'startup','prompt':'continue'}))
    def run_file(self,name,root=None):
        if name=='left' and self.tier=='idle': return self.call('run','--slow','--wait','20000',root=root)
        group='suite' if name=='left' else ('other' if (self.root/'squeal.config.json').read_text().find('"other"')>=0 else 'tests')
        return self.call('run',group,name+'.test.mjs','--wait','20000',root=root)
    def write(self,name,fail,n,root=None):
        # Starts and gate are outside the project. They cannot invalidate the key.
        root=root or self.root
        starts=self.home/(root.name+'-'+name+'.starts'); gate=self.home/'gate'
        code=f"import test from 'node:test';import fs from 'node:fs';fs.appendFileSync({json.dumps(str(starts))},'start\\n');test('one',async()=>{{while(fs.existsSync({json.dumps(str(gate))}))await new Promise(r=>setTimeout(r,10));{'throw Error(\"known failure\");' if fail else ''}}}); // {n}\n"
        (root/(name+'.test.mjs')).write_text(code)
    def counts(self):
        return {p.name:len(p.read_text().splitlines()) for p in self.home.glob('*.starts')}
    def close(self):
        (self.home/'gate').unlink(missing_ok=True)
        self.call('stop','--until-start')
        self.tmp.cleanup()

def matrix():
    for i,(tier,earlier,active,multi) in enumerate(itertools.product(['edit','manual','pause','stop','commit','idle'],['none','pass','fail','currentfail'],[False,True],[False,True])):
        r=None
        try:
            r=Repo(tier,earlier,active,overlap=(i%5==0))
            action=['rest','running','moment'][i%3]
            f=None
            if action=='running':
                (r.home/'gate').touch()
                before=r.counts()
                r.write('left',earlier=='currentfail',2)
                f=POOL.submit(r.run_file,'left')
                end=time.monotonic()+10
                while r.counts().get('repo-left.starts',0)==before.get('repo-left.starts',0) and time.monotonic()<end: time.sleep(.02)
                assert r.counts().get('repo-left.starts',0)>before.get('repo-left.starts',0), ('run-did-not-start',tier,earlier,f.result() if f.done() else 'pending')
                threading.Timer(.3,lambda:(r.home/'gate').unlink(missing_ok=True)).start()
            elif action=='moment':
                if tier=='commit': r.commit('moment')
                elif tier in ['pause','stop','idle']: r.hook('stop','Stop')
            before=r.counts()
            paths=['left.test.mjs','fast.test.mjs'] if multi else ['left.test.mjs']
            out=r.call('status','--wait=8000',*paths,'--json')
            human=r.call('status','--wait=1000',*paths)
            emit('matrix',index=i,tier=tier,earlier=earlier,active=active,multi=multi,action=action,overlap=i%5==0,before=before,after=r.counts(),code=out['code'],json=clean(out['json']),text=human['text'].replace(str(r.home),'<fixture>'),humanCode=human['code'],stderr=out['stderr'],seedCode=None if r.seed_result is None else r.seed_result['code'],runResult=None if f is None else f.result())
        except Exception as e: emit('matrix-error',index=i,error=repr(e))
        finally:
            if r: r.close()

def random_series():
    if VERSION not in ['stable','base','head']: return
    r=Repo('commit','pass',True)
    other=r.home/'sibling'
    r.git('worktree','add','-qb','sibling',str(other))
    (other/'node_modules').mkdir(exist_ok=True)
    r.call('start',root=other); r.hook('session-start','SessionStart',root=other); r.hook('user-prompt-submit','UserPromptSubmit',root=other)
    try:
        for seed in range(200):
            rng=random.Random(seed)
            log=[]
            roots=[r.root,other]
            jobs=[]
            for step in range(6):
                root=rng.choice(roots); op=rng.choice(['edit','edit','run','pause','resume','commit','wait'])
                log.append([root.name,op])
                if op=='edit': r.write(rng.choice(['fast','left']),False,seed*10+step,root=root)
                elif op=='commit': r.commit(str(seed)+'-'+str(step),root=root)
                elif op=='pause': jobs.append(POOL.submit(r.hook,'stop','Stop',root=root))
                elif op=='resume': jobs.append(POOL.submit(r.hook,'user-prompt-submit','UserPromptSubmit',root=root))
                elif op=='run': jobs.append(POOL.submit(r.run_file,rng.choice(['fast','left']),root=root))
                else: jobs.append(POOL.submit(r.call,'status','--wait=10000','fast.test.mjs','--json',root=root))
            for j in jobs: j.result()
            # The final edits are owed work in both worktrees, with no explicit run.
            for root in roots:
                r.write('fast',False,10000+seed,root=root)
                r.write('left',False,10000+seed,root=root)
                r.commit('owed-'+str(seed),root=root)
            finals=list(POOL.map(lambda root:r.call('status','--wait=15000','fast.test.mjs','left.test.mjs','--json',root=root),roots))
            emit('random',seed=seed,ops=log,codes=[v['code'] for v in finals],json=[clean(v['json']) for v in finals],starts=r.counts())
    finally:
        r.call('stop','--until-start',root=other); r.close()

if __name__ == '__main__':
    matrix()
    random_series()
