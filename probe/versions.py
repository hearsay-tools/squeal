"""Review of beta.259: stores and waits across versions, against what the files give and plain Vitest.
versions.py <packages dir> <work dir> <case> ; prints RESULT and FAULT lines."""
import json, os, signal, subprocess as sp, sys, time, uuid, shutil, sqlite3
from pathlib import Path
PK, WORK, CASE = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
REPO = Path(__file__).resolve().parents[1]
NODE = os.path.dirname(shutil.which('node'))
faults = []; compared = 0
def fault(*a):
    faults.append(' '.join(map(str, a))); print('FAULT', *a, flush=True)
def say(*a): print(f'{time.monotonic()-T0:6.1f}', *a, flush=True)
T0 = time.monotonic()

class World:
    N = 8
    def __init__(self, name, trees=2, plain=False):
        self.base = WORK / name; self.home = self.base / 'h'; self.home.mkdir(parents=True)
        (self.base/'r').mkdir(mode=0o700); (self.base/'t').mkdir()
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR','COMMITTER') for b, v in (('NAME','T'),('EMAIL','t@example.org'))}
        self.env = dict(who, HOME=str(self.home), PATH=f'{NODE}:/usr/bin:/bin', TMPDIR=str(self.base/'t'), XDG_RUNTIME_DIR=str(self.base/'r'), LANG='C.UTF-8')
        self.trees = [self.base / f'w{i}' for i in range(trees)]
        self.n = 0; self.sessions = {}
        w = self.trees[0]; (w/'src').mkdir(parents=True); 
        put = self.put
        put(0,'package.json','{"type":"module","private":true}'); put(0,'.gitignore','node_modules\npkg/\n')
        put(0,'package-lock.json','{"lockfileVersion":3}')
        put(0,'squeal.config.json',json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),lint=dict(enabled=False),coverage=dict(enabled=False),inputs={'t.test.mjs':['signal.txt']})))
        put(0,'vitest.config.mjs',"""import {fileURLToPath} from 'node:url';
const at=(name)=>fileURLToPath(new URL(`./${name}.mjs`,import.meta.url));
export default {test:{cache:false,projects:[
 ...['left','right'].map(name=>({resolve:{alias:{'#who':at(name)}},test:{name,include:['t.test.mjs']}})),
 {test:{name:'rest',include:['*.test.mjs'],exclude:['t.test.mjs','node_modules/**']}}]}};""")
        put(0,'t.test.mjs',"import {test} from 'vitest';import fs from 'node:fs';import who from '#who';test('works',()=>{if(who!=='good'||fs.readFileSync('signal.txt','utf8').trim()!=='ok')throw Error('bad '+who)});")
        put(0,'left.mjs',"export default 'good';"); put(0,'right.mjs',"export default 'good';"); put(0,'signal.txt','ok')
        for i in range(self.N):
            put(0,f'src/m{i}.mjs','export default 2;\n'); self.test(0,f'p{i}.test.mjs',i,i<3)
        put(0,'a.test.mjs',"import {test} from 'vitest';import v from './pkg/choice';test('t',()=>{if(v%2)throw Error('odd '+v)});")
        self.git(0,'init','-q','-b','main'); self.git(0,'add','.'); self.git(0,'commit','-qm','one')
        for i in range(1,trees): self.git(0,'worktree','add','-q','--detach',str(self.trees[i]))
        for t in self.trees:
            (t/'node_modules').mkdir(); os.symlink(REPO/'node_modules/vitest', t/'node_modules/vitest')
            (t/'pkg').mkdir(); (t/'pkg/choice.js').write_text('export default 2;\n')
        time.sleep(2.2)
    def put(self,t,p,text): f=self.trees[t]/p; f.parent.mkdir(exist_ok=True); f.write_text(text)
    def test(self,t,name,m,slow=False):
        wait="await new Promise(r=>setTimeout(r,900));" if slow else ''
        self.put(t,name,f"import {{test}} from 'vitest';import v from './src/m{m}.mjs';test('t',async()=>{{{wait}if(v%2)throw Error('odd '+v)}});\n")
    def m(self,t,i,v): self.n+=1; self.put(t,f'src/m{i}.mjs',f'export default {v}; // {self.n}\n')
    def run(self,t,*a,ok=True,wait=150,**k):
        p=sp.run([str(x) for x in a],cwd=self.trees[t],env=self.env,capture_output=True,text=True,timeout=wait,**k)
        if ok and p.returncode: raise RuntimeError(f'{a[:4]} {p.returncode} {p.stdout[-500:]} {p.stderr[-500:]}')
        return p
    def git(self,t,*a): return self.run(t,'git',*a).stdout.strip()
    def sq(self,v,t,*a,**k): return self.run(t,PK/v/'bin/squeal',*a,ok=False,**k)
    def ask(self,v,t,*names,wait=90000):
        return sp.Popen([str(PK/v/'bin/squeal'),'status','--json',f'--wait={wait//3}',*names],cwd=self.trees[t],env=self.env,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
    def truth(self,t):
        w=self.trees[t]; rd=lambda p:(w/p).read_text(); num=lambda p:int(rd(p).split('default ')[1].split(';')[0]); out={}
        for f in w.glob('*.test.mjs'):
            if f.name=='t.test.mjs':
                for p in ('left','right'): out[(p,f.name)]= "'good'" in rd(f'{p}.mjs') and rd('signal.txt').strip()=='ok'
            elif f.name=='a.test.mjs': out[('rest',f.name)]= num('pkg/choice.mjs' if (w/'pkg/choice.mjs').exists() else 'pkg/choice.js')%2==0
            else: out[('rest',f.name)]= num('src/'+rd(f.name).split("./src/")[1].split("'")[0])%2==0
        return out
    def plain(self,t):
        """Plain Vitest agrees with truth: the same number of failed tests."""
        o=self.base/'t/out.json'
        sp.run(['node','node_modules/vitest/vitest.mjs','run','--reporter=json',f'--outputFile={o}'],cwd=self.trees[t],env=self.env,capture_output=True,timeout=120)
        j=json.loads(o.read_text()); tr=self.truth(t); want=(len(tr),sum(not x for x in tr.values())); got=(j['numTotalTests'],j['numFailedTests'])
        if want!=got: fault('PROBE: plain Vitest',got,'not',want)
    def judge(self,v,t,why,names=None,p=None,known=()):
        global compared
        tr=self.truth(t); names=names or sorted({n for _,n in tr})
        p=p or self.ask(v,t,*names); s=time.monotonic(); out,err=p.communicate(timeout=140)
        try: sel=json.loads(out)
        except ValueError: return fault(why,v,f'w{t}','no JSON',p.returncode,out[-300:],err[-300:])
        fs=sel['selection'].get('testFiles') or []; got={}
        for f in fs:
            k=(f.get('project'),f.get('path') or f.get('testFile',{}).get('path')); got[k]=(f.get('state'),f.get('verdict'))
        want={k:x for k,x in tr.items() if k[1] in names} if all(n.endswith('.test.mjs') for n in names) else {k:tr[k] for k in tr if k[1]=='t.test.mjs'}
        bad=[(k,g,tr.get(k)) for k,g in got.items() if g[0]=='current' and (g[1]=='pass')!=tr.get(k) and k[1] not in known]
        noted=[(k,g,tr.get(k)) for k,g in got.items() if g[0]=='current' and (g[1]=='pass')!=tr.get(k) and k[1] in known]
        if bad: fault(why,v,f'w{t}','WRONG RESULT',bad)
        if noted: print('NOTED',why,v,f'w{t}',noted)
        miss=[k for k in want if got.get(k,(0,))[0]!='current']
        if miss: fault(why,v,f'w{t}','NO VERDICT for',miss,'exit',p.returncode,json.dumps(sel.get('wait',{}))[:500],err[-300:])
        exp=0 if all(want.values()) else 1
        if not noted and p.returncode!=exp: fault(why,v,f'w{t}','exit',p.returncode,'not',exp); print('DETAIL',json.dumps({k:x for k,x in sel.items() if k!='selection'})[:1800],'SEL',json.dumps({k:x for k,x in sel['selection'].items() if k!='testFiles'})[:600],err[-500:],flush=True)
        compared+=len(got); say(why,v,f'w{t}','exit',p.returncode,f'{len(got)} results in {time.monotonic()-s:.1f}s')
    def pids(self):
        for d in os.scandir('/proc'):
            if d.name.isdigit():
                if int(d.name)==os.getpid(): continue
                try: here=f'HOME={self.home}\0'.encode() in Path(d.path,'environ').read_bytes()+b'\0'
                except OSError: here=False
                # The daemon has another environment: it is known by its open files.
                try: here=here or any(os.readlink(f.path).startswith(str(self.base)+'/') for f in os.scandir(d.path+'/fd'))
                except OSError: pass
                if here: yield int(d.name)
    def kill(self):
        n=0
        for _ in range(3):
            for p in list(self.pids()):
                try: os.kill(p,signal.SIGKILL); n+=1
                except OSError: pass
            time.sleep(.2)
        return n
    def busy(self):
        try:
            with sqlite3.connect(f'file:{self.trees[0]}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=5) as d:
                return d.execute("select coalesce(sum(pending='running'),0),coalesce(sum(pending='queued'),0),sum(key is null) from test_file_keys").fetchone()
        except sqlite3.Error as e: return str(e)
    def leave(self,v,how):
        b=self.busy()
        if how=='kill':
            n=self.kill(); left=list(self.pids())
            if left: fault('PROBE: still alive',left)
            say('killed',n,'processes of',v,'running,queued,keyless',b)
        else:
            for t in range(len(self.trees)): self.sq(v,t,'stop')
            left=list(self.pids()); say('stopped',v,'running,queued,keyless',b,'left',len(left)); self.kill()
    def hook(self,v,t,event,**data):
        name={'SessionStart':'session-start','PreToolUse':'pre-tool-use','PostToolBatch':'post-tool-batch','UserPromptSubmit':'user-prompt-submit','Stop':'stop'}[event]
        s=self.sessions.setdefault(t,str(uuid.uuid4())); w=self.trees[t]
        data|=dict(cwd=str(w),session_id=s,hook_event_name=event)
        env=dict(self.env,CLAUDE_PLUGIN_ROOT=str(PK/v),CLAUDE_PROJECT_DIR=str(w))
        try: p=sp.run([str(PK/v/'bin/squeal'),'hook','claude-code',name],cwd=w,env=env,input=json.dumps(data),capture_output=True,text=True,timeout=10)
        except sp.TimeoutExpired: fault('hook',event,'hung'); return ''
        return p.stdout+p.stderr
    def look(self,v,t): return self.hook(v,t,'PostToolBatch',tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(self.trees[t]/'src/m0.mjs')))])
    def hear(self,v,t,what,name,why,most=60,first=''):
        s=time.monotonic(); all_=first
        if what in first and name in first: return say(why,f'w{t}',what,name,'told with the prompt')
        while time.monotonic()-s<most:
            text=self.look(v,t); all_+=text
            if what in text and name in text: return say(why,f'w{t}',what,name,f'told after {time.monotonic()-s:.1f}s')
            time.sleep(.4)
        fault(why,v,f'w{t}',what,name,'NEVER TOLD',all_[-600:])

