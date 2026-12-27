"""Independent 1054 shipping CLI comparisons; no product edits or timed assertions.

Each side restores the same stopped SQLite backup at the SAME absolute root.
Raw stdout/stderr/exit precede normalization. No semantic counts are masked.
"""
import hashlib,json,os,re,shutil,sqlite3,statistics,subprocess,sys,tempfile,time,traceback
from pathlib import Path
W=Path.cwd(); RUNNER=os.environ['PROBE_RUNNER']; PHASE=os.environ.get('PROBE_PHASE','pilot'); GROUP=os.environ.get('PROBE_GROUP','native')
OUT=W/'evidence'/f'{PHASE}-{GROUP}-{RUNNER}'; OUT.mkdir(parents=True,exist_ok=True)
ROWS=[]
def save(row):
    row.update(runner=RUNNER,phase=PHASE,group=GROUP); ROWS.append(row)
    (OUT/f'{len(ROWS):05d}.json').write_text(json.dumps(row,indent=2)); print(json.dumps({k:v for k,v in row.items() if k not in ['calls','sides','seed','snapshot','normalized','trace']}),flush=True)
def call(args,root,env,stdin=None,timeout=120):
    at=time.monotonic()
    try:
        p=subprocess.run(list(map(str,args)),cwd=root,env=env,input=stdin,capture_output=True,text=True,timeout=timeout)
        code,out,err=p.returncode,p.stdout,p.stderr
    except subprocess.TimeoutExpired as e: code,out,err=124,str(e.stdout or ''),str(e.stderr or '')
    return dict(args=list(map(str,args)),code=code,out=out,err=err,seconds=time.monotonic()-at)
def parsed(r):
    try:return json.loads(r['out'])
    except ValueError:return {}
