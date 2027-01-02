"""Review of beta.269, part b, run 1. Each saved answer beside the same test run by hand on a copy of the same content."""
import concurrent.futures as cf, contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, threading, time, traceback
from pathlib import Path
PK=Path(os.environ['PACKAGES']); DEPS=Path(os.environ['DEPS']); MAC=sys.platform=='darwin'; BASE=Path('/private/tmp/r269') if MAC else Path(os.environ['RUNNER_TEMP'])/'o'; CP=['cp','-Rc'] if MAC else ['cp','-al']; CPA=['cp','-Rpc'] if MAC else ['cp','-a']
NODE=shutil.which('node'); T0=time.monotonic(); table=[]; lock=threading.Lock()
def log(*a): print(f'{time.monotonic()-T0:7.1f}',*a,flush=True)
KIND={'vitest-5':'vitest','vitest-4':'vitest','vitest-3':'vitest','jest':'jest','node-test':'node'}
def head(r):
    k=KIND[r]
    if k=='jest': return "const fs=require('node:fs');const path=require('node:path');const {randomUUID}=require('node:crypto');const cp=require('node:child_process');const before=beforeAll,after=afterAll;\n"
    return ("import {it,beforeAll as before,afterAll as after} from 'vitest';" if k=='vitest' else "import it,{before,after} from 'node:test';")+"import fs from 'node:fs';import path from 'node:path';import {randomUUID} from 'node:crypto';import * as cp from 'node:child_process';\n"