def begin(w,v):
    for t in range(len(w.trees)):
        p=w.sq(v,t,'start'); print('START',v,t,p.returncode,(p.stdout+p.stderr)[:400].replace('\n',' | '),flush=True)
def inspect(w,v):
    for a in (['status'],['ps'],['doctor']):
        try: p=w.sq(v,0,*a,wait=30); print('LOOK',a,p.returncode,(p.stdout+p.stderr)[:2500],flush=True)
        except Exception as e: print('LOOK',a,e)
    print('PROCS',sp.run(['ps','-eo','pid,ppid,etimes,args'],capture_output=True,text=True).stdout.replace(str(WORK),'W')[-3000:],flush=True)
    for root in (w.home,w.base/'r',w.trees[0]/'.git/squeal'):
        for f in sorted(root.rglob('*')):
            if f.is_file() or f.is_socket(): print('FILE',f.relative_to(w.base),f.stat().st_size)
        for f in root.rglob('*.log'): print('LOG',f.name,f.read_text(errors='replace')[-2500:],flush=True)
    with sqlite3.connect(f'file:{w.trees[0]}/.git/squeal/store.sqlite?mode=ro',uri=True) as d:
        for (n,) in d.execute("select name from sqlite_master where type='table' and (name like '%daemon%' or name like '%worktree%' or name like '%regist%')").fetchall():
            print('TABLE',n,[x for x in d.execute(f'select * from {n} limit 4').fetchall()].__repr__()[:900])

