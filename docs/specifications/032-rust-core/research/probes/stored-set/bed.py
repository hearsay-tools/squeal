"""A clone with worktrees, Vitest and node:test, in a home of its own, and direct runs to compare with. README.md says what WORK holds."""
import hashlib, json, os, re, shutil, signal, sqlite3, subprocess as sp, sys, time, uuid, xml.etree.ElementTree as ET
H=os.path.abspath(os.environ['WORK']); NODE=os.environ.get('NODEV','26.13.0'); ND=f'{H}/node/{NODE}/bin'
AGENT='''import sys,json,subprocess as s
for l in sys.stdin:
    q=json.loads(l); r=s.run(q["cmd"],cwd=q["cwd"],env=q["env"],input=q["inp"],capture_output=True,text=True)
    print(json.dumps([r.returncode,r.stdout,r.stderr]),flush=True)'''
def sha(p): return hashlib.sha256(open(p,'rb').read()).hexdigest()
class Bed:
    def __init__(s, root, product, mode='lookup-then-run-missing', keep=False):
        s.r=root; s.mode=mode
        if not keep and os.path.exists(root): shutil.rmtree(root)
        s.use(product); s.agents={}
        for d in ('home','cfg','data','cache','state','run','t'): os.makedirs(f'{root}/{d}',mode=0o700,exist_ok=True)
        s.main=f'{root}/w0'
    def use(s, product):
        s.product=product; s.stable=product in ('stable','ts')
        s.pk=f'{H}/src/{product}/plugins/claude-code' if s.stable else f'{H}/pk/{product}'
        s.sq=f'{s.pk}/bin/squeal'
        R=s.r
        s.env=dict(HOME=f'{R}/home',XDG_CONFIG_HOME=f'{R}/cfg',XDG_DATA_HOME=f'{R}/data',XDG_CACHE_HOME=f'{R}/cache',XDG_STATE_HOME=f'{R}/state',XDG_RUNTIME_DIR=f'{R}/run',TMPDIR=f'{R}/t',PATH=f'{ND}:/usr/bin:/bin',GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',GIT_AUTHOR_NAME='b',GIT_AUTHOR_EMAIL='b@b.invalid',GIT_COMMITTER_NAME='b',GIT_COMMITTER_EMAIL='b@b.invalid')
    def git(s,w,*a,ok=False):
        r=sp.run(['git',*a],cwd=w,env=s.env,capture_output=True,text=True)
        if r.returncode and not ok: raise RuntimeError(f'git {a}: {r.stdout}{r.stderr}')
        return r
    def cli(s,w,*a,t=120): return sp.run([s.sq,*a],cwd=w,env=s.env,capture_output=True,text=True,timeout=t,stdin=sp.DEVNULL)
    def db(s,q,p=(),rw=False):
        d=sqlite3.connect(f'file:{s.main}/.git/squeal/store.sqlite?mode={"rw" if rw else "ro"}',uri=True,timeout=20)
        try:
            r=d.execute(q,p).fetchall(); d.commit(); return r
        finally: d.close()
    def wid(s,w): return s.db('SELECT id FROM worktrees WHERE root=?',(os.path.realpath(w),))[0][0]
    # sessions
    def hook(s,w,ev,sid,**kw):
        k=(w,sid)
        if k not in s.agents: s.agents[k]=sp.Popen([sys.executable,'-c',AGENT],stdin=sp.PIPE,stdout=sp.PIPE,text=True)
        name={'SessionStart':'session-start','PostToolBatch':'post-tool-batch','PreToolUse':'pre-tool-use','Stop':'stop'}[ev]
        cmd=[f'{ND}/node','--disable-warning=ExperimentalWarning',f'{s.pk}/dist/{name}.mjs'] if s.stable else [s.sq,'hook','claude-code',name]
        body=dict(session_id=sid,transcript_path=f'{s.r}/t/{sid}.jsonl',cwd=w,permission_mode='default',hook_event_name=ev,**kw)
        env={**s.env,'CLAUDE_PROJECT_DIR':w,'CLAUDE_PLUGIN_ROOT':s.pk}
        a=s.agents[k]; a.stdin.write(json.dumps(dict(cmd=cmd,cwd=w,env=env,inp=json.dumps(body)))+'\n'); a.stdin.flush()
        c,o,e=json.loads(a.stdout.readline())
        if c or e.strip(): s.log('HOOK',ev,c,e[-300:])
        try:
            j=json.loads(o) if o.strip() else {}
            return (j.get('hookSpecificOutput') or {}).get('additionalContext') or j.get('reason') or j.get('systemMessage') or ''
        except ValueError: return o
    def start_session(s,w):
        sid=str(uuid.uuid4()); t=s.hook(w,'SessionStart',sid,source='startup'); return sid,t
    def tool(s,w,sid,path='package.json'):
        return s.hook(w,'PostToolBatch',sid,tool_calls=[dict(tool_name='Read',tool_input=dict(file_path=f'{w}/{path}'),tool_use_id='r',tool_response='x')])
    def log(s,*a): print(time.strftime('%H:%M:%S'),*a,flush=True)
    def pids(s):
        out=[]
        for p in os.listdir('/proc'):
            if not p.isdigit(): continue
            try: e=open(f'/proc/{p}/environ','rb').read(); c=open(f'/proc/{p}/cmdline','rb').read().decode().split('\0'); x=os.readlink(f'/proc/{p}/exe')
            except OSError: continue
            if f'XDG_RUNTIME_DIR={s.r}/run'.encode() in e and any('daemon' in a or 'serve-live' in a for a in c[1:5]) : out.append((int(p),x,c))
        return out
    def exe(s):
        o=[]
        for p,x,c in s.pids():
            try: o.append((p,sha(f'/proc/{p}/exe')[:16] if not s.stable else 'mjs '+sha(next(a for a in c if a.endswith('.mjs')))[:16],os.path.basename(x),' '.join(c[1:4])[-60:]))
            except Exception as e: o.append((p,repr(e)))
        return o
    # oracle
    def direct(s,w):
        env={**s.env,'CI':'1'}; f=f'{s.r}/t/d-{uuid.uuid4().hex}'
        a=sp.Popen([f'{ND}/node','node_modules/vitest/vitest.mjs','run','--reporter=json',f'--outputFile={f}.json'],cwd=w,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL,stdin=sp.DEVNULL)
        nt=sorted(f'nt/{x}' for x in os.listdir(f'{w}/nt') if x.endswith('.test.mjs')) if os.path.isdir(f'{w}/nt') else []
        old=NODE.startswith('22') and nt
        ps=[(x,sp.Popen([f'{ND}/node','--test','--test-reporter=junit',f'--test-reporter-destination={f}.{i}.xml',x],cwd=w,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL,stdin=sp.DEVNULL)) for i,x in enumerate(nt)] if old else []
        b=None if old else sp.Popen([f'{ND}/node','--test','--test-reporter=junit',f'--test-reporter-destination={f}.xml',*nt],cwd=w,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL,stdin=sp.DEVNULL) if nt else None
        a.wait(); b and b.wait(); out={}
        for i,(x,q) in enumerate(ps):
            q.wait()
            for c in ET.parse(f'{f}.{i}.xml').getroot().iter('testcase'): out[(x,c.get('name'))]='fail' if c.find('failure') is not None or c.find('error') is not None else 'pass'
            os.remove(f'{f}.{i}.xml')
        if os.path.exists(f+'.json'):
            for t in json.load(open(f+'.json'))['testResults']:
                p=os.path.relpath(t['name'],os.path.realpath(w))
                if not t['assertionResults']: out[(p,'')]='fail' if t['status']!='passed' else 'pass'
                for x in t['assertionResults']: out[(p,x['fullName'] if ' > ' in x['fullName'] else x['title'])]='pass' if x['status']=='passed' else 'fail'
            os.remove(f+'.json')
        if b:
            for c in ET.parse(f+'.xml').getroot().iter('testcase'):
                p=c.get('file'); p=os.path.relpath(p,os.path.realpath(w)) if p else '?'
                out[(p,c.get('name'))]='fail' if c.find('failure') is not None or c.find('error') is not None else 'pass'
            os.remove(f+'.xml')
        return out
    def told(s,w):
        """What the store says is current here."""
        i=s.wid(w)
        rows=s.db('''SELECT c.test_path,c.kind,c.full_name,s.outcome,s.validity,k.pending,k.key IS NULL,s.origin_kind FROM known_states s JOIN checks c ON c.id=s.check_id
          LEFT JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE s.worktree_id=?''',(i,))
        return rows
    def files(s,w):
        i=s.wid(w); out={}
        for p,k,pe in s.db('SELECT path,key,pending FROM test_file_keys WHERE worktree_id=?',(i,)): out[p]=dict(key=k,pending=pe)
        for k,v in s.db("SELECT key,value FROM meta WHERE key LIKE 'dev.results.%'"):
            n=json.loads(k[len('dev.results.'):])
            if n[0]!=i or n[2] not in out: continue
            b=json.loads(v.split(':',1)[1]); out[n[2]].update(run=b['run'],by=b.get('producer') or i,at=b['at'],wkey=b['key'])
        return out
    def settle(s,w,limit=60):
        t=time.time(); last=None; same=0
        while time.time()-t<limit:
            r=s.cli(w,'status','--json','--wait','15000')
            try: n=json.loads(r.stdout)
            except ValueError: time.sleep(.3); continue
            c=n.get('counts') or {}
            sig=(n.get('revision'),json.dumps(c,sort_keys=True))
            q=c and not any(c.get(x) for x in ('pending','stale','running','queued','unknown'))
            if q and not s.db('SELECT 1 FROM test_file_keys WHERE worktree_id=? AND (pending IS NOT NULL OR key IS NULL)',(s.wid(w),)):
                same=same+1 if sig==last else 0; last=sig
                if same>=1: return n
            else: same=0; last=None
            time.sleep(.15)
        return dict(NOTSETTLED=True,last=(r.stdout or r.stderr)[:600])
    def quiet(s,w,files,limit=30):
        """Until these files have a key, nothing pending and only current states, twice in a row."""
        t=time.time(); n=0
        while time.time()-t<limit:
            r=s.cli(w,'status','--wait','5000',*files); q=','.join('?'*len(files))
            k=s.db(f'SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND path IN ({q}) AND key IS NOT NULL AND pending IS NULL',(s.wid(w),*files))[0][0]
            bad=s.db(f"SELECT count(*) FROM known_states x JOIN checks c ON c.id=x.check_id WHERE x.worktree_id=? AND c.test_path IN ({q}) AND x.validity<>'current'",(s.wid(w),*files))[0][0]
            n=n+1 if k==len(files) and not bad else 0
            if n>=2: return True
            time.sleep(.2)
        return False
    def compare(s,w):
        """Differences between the store and a direct run: (file, test, squeal, direct)."""
        d=s.direct(w); got={}
        for p,k,n,o,v,pe,nk,_ in s.told(w):
            if k=='test': got[(p,n)]=o if v=='current' else f'{o}/{v}'
            elif k=='file' and o=='fail': got.setdefault((p,''),'fail')
        bad=[]
        for k,o in d.items():
            g=got.pop(k,None)
            if g!=o:
                f=got.get((k[0],'')) # an import error: whole file
                if o=='fail' and f=='fail': continue
                bad.append((*k,g,o))
        for k,g in got.items():
            if k[1]!='' and k[0] : bad.append((*k,g,None))
        return bad,len(d)
    def stop(s):
        for w in [s.main]: s.cli(w,'stop')
    def close(s):
        for a in s.agents.values(): a.stdin.close(); a.wait()
        s.agents={}
        for w in s.worktrees():
            s.cli(w,'stop')
        for p,*_ in s.pids():
            try: os.kill(p,signal.SIGTERM)
            except OSError: pass
    def worktrees(s):
        return [l[9:] for l in s.git(s.main,'worktree','list','--porcelain').stdout.splitlines() if l.startswith('worktree ')]
    # the project
    def write(s,w,p,t):
        os.makedirs(os.path.dirname(f'{w}/{p}'),exist_ok=True); open(f'{w}/{p}','w').write(t)
    def src(s,w,i,v): s.write(w,f'src/s{i}.mjs',(f"import p from './s{i-1}.mjs';\nexport default {v}+0*p;\n" if i%3==2 else f'export default {v};\n'))
    def vt(s,w,i,extra=''): s.write(w,f'vt/v{i}.test.mjs',f"import {{test,expect}} from 'vitest';\nimport n from '../src/s{i}.mjs';\n{extra}test('v{i} sign',()=>expect(n).toBeGreaterThan(-1));\ntest('v{i} small',()=>expect(n).toBeLessThan(2));\n")
    def nt(s,w,i,extra=''): s.write(w,f'nt/n{i}.test.mjs',f"import test from 'node:test';import assert from 'node:assert';\nimport n from '../src/s{i}.mjs';\n{extra}test('n{i} sign',()=>assert.ok(n>-1,'negative '+n));\ntest('n{i} small',()=>assert.ok(n<2,'large '+n));\n")
    def make(s,n=6,config=None):
        w=s.main; os.makedirs(w); s.git(w,'init','-q','-b','main')
        c=dict(baseline=dict(onStart=s.mode),nodeTest=[dict(name='nt',include=['nt/*.test.mjs'])],lint=dict(enabled=False),coverage=dict(enabled=False)); c.update(config or {})
        s.write(w,'squeal.config.json',json.dumps(c)); s.write(w,'.gitignore','node_modules\nlocal/\n')
        shutil.copy(f'{H}/tpl/package.json',w); shutil.copy(f'{H}/tpl/package-lock.json',w)
        s.write(w,'vitest.config.mjs',"export default {test:{include:['vt/*.test.mjs']}};\n")
        for i in range(n): s.src(w,i,i%2); s.vt(w,i); s.nt(w,i)
        for x in 'ab': s.write(w,f'data/{x}.json','{"ok":true}')
        s.write(w,'data/use.json','{"use":"a"}')
        s.write(w,'vt/d.test.mjs',"import {test,expect} from 'vitest';import {readFileSync as r} from 'node:fs';import {resolve} from 'node:path';const j=f=>JSON.parse(r(resolve('data',f+'.json')));\ntest('d data',()=>expect(j(j('use').use).ok).toBe(true));\n")
        s.modules(w); s.git(w,'add','-A'); s.git(w,'commit','-qm','one'); return w
    def modules(s,w): sp.run(['cp','-a',f'{H}/tpl/node_modules',f'{w}/'],check=True)
    def add(s,name,ref='HEAD'):
        w=f'{s.r}/{name}'; s.git(s.main,'worktree','add','-q','--detach',w,ref); s.modules(w); return w