def mod(r,name='m'): return f"const {{v}}=require('../src/{name}.js');\n" if r=='jest' else f"import {{v}} from '../src/{name}.js';\n"
def src(r,v): return f"exports.v={v};\n" if r=='jest' else f"export const v={v};\n"
def T(r,body,pre='',use=True): return head(r)+(mod(r) if use else '')+pre+f"it('t',async()=>{{ {'if(v!==1)throw Error(`v`);' if use else ''} {body} }});\n"
M="const d=fs.mkdtempSync('out/t-');fs.writeFileSync(d+'/f','x');if(fs.readFileSync(d+'/f','utf8')!=='x'||fs.existsSync(d+'/none'))throw Error('own');"
NL="const n=fs.readdirSync('out').filter(x=>x.startsWith('t-')).length;if(n>1)throw Error('count '+n);"
class World:
    def __init__(s,name,runner,arm,files,setup=None,extra=None):
        s.name,s.r,s.arm=name,runner,arm; s.b=(BASE/f'{abs(hash((runner,name,arm)))%10**7}') if MAC else BASE/f'{runner}-{name}-{arm}'
        for d in ('home','tmp','run','marks','hand'): (s.b/d).mkdir(parents=True)
        (s.b/'run').chmod(0o700)
        who={f'GIT_{a}_{b}':v for a in('AUTHOR','COMMITTER') for b,v in(('NAME','t'),('EMAIL','t@example.org'))}
        s.env=dict(who,HOME=str(s.b/'home'),PATH=f'{os.path.dirname(NODE)}:/usr/bin:/bin',TMPDIR=str(s.b/'tmp'),XDG_RUNTIME_DIR=str(s.b/'run'),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_PEER_NODE=os.environ.get('SQUEAL_PEER_NODE',''))
        s.bin=str(PK/arm/'bin/squeal'); r=s.b/'w1'; r.mkdir(); s.trees=[r]
        k=KIND[runner]; conf=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False))
        s.put('package.json',json.dumps(dict(name='x',private=True,**({} if k=='jest' else dict(type='module')))))
        s.put('.gitignore','node_modules\nout/\n/t-*/\ndata/t-*\nseen\n')
        if k=='vitest': s.put('vitest.config.js','export default {test:{include:["test/**/*.test.js"],'+('setupFiles:["./setup.js"],' if setup else '')+'maxWorkers:2}};\n')
        if k=='jest':
            s.put('jest.config.js','module.exports={testEnvironment:"node"'+(',setupFiles:["./setup.js"]' if setup else '')+'};\n'); conf['jest']=[dict(name='jest',config='jest.config.js',include=['test/**/*.test.js'])]
        if k=='node': conf['nodeTest']=[dict(name='nt',include=['test/**/*.test.js'])]
        if setup: s.put('setup.js',setup)
        s.put('squeal.config.json',json.dumps(conf)); s.put('src/m.js',src(runner,1))
        for p,t in files.items(): s.put(p,t)
        s.g('init','-q','-b','main'); s.g('add','.'); s.g('commit','-qm','first')
        s.put('out/old','x'); s.deps(r)
        if extra: extra(s)
        s.tests=sorted(p for p in files if p.startswith('test/')); time.sleep(1.2)
    def deps(s,to):
        if KIND[s.r]!='node': sp.run([*CP,DEPS/s.r/'node_modules',to/'node_modules'],check=True)
    def put(s,p,t,w=0):
        f=s.trees[w]/p; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(t)
    def g(s,*a,w=0): sp.run(['/usr/bin/git',*map(str,a)],cwd=s.trees[w],env=s.env,capture_output=True,text=True,check=True)
    def sq(s,*a,w=0,limit=150):
        t=time.monotonic()
        p=sp.run([s.bin,*map(str,a)],cwd=s.trees[w],env=s.env,capture_output=True,text=True,timeout=limit); return p.returncode,p.stdout,p.stderr,round(time.monotonic()-t,2)
    def q(s,sql,*a):
        for _ in range(50):
            try:
                with contextlib.closing(sqlite3.connect(f'file:{s.trees[0]}/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=5)) as db: return db.execute(sql,a).fetchall()
            except sqlite3.OperationalError: time.sleep(.1)
        return []
    def runs(s,test):
        n=0
        for (sel,) in s.q('select test_files from runs'):
            for f in json.loads(sel):
                f=f.get('testFile',f) if isinstance(f,dict) else f
                n+=(f['path'] if isinstance(f,dict) else str(f))==test
        return n
    def byhand(s,test,w=0):
        to=s.b/'hand'/f'{time.monotonic_ns()}'; to.mkdir()
        for e in os.listdir(s.trees[w]):
            if e not in('.git','node_modules'): sp.run([*CPA,s.trees[w]/e,to/e],check=True)
        s.deps(to); k=KIND[s.r]
        cmd={'vitest':['node_modules/vitest/vitest.mjs','run',test],'jest':['node_modules/jest/bin/jest.js','--runTestsByPath',test],'node':['--test',test]}[k]
        out=[]
        for _ in range(2):
            p=sp.run([NODE,*cmd],cwd=to,env=dict(s.env,CI='1'),capture_output=True,text=True,timeout=120); out.append('pass' if p.returncode==0 else 'FAIL')
            if p.returncode: s.why=' '.join(re.findall(r'Error: .{0,60}|ENOENT.{0,40}|EEXIST.{0,40}',p.stdout+p.stderr)[:1])
        return out
    def check(s,step,w=0,tests=None,wait=60000):
        for t in tests or s.tests:
            c,o,e,took=s.sq('status','--json','--wait',wait,t,w=w); time.sleep(1.5)
            c2,o2,e2,_=s.sq('status','--json',t,w=w); s.why=''; hand=s.byhand(t,w)
            # The answer of the wait is for the content before the copy; the second look is what is saved now.
            word={0:'pass',1:'FAIL'}.get(c,f'exit{c}'); now={0:'pass',1:'FAIL'}.get(c2,f'exit{c2}')
            fault=''
            if 'pass' in(word,now) and hand[0]=='FAIL': fault='WRONG-PASS'
            elif 'FAIL' in(word,now) and hand[0]=='pass': fault='false-fail'
            elif word not in('pass','FAIL'): fault='no-answer'
            row=dict(runner=s.r,scene=s.name,step=step,test=t,arm=s.arm,wait=word,now=now,hand='/'.join(hand),runs=s.runs(t),took=took,fault=fault,why=s.why)
            with lock: table.append(row)
            log('ROW',json.dumps(row))
            if fault=='no-answer' or (fault=='WRONG-PASS' and s.arm=='repair'): log('RAW',s.name,step,s.arm,(o2 or o)[-1800:],e[-300:])
    def mark(s,after,limit=40):
        t=time.monotonic()
        while time.monotonic()-t<limit:
            if any(f.stat().st_mtime_ns>after for f in (s.b/'marks').iterdir()): return True
            time.sleep(.02)
        log('NO MARK',s.name,s.arm); return False
    def worktree(s):
        t=s.b/f'w{len(s.trees)+1}'; s.g('worktree','add','-q','-b',t.name,t); s.trees.append(t); s.deps(t); s.sq('start',w=len(s.trees)-1)
SC={}
def scene(f): SC[f.__name__]=f; return f
A='test/a.test.js'
def simple(name,body,pre='',steps=True,files=None,extra=None,setup=None,only=None):
    def run(r,arm):
        if only and KIND[r] not in only: return None
        fs={A:T(r,body,pre)}; fs.update({p:(t(r) if callable(t) else t) for p,t in (files or {}).items()})
        w=World(name,r,arm,fs,setup=setup(r) if callable(setup) else setup,extra=extra); w.sq('start')
        w.check('first')
        if steps:
            w.put('src/m.js',src(r,2)); w.check('break',tests=[A]); w.put('src/m.js',src(r,1)); w.check('mend',tests=[A])
            n=w.runs(A); w.put('out/other','x'); time.sleep(3); w.check('another name',tests=[A])
        return w
    SC[name]=run
# Must keep a pass.
def leave(r,arm):
    w=World('leave',r,arm,{A:T(r,M)}); w.sq('start'); w.check('first')
    w.put('src/m.js',src(r,2)); w.check('break'); w.put('src/m.js',src(r,1)); w.check('mend')
    w.sq('stop'); w.sq('start'); w.check('restart')
    w.sq('stop'); w.put('src/m.js',src(r,2)); w.sq('start'); w.check('broken while stopped'); w.put('src/m.js',src(r,1)); w.check('mended')
    w.worktree(); w.check('new worktree without out',w=1)
    (w.trees[1]/'out').mkdir(exist_ok=True); w.check('new worktree with out',w=1)
    (w.trees[0]/'out').rename(w.b/'away'); w.check('out away'); (w.b/'away').rename(w.trees[0]/'out'); w.check('out back')
    return w
SC['leave']=leave
simple('uuid',"const d='out/'+randomUUID();fs.mkdirSync(d);fs.writeFileSync(d+'/f','x');if(fs.readFileSync(d+'/f','utf8')!=='x'||fs.existsSync(d+'/none'))throw Error('own');")
simple('clean',M+"fs.rmSync(d,{recursive:true});")
simple('hooks',"fs.writeFileSync(h+'/f','x');if(fs.readdirSync(h).length!==1)throw Error('own');","let h;before(()=>{h=fs.mkdtempSync(path.resolve('out/t-'))});after(()=>{if(v===1)fs.rmSync(h,{recursive:true})});\n")
simple('promises',"const d=await fs.promises.mkdtemp(path.join(process.cwd(),'out','t-'));await fs.promises.writeFile(d+'/f','x');if((await fs.promises.readdir(d)).length!==1)throw Error('own');")
def copy(r,arm):
    w=World('copy',r,arm,{A:T(r,"const d=fs.mkdtempSync('out/t-');fs.cpSync('data',d+'/c',{recursive:true});if(fs.readFileSync(d+'/c/value','utf8')!=='1')throw Error('value');if(fs.readdirSync(d+'/c').length!==1)throw Error('names');"),'data/value':'1'})
    w.sq('start'); w.check('first'); w.put('data/value','2'); w.check('value 2'); w.put('data/value','1'); w.check('value 1')
    w.put('data/extra','x'); w.check('a new name'); (w.trees[0]/'data/extra').rename(w.b/'x'); w.check('gone again'); return w
SC['copy']=copy
ENV="(globalThis.process).env.D=require('node:fs').mkdtempSync('out/t-');\n"
def envsetup(r): return ENV if r=='jest' else "import fs from 'node:fs';process.env.D=fs.mkdtempSync('out/t-');\n"
simple('setup makes',"const d=process.env.D;fs.writeFileSync(d+'/f','x');if(fs.readdirSync(d).length!==1)throw Error('own');",setup=envsetup,only=('vitest','jest'))
# Must not keep a pass that the next run fails.
simple('setup makes, test counts',"const d=process.env.D;fs.writeFileSync(d+'/f','x');fs.readFileSync(d+'/f');"+NL,setup=envsetup,only=('vitest','jest'),steps=False)
simple('count',M+NL)
simple('count first',"const a=fs.readdirSync('out').filter(x=>x.startsWith('t-')).length;if(a>0)throw Error('count '+a);"+M,steps=False)
simple('links',M+"if(fs.statSync('out').nlink>3)throw Error('links');",steps=False)
simple('latest text',"if(fs.existsSync('out/latest'))throw Error('latest');"+M+"fs.writeFileSync('out/latest',d);",steps=False)
simple('latest link',"let p=null;try{p=fs.readlinkSync('out/latest')}catch{};"+M+"if(p&&fs.existsSync('out/'+p))throw Error('previous');try{fs.symlinkSync(d.slice(4),'out/latest')}catch{}",steps=False)
simple('whole tree',M+"const n=fs.readdirSync('.',{recursive:true}).filter(x=>/^out.t-[^/]+$/.test(x)).length;if(n>1)throw Error('count '+n);",steps=False)
simple('root names',M.replace("'out/t-'","'t-'")+"const n=fs.readdirSync('.').filter(x=>x.startsWith('t-')).length;if(n>1)throw Error('count '+n);",steps=False)
simple('fixed parent',"fs.mkdirSync('out/new',{mode:0o700});"+M.replace('out/t-','out/new/t-'),steps=False)
simple('reuse',"let d;if(fs.existsSync('out/cache.json'))d=JSON.parse(fs.readFileSync('out/cache.json','utf8')).d;else{d=fs.mkdtempSync('out/t-');fs.writeFileSync('out/cache.json',JSON.stringify({d}))}fs.writeFileSync(d+'/'+fs.readdirSync(d).length,'x');if(fs.readdirSync(d).length>1)throw Error('used before');",steps=False)
simple('child counts',M+"const n=Number(cp.execFileSync(process.execPath,['-e','console.log(require(\"fs\").readdirSync(\"out\").filter(x=>x.startsWith(\"t-\")).length)']));if(n>1)throw Error('count '+n);",steps=False)
simple('disposable',"const o=fs.mkdtempDisposableSync?fs.mkdtempDisposableSync('out/t-'):{path:fs.mkdtempSync('out/t-')};const d=o.path;fs.writeFileSync(d+'/f','x');fs.readFileSync(d+'/f');fs.existsSync(d+'/none');"+NL,steps=False)
simple('by another path',M+"const n=fs.readdirSync('/proc/self/cwd/out').filter(x=>x.startsWith('t-')).length;if(n>1)throw Error('count '+n);",steps=False)
# Right by hand in each run.
simple('clean first',"fs.rmSync('out',{recursive:true,force:true});fs.mkdirSync('out');"+M,steps=False)
simple('prune',"for(const x of fs.readdirSync('out'))if(x.startsWith('t-'))fs.rmSync('out/'+x,{recursive:true});"+M+NL,steps=False)
simple('child',M+"cp.execFileSync('true');",steps=False)
simple('made by Math.random',"const d='out/'+Math.random().toString(36).slice(2);fs.mkdirSync(d);fs.writeFileSync(d+'/f','x');fs.readFileSync(d+'/f');fs.existsSync(d+'/none');",steps=False)
simple('leaves beside one that counts',M,files={'test/b.test.js':lambda r:T(r,"const n=fs.readdirSync('out').filter(x=>x.startsWith('t-')).length;if(n>1)throw Error('count '+n);",use=False)})
# 1423 with 1424: folders with very many names.
def many(s):
    for d,n in(('data',9000),('out',5000)):
        (s.trees[0]/d).mkdir(exist_ok=True)
        for i in range(n): (s.trees[0]/d/f'n{i}').write_text('')
simple('wide',M+"const e=fs.mkdtempSync('data/t-');fs.writeFileSync(e+'/f','x');fs.readFileSync(e+'/f');fs.existsSync(e+'/none');",files={'test/b.test.js':lambda r:T(r,"const n=fs.readdirSync('data').length;if(n<9000||n>9002)throw Error('names '+n);",use=False)},extra=many)
simple('wide, counts',M.replace('out/t-','data/t-')+"const n=fs.readdirSync('data').filter(x=>x.startsWith('t-')).length;if(n>1)throw Error('count '+n);",steps=False,extra=many)
simple('wide, clean',M.replace('out/t-','data/t-')+"fs.rmSync(d,{recursive:true});fs.writeFileSync('data/t-x','1');if(fs.readFileSync('data/t-x','utf8')!=='1')throw 1;fs.rmSync('data/t-x');",steps=False,extra=many)
# 1420: the setup file, edited while tests run.
def setuprun(r,arm):
    if KIND[r]=='node': return None
    def setup(v): return f"{'require' if r=='jest' else 'import '}{'(' if r=='jest' else ''}'./src/lib.js'{')' if r=='jest' else ''};globalThis.S={v};\n"
    lib=lambda v:f"globalThis.L={v};\n"
    b=((BASE/f"{abs(hash((r,'setup while it runs',arm)))%10**7}") if MAC else BASE/f'{r}-setup while it runs-{arm}')/'marks'
    body=lambda n:f"if(globalThis.S!==1)throw Error('setup '+globalThis.S);if(globalThis.L!==1)throw Error('lib');fs.writeFileSync('{b}/'+randomUUID(),'{n}');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1500);"
    tests={f'test/{n}.test.js':T(r,body(n)) for n in 'abcdef'}; tests['src/lib.js']=lib(1)
    w=World('setup while it runs',r,arm,tests,setup=setup(1)); S,L='setup.js','src/lib.js'
    w.sq('start'); w.mark(0); w.put(S,setup(2)); w.check('bad in the first batch',tests=[A,'test/f.test.js'])
    t=time.time_ns(); w.put(S,setup(1)); w.mark(t); w.put(S,setup(3)); time.sleep(.2); w.put(S,setup(1)); w.check('good, then away and back while it runs')
    t=time.time_ns(); w.put('src/m.js',src(r,1)+'//1\n'); w.mark(t); w.put(L,lib(2)); w.check('its module bad while it runs',tests=[A,'test/f.test.js'])
    t=time.time_ns(); w.put(L,lib(1)); w.mark(t); w.put(S,setup(2)); w.check('setup bad while it runs',tests=[A,'test/f.test.js'])
    w.put(S,setup(1)); w.check('good'); return w
SC['setup while it runs']=setuprun
def restarts(r,arm):
    lead="const {v}=require('./low.js');exports.v=v;\n" if r=='jest' else "export {v} from './low.js';\n"
    w=World('restarts',r,arm,{A:T(r,'',''),'test/b.test.js':T(r,'',''),'src/low.js':src(r,1),'src/other.js':src(r,2)}); w.put('src/m.js',lead)
    w.sq('start'); w.check('first'); time.sleep(3); w.sq('stop'); w.sq('start'); w.check('nothing changed',tests=[A])
    w.sq('stop'); w.put('src/low.js',src(r,2)); w.sq('start'); w.check('a deep module while stopped'); w.put('src/low.js',src(r,1)); w.check('mended',tests=[A])
    time.sleep(3); w.sq('stop'); w.put('src/m.js',lead.replace('low','other')); w.sq('start'); w.check('another import while stopped')
    w.put('src/m.js',lead); w.check('back'); time.sleep(3); w.sq('stop'); w.sq('start'); w.put('src/low.js',src(r,2)); w.check('a deep module right after the start'); w.put('src/low.js',src(r,1)); w.check('good again')
    if KIND[r]=='vitest':
        time.sleep(3); w.sq('stop'); old=(w.trees[0]/'vitest.config.js').read_text()
        w.put('vitest.config.js',"import path from 'node:path';\n"+old.replace('{test:',"{resolve:{alias:[{find:/^.*low\\.js$/,replacement:path.resolve('src/other.js')}]},test:")); w.sq('start'); w.check('an alias while stopped')
        w.sq('stop'); w.put('vitest.config.js',old); w.sq('start'); w.check('without it')
    return w
SC['restarts']=restarts
def copies(name,body,after=''):
    def run(r,arm):
        check="if(fs.readFileSync(d+'/c/in/value','utf8')!=='1')throw Error('value');if(fs.readdirSync(d+'/c/in').length!==1)throw Error('names');"
        w=World(name,r,arm,{A:T(r,body+check+after,"const os=require('node:os');\n" if r=='jest' else "import os from 'node:os';\n"),'fixtures/in/value':'1'})
        w.sq('start'); w.check('first'); w.put('fixtures/in/value','2'); w.check('a copied file changed'); w.put('fixtures/in/value','1'); w.check('back')
        w.put('fixtures/in/extra','x'); w.check('a new file in the copied folder'); return w
    SC[name]=run
LEFT="const d=fs.mkdtempSync('out/t-');"; RM="fs.rmSync(d,{recursive:true});"; CPS="fs.cpSync('fixtures',d+'/c',{recursive:true});"
copies('copy, leaves',LEFT+CPS); copies('copy, cleans up',LEFT+CPS,RM)
copies('copy by promise, leaves',LEFT+"await fs.promises.cp('fixtures',d+'/c',{recursive:true});"); copies('copy by promise, cleans up',LEFT+"await fs.promises.cp('fixtures',d+'/c',{recursive:true});",RM)
copies('copy to the temp folder, cleans up',"const d=fs.mkdtempSync(path.join(os.tmpdir(),'t-'));"+CPS,RM)
copies('copy to the temp folder, leaves',"const d=fs.mkdtempSync(path.join(os.tmpdir(),'t-'));"+CPS)
copies('copy with a filter, leaves',LEFT+"fs.cpSync('fixtures',d+'/c',{recursive:true,filter:()=>true});")
copies('copy file by file, leaves',LEFT+"fs.mkdirSync(d+'/c/in',{recursive:true});for(const f of fs.readdirSync('fixtures/in'))fs.copyFileSync('fixtures/in/'+f,d+'/c/in/'+f);")
def one(job):
    r,name,arm=job; w=None
    try: w=SC[name](r,arm)
    except Exception:
        log('ERROR',job); traceback.print_exc()
        with lock: table.append(dict(runner=r,scene=name,step='error',test='',arm=arm,wait='',now='',hand='',runs=0,took=0,fault='ERROR',why=''))
    finally:
        for i in range(len(w.trees) if w else 0):
            with contextlib.suppress(Exception): w.sq('stop',w=i)
runners=sys.argv[1].split(','); only=sys.argv[2].split(';') if len(sys.argv)>2 and sys.argv[2] else list(SC)
arms=['repair','base','stable']
with cf.ThreadPoolExecutor(3 if MAC else 5) as pool: list(pool.map(one,[(r,n,a) for r in runners for n in only for a in arms]))
print('\n===== TABLE runner | scene | step | test | repair(head) | base | stable | hand')
keys=list(dict.fromkeys((x['runner'],x['scene'],x['step'],x['test']) for x in table))
def cell(k,a):
    x=next((x for x in table if (x['runner'],x['scene'],x['step'],x['test'])==k and x['arm']==a),None)
    return '-' if x is None else f"{x['wait']}/{x['now']} r{x['runs']} {x['took']}s {x['fault']} (hand {x['hand']})"
for k in keys: print('T |',' | '.join(k),'|',' | '.join(cell(k,a) for a in arms))
bad=[x for x in table if x['arm']=='repair' and x['fault'] in('WRONG-PASS','ERROR')]
only_head=[x for x in bad if not any(y['arm']=='base' and y['fault']==x['fault'] and all(y[i]==x[i] for i in('runner','scene','step','test')) for y in table)]
print('WRONG in head',len(bad),'of these not in base',len(only_head)); [print('NEW',json.dumps(x)) for x in only_head]
json.dump(table,open(os.environ['RUNNER_TEMP']+'/table.json','w'))