class Fixture:
    def __init__(self,large=False):
        self.dir=Path(tempfile.mkdtemp(prefix='r1054-')); self.root=self.dir/'repo'; self.root.mkdir(); self.home=self.dir/'home'; self.home.mkdir(mode=0o700)
        self.env=dict(os.environ,HOME=str(self.home),TMPDIR=str(self.home),XDG_RUNTIME_DIR=str(self.home),XDG_CONFIG_HOME=str(self.home/'.config'),XDG_CACHE_HOME=str(self.home/'.cache'),XDG_STATE_HOME=str(self.home/'.state'),GIT_NO_REPLACE_OBJECTS='1',GIT_AUTHOR_NAME='Review',GIT_AUTHOR_EMAIL='review@example.invalid',GIT_COMMITTER_NAME='Review',GIT_COMMITTER_EMAIL='review@example.invalid')
        for k in ['GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN']:self.env.pop(k,None)
        self.calls=[]; self.large=large; self.side='base'
        self.stable=self.dir/'stable-squeal'; self.stable.write_text('#!/bin/sh\nexec node "'+str(W/'stable/plugins/claude-code/dist/cli/squeal.mjs')+'" "$@"\n'); self.stable.chmod(0o755)
        for n in ['package.json','pnpm-lock.yaml']:shutil.copy2(W/n,self.root/n)
        shutil.copytree(W/'node_modules',self.root/'node_modules',symlinks=True)
        self.put('.gitignore','node_modules\n'); self.put('vitest.config.mjs',"export default{test:{include:['tests/*.test.mjs'],maxWorkers:2,fileParallelism:false,watch:false}};\n")
        self.git('init','-qb','fixture'); self.profile(0)
        self.db=self.root/'.git/squeal'; self.back=self.dir/'backup'
    def put(self,p,s):
        p=self.root/p;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
    def git(self,*a):
        r=call(['git',*a],self.root,self.env)
        if r['code']:raise RuntimeError(r)
        return r
    def cli(self,*a,stdin=None,side=None):
        s=side or self.side; binary=self.stable if s=='stable' else W/'releases'/s/'squeal'; host=W/('stable/plugins/claude-code/dist/cli/squeal.mjs' if s=='stable' else f'releases/{s}/host/cli/squeal.mjs')
        r=call([binary,*a],self.root,dict(self.env,SQUEAL_RUNNER_HOST=str(host)),stdin);self.calls.append(r);return r
    def profile(self,n):
        # Profile 0/1/2 = zero/one/several violations, 3 no functions,
        # 4 repaired, 5 deletion, 6 no code section, 7 unknown parse,
        # 8 coverage excluded, 9 no partial index. Coverage alternates by round.
        p=n%10; coverage=n%2==0 and p!=6; self.expected=None if p==7 or p==6 else (1 if p==1 else 3 if p in [2,8,9] else 0)
        config=dict(baseline={'onStart':'lookup-only'},complexity={'enabled':p!=6,'threshold':2,'include':['src/**/*.mjs'],'blocking':False},coverage={'enabled':coverage,'untested':True},crap={'enabled':True,'threshold':3},lint={'enabled':False},interrupt={'onRegression':False},runner={'timeoutMs':30000})
        if RUNNER=='nodeTest':config.update(nodeTest=[{'name':'app','include':['tests/*.test.mjs']}],vitest={'exclude':['**/*']})
        if p==8:config['coverage']['exclude']=['src/f*.mjs']
        self.put('squeal.config.json',json.dumps(config)); self.coverage=coverage
        for x in (self.root/'src').glob('*') if (self.root/'src').exists() else []:x.unlink()
        size=420 if self.large else 6
        for i in range(size):
            complex_=i<(self.expected or 0)
            if p==3:body=f'export const v={i};\n'
            elif p==7 and i==0:body='export function broken( {\n'
            else:
                body=''
                for j in range(24 if self.large else 2):
                    body+=f'export function f{j}(x){{'+('if(x>0)return 1;if(x<0)return -1;return 0;' if complex_ and j==0 else 'return 0;')+'}\n'
            if p==5 and i==5:continue
            self.put(f'src/f{i:03d}.mjs',body)
        # test sees input at import, not inside a delayed callback; parse-error
        # profile loads a healthy file so its code section can still be read.
        imported='f001' if p==7 else 'f000'; assertion='v>=0' if p==3 else 'f0(0)===0'
        imports='v' if p==3 else 'f0'
        test=("import test from'node:test';import assert from'node:assert/strict';" if RUNNER=='nodeTest' else "import{test,expect}from'vitest';")+f"import{{{imports}}}from'../src/{imported}.mjs';const ok={assertion};"+("test('value',()=>assert.equal(ok,true));" if RUNNER=='nodeTest' else "test('value',()=>expect(ok).toBe(true));")
        self.failing=n%2==1
        if self.failing:test=test.replace('assert.equal(ok,true)', 'assert.equal(ok,false)').replace('expect(ok).toBe(true)', 'expect(ok).toBe(false)')
        self.put('tests/value.test.mjs',test)
        self.put('src/x.mjs','export const x=0;\n')
        lazy=("import test from'node:test';import assert from'node:assert/strict';" if RUNNER=='nodeTest' else "import{test,expect}from'vitest';")+"test('lazy',async()=>{const {x}=await import('../src/x.mjs');"+("assert.equal(x,0);" if RUNNER=='nodeTest' else "expect(x).toBe(0);")+"});\n"
        self.put('tests/lazy.test.mjs',lazy)
        self.git('add','-A'); self.git('commit','--allow-empty','-qm',f'fixture state {n}')
    def stop(self):
        r=self.cli('stop')
        if r['code'] not in [0]:raise RuntimeError(dict(stop=r))
        time.sleep(.15)
    def settle(self):
        deadline=time.monotonic()+80; reads=[]
        while True:
            r=self.cli('status','--json'); v=parsed(r); reads.append(r)
            code=v.get('code',{})
            if v.get('testFilesListed') and not v.get('awaitingInstall') and v.get('refinedRevision')==v.get('revision') and (not code or code.get('pending')==0):break
            if time.monotonic()>deadline:raise RuntimeError(dict(error='not settled',last=r))
            time.sleep(.1)
        # Let any automatic retry/request finish before capturing the source store.
        time.sleep(.4);return reads
    def seed(self,n):
        self.profile(n);self.side='stable' if GROUP=='stable' else 'head' if GROUP=='rollback' else 'base';began=len(self.calls)
        s=self.cli('start');self.settle();r=self.cli('run','--all','--force','--wait','60000'); self.settle()
        check=self.cli('status','--json');v=parsed(check)
        if s['code'] or r['code']!=int(self.failing) or not v.get('available'):raise RuntimeError(dict(seed=self.calls[began:]))
        # Verify we exercised the intended real complexity state; no synthetic verdicts.
        if self.expected is not None and v.get('code',{}).get('over')!=self.expected:raise RuntimeError(dict(error='profile over count',expected=self.expected,status=check))
        self.stop()
        if n%10==9:
            with sqlite3.connect(self.db/'code.sqlite') as c:c.execute('DROP INDEX IF EXISTS states_non_pass')
        self.backup();save(dict(type='seed',n=n,expected_over=self.expected,coverage=self.coverage,calls=self.calls[began:],snapshot=self.snapshot()))
    def backup(self):
        if self.back.exists():shutil.rmtree(self.back)
        self.back.mkdir()
        for p in self.db.glob('*.sqlite'):
            with sqlite3.connect(p) as src,sqlite3.connect(self.back/p.name) as dst:src.backup(dst)
    def restore(self):
        # Only disposable fixture DBs. The registered absolute root remains identical.
        for p in self.db.glob('*.sqlite*'):p.unlink()
        for p in self.back.iterdir():shutil.copy2(p,self.db/p.name)
        # Shell route/receipt files are per-side state too.
        for p in self.home.iterdir():
            if p.is_dir():shutil.rmtree(p)
            else:p.unlink()
    def snapshot(self):
        out={}
        for name,query in [('store','SELECT outcome,validity,count(*) FROM known_states GROUP BY outcome,validity'),('code','SELECT worktree_id,measure,outcome,count(*) FROM states GROUP BY worktree_id,measure,outcome')]:
            p=self.db/(name+'.sqlite')
            if p.exists():
                with sqlite3.connect(p) as c:out[name]=c.execute(query).fetchall()
        return out
    def read_side(self,side,n):
        self.side=side;self.restore();began=len(self.calls)
        if n%2==0:self.put('tests/value.test.mjs', self.test_original+'// edited after backup\n')
        start=self.cli('start'); self.settle()
        initial=[self.cli('status'),self.cli('status','--json')]
        v=parsed(initial[1])
        if v.get('testFileCounts',{}).get('current')!=2 or v.get('queueUnknown'):
            self.cli('run','--all','--wait','60000');self.settle()
        if n%10==9:
            with sqlite3.connect(self.db/'code.sqlite') as c:c.execute('DROP INDEX IF EXISTS states_non_pass')
        commands=[start,self.cli('status'),self.cli('status','--json'),self.cli('status','src/f000.mjs'),self.cli('checks')]
        hook=json.dumps(dict(hook_event_name='SessionStart',source='startup',session_id='review-session',cwd=str(self.root)))
        commands.append(self.cli('hook','claude-code','session-start',stdin=hook))
        # Public listing of functions and a gate. These use states() separately.
        commands.append(self.cli('code','--json'))
        commands.append(self.cli('code','--base','HEAD~1','--json','--timeout','1000','src/f000.mjs'))
        snap=self.snapshot();self.stop()
        return dict(commands=commands,initial=initial,snapshot=snap,calls=self.calls[began:])
    def pair(self,n):
        self.seed(n);self.test_original=(self.root/'tests/value.test.mjs').read_text(); sides={}
        for side in ['base','head'] if n%2==0 else ['head','base']:sides[side]=self.read_side(side,n)
        norms={s:[normalize(r,self) for r in d['commands']] for s,d in sides.items()}
        equal=[a==b for a,b in zip(norms['base'],norms['head'])]
        base_alerts=[dict(command=i,code=r['code'],empty=not(r['out'].strip() or r['err'].strip()),out=r['out'],err=r['err']) for i,r in enumerate(sides['base']['commands']) if r['code'] or not(r['out'].strip() or r['err'].strip())]
        if base_alerts:save(dict(type='base-alert',n=n,alerts=base_alerts))
        save(dict(type='pair',n=n,profile=n%10,expected_over=self.expected,coverage=self.coverage,failing=self.failing,edited_after_backup=n%2==0,sides=sides,normalized=norms,equal=equal,base_alerts=base_alerts,gate_exit_equal=sides['base']['commands'][7]['code']==sides['head']['commands'][7]['code'],match=all(equal[:7])))
    def close(self):
        self.cli('stop')