def switches(name,order,how):
    """Open work under one version, taken over by the next one in the middle of it."""
    w=World(name); v=order[0]; begin(w,v)
    for t in (0,1): w.judge(v,t,'first')
    for i,nxt in enumerate(order[1:]):
        # Work that is open: slow tests, a failure, a repair, a new file, a commit.
        w.m(0,0,3 if i%2==0 else 4); w.m(0,4,5 if i%2==0 else 6); w.m(1,1,7 if i%2==0 else 2)
        w.test(1,f'n{i}.test.mjs',5); w.put(1,'signal.txt','ok' if i%2 else 'no')
        w.git(1,'add','-A'); w.git(1,'commit','-qm',f'step {i}')
        time.sleep([1.2,.5,2.0][i%3])
        w.leave(v,how)
        w.m(0,2,3 if i%2==0 else 8)              # nobody watches
        if i%2: w.m(0,4,2)
        v=nxt; b0=time.monotonic(); begin(w,v); say('started',v,f'in {time.monotonic()-b0:.1f}s')
        ps=[w.ask(v,t,*sorted({n for _,n in w.truth(t)})) for t in (0,1)]
        for t in (0,1): w.judge(v,t,f'{order[i]}->{v} {how}',p=ps[t],names=sorted({n for _,n in w.truth(t)}))
        
        if faults: inspect(w,v); w.m(0,6,3 if i%2==0 else 2); w.judge(v,0,f'{v} next edit'); w.kill(); return
        w.m(0,6,3 if i%2==0 else 2); w.judge(v,0,f'{v} next edit')
    for t in (0,1): w.plain(t)
    w.leave(v,'stop')