# Named masks only. Times/durations and executable locations differ by invocation.
TIME_KEYS={'at','now','wallMs','lastHeartbeatAt','heartbeatAt','registeredAt','startedAt','endedAt','finishedAt','recordedAt','toldAt','checkedAt','updatedAt','ageMs','durationMs','elapsedMs','timestamp','sinceMs'}
def textmask(s,f):
    s=s.replace(str(W/'releases/base/squeal'),'<CLI>').replace(str(W/'releases/head/squeal'),'<CLI>')
    s=re.sub(r'\x1b\[[0-9;]*m','',s)
    s=re.sub(r'\b\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z\b','<ISO-TIME>',s)
    s=re.sub(r'\b\d+(?:\.\d+)?\s*(?:milliseconds?|ms|seconds?|secs?|minutes?|mins?)\b','<DURATION>',s)
    s=re.sub(r'\b\d\d:\d\d:\d\d\b','<CLOCK>',s)
    s=re.sub(r'load [0-9.]+ per CPU','load <LOAD> per CPU',s)
    return s
def scrub(v,f,key=''):
    if key=='loadPerCpu':return '<LOAD>'
    if key in TIME_KEYS and (key!='at' or isinstance(v,(int,float))):return '<TIME>'
    if isinstance(v,dict):return {k:scrub(x,f,k) for k,x in v.items()}
    if isinstance(v,list):return [scrub(x,f) for x in v]
    if isinstance(v,str):return textmask(v,f)
    return v
def normalize(r,f):
    v=parsed(r)
    return dict(code=r['code'],out=json.dumps(scrub(v,f),ensure_ascii=False,separators=(',',':')) if v else textmask(r['out'],f),err=textmask(r['err'],f))
def performance():
    f=Fixture(large=True)
    try:
        f.seed(1); f.side='base';f.restore();f.cli('start');f.settle();times=[]
        for n in range(2 if PHASE=='pilot' else 30):
            for side in ['base','head'] if n%2==0 else ['head','base']:
                f.side=side;f.stop();start=f.cli('start');status=f.cli('status');save(dict(type='timing',n=n,side=side,start=start,status=status,files=420));times.append((side,start,status))
        result={}
        for side in ['base','head']:
            result[side]={}
            for i,name in [(1,'start'),(2,'status')]:
                v=sorted(t[i]['seconds'] for t in times if t[0]==side);result[side][name]=dict(n=len(v),median=statistics.median(v),p95=v[min(len(v)-1,int(len(v)*.95))])
        ok=len(times)==2*(2 if PHASE=='pilot' else 30) and all(t[1]['code']==t[2]['code']==0 and t[1]['out'].strip() and t[2]['out'].strip() for t in times)
        save(dict(type='performance',result=result,match=bool(ok)));return bool(ok)
    finally:f.close()
def main():
    f=None;ok=False
    try:
        if GROUP=='performance':ok=performance()
        else:
            f=Fixture()
            for n in ([2,3] if PHASE=='pilot' else range(20)):f.pair(n)
            pairs=[r for r in ROWS if r['type']=='pair'];ok=len(pairs)==(2 if PHASE=='pilot' else 20) and all(r['match'] and r['gate_exit_equal'] for r in pairs)
    except Exception as e:save(dict(type='error',error=str(e),trace=traceback.format_exc(),calls=f.calls if f else []))
    finally:
        if f:f.close()
    pairs=[r for r in ROWS if r['type']=='pair'];save(dict(type='summary',pairs=len(pairs),mismatches=sum(not r['match'] for r in pairs),errors=sum(r['type']=='error' for r in ROWS),match=ok));return 0 if ok else 1
if __name__=='__main__':sys.exit(main())