def projects(v):
    """Three worktrees ask at once for a file of two projects, by its name, a declared input or a source."""
    w=World('pr'+v[-3:],trees=3); begin(w,v)
    for t in range(3): w.judge(v,t,'first')
    ask=[['t.test.mjs'],['signal.txt'],['t.test.mjs','signal.txt'],['signal.txt']]
    kinds=[('ok','good','good'),('ok','good','bad'),('no','good','good'),('ok','bad','good'),('ok','good','good'),('no','good','bad'),('ok','good','bad'),('ok','good','good')]
    for i,(sig,left,right) in enumerate(kinds):
        for t in range(3):
            w.put(t,'signal.txt',sig+'\n'*(i+1)); w.put(t,'left.mjs',f"export default '{left}'; // {i}"); w.put(t,'right.mjs',f"export default '{right}'; // {i}")
        ps=[w.ask(v,t,*ask[(i+t)%4 if i%2 else i//2%4]) for t in range(3)]
        for t in range(3): w.judge(v,t,f'three waits {i} {sig} {left} {right}',names=['signal.txt'],p=ps[t])
    # A declared input alone moves, and one tree differs from the other two.
    for i in range(3):
        for t in range(3): w.put(t,'signal.txt','ok' if t!=i else 'no')
        ps=[w.ask(v,t,'signal.txt') for t in range(3)]
        for t in range(3): w.judge(v,t,f'one differs {i}',names=['signal.txt'],p=ps[t])
    for t in range(3): w.plain(t)
    w.leave(v,'stop')

def ignored(v):
    """An ignored file takes over an import, alone, with a commit, after a new file."""
    for j,with_ in enumerate(['alone','commit','new file','edit']):
        w=World(f'ig{v[-3:]}{j}',trees=1); begin(w,v); w.judge(v,0,'first')
        if with_=='new file': w.test(0,'n.test.mjs',1); time.sleep(.3)
        w.put(0,'pkg/choice.mjs','export default 3;\n')
        if with_ in ('commit','new file'): w.m(0,5,3); w.git(0,'add','-A'); w.git(0,'commit','-qm','with')
        if with_=='edit': w.m(0,5,3)
        w.judge(v,0,f'ignored {with_}',known=('a.test.mjs',))
        w.plain(0); time.sleep(1); w.judge(v,0,f'ignored {with_}, later',known=('a.test.mjs',))
        w.leave(v,'stop'); begin(w,v); w.judge(v,0,f'ignored {with_}, new daemon',known=('a.test.mjs',)); w.leave(v,'stop')

def sibling(v):
    """A commit in w1 beside a prompt and an edit in w0: each failure and each repair is told."""
    w=World('si'+v[-3:]); begin(w,v)
    for t in (0,1): w.hook(v,t,'SessionStart',source='startup'); w.judge(v,t,'first')
    for i in range(5):
        k=3+i%5
        w.m(1,k,3); w.git(1,'commit','-qam',f'c{i}'); 
        if i%2: w.hook(v,1,'Stop',stop_hook_active=False)
        w.hook(v,0,'UserPromptSubmit',prompt='go on'); w.m(0,(k+1)%8 if (k+1)%8>2 else 3,5)
        broken=(k+1)%8 if (k+1)%8>2 else 3
        w.hear(v,0,'FAIL',f'p{broken}.test',f'sibling {i}'); said=w.hook(v,1,'UserPromptSubmit',prompt='x'); print('PROMPT w1',said[:500]); w.hear(v,1,'FAIL',f'p{k}.test',f'sibling {i} commit',first=said)
        w.git(0,'add','-A'); w.git(0,'commit','-qm','mine'); print('PROMPT w1 y',w.hook(v,1,'UserPromptSubmit',prompt='y')[:300]); w.m(0,broken,2); w.hear(v,0,'PASS',f'p{broken}.test',f'sibling {i} repair')
        w.m(1,k,2); w.hear(v,1,'PASS',f'p{k}.test',f'sibling {i} commit repair')
        for t in (0,1): w.judge(v,t,f'sibling {i}')
    for t in (0,1): w.plain(t)
    w.leave(v,'stop')

try:
    if CASE.startswith('switch:'):
        _,order,how=CASE.split(':'); switches('sw',order.split(','),how)
    else:
        f,v=CASE.split(':'); dict(projects=projects,ignored=ignored,sibling=sibling)[f](v)
except Exception as e:
    import traceback; traceback.print_exc(); fault('PROBE ended early',type(e).__name__,str(e)[:600])
print(f'RESULT {CASE}: {compared} results compared, {len(faults)} faults in {time.monotonic()-T0:.0f}s')
sys.exit(1 if faults else 0)
