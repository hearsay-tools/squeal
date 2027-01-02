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
    def deps(s,to,hand=False):
        if KIND[s.r]!='node': sp.run([*(CP if hand else CPA),Path(str(DEPS)+('-hand' if hand else ''))/s.r/'node_modules',to/'node_modules'],check=True)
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
        s.deps(to,True); k=KIND[s.r]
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

# What a left folder hid until now: other ways to take content of the project into the folder of the run.
def brings(name,body,test="fs.readFileSync(d+'/c/in/value','utf8')!=='1'",names="fs.readdirSync(d+'/c/in').length!==1",pre='',only=None,src0='fixtures/in',value=('1','2'),file='value'):
    for end in ('leaves','cleans up'):
        def run(r,arm,end=end):
            if only and KIND[r] not in only: return None
            checks=f"if({test})throw Error('value');"+(f"if({names})throw Error('names');" if names else '')
            fs_={A:T(r,"const d=fs.mkdtempSync('out/t-');"+body+checks+("fs.rmSync(d,{recursive:true});" if end!='leaves' else ''),pre)}
            tracked=not src0.startswith('out/')
            if tracked: fs_[f'{src0}/{file}']=value[0]
            w=World(name+', '+end,r,arm,fs_,extra=None if tracked else lambda w:w.put(f'{src0}/{file}',value[0]))
            w.sq('start'); w.check('first'); w.put(f'{src0}/{file}',value[1]); w.check('the source changed'); w.put(f'{src0}/{file}',value[0]); w.check('back')
            if names: w.put(f'{src0}/extra','x'); w.check('a new file in the source')
            return w
        SC[name+', '+end]=run
brings('cp -r',"cp.execFileSync('cp',['-r','fixtures',d+'/c']);")
brings('tar',"fs.mkdirSync(d+'/c');cp.execSync('tar -C fixtures -cf - . | tar -C '+d+'/c -xf -');")
brings('git clone',"fs.mkdirSync(d+'/c');cp.execFileSync('git',['-c','core.hooksPath=/dev/null','--work-tree='+path.resolve(d,'c'),'checkout-index','-a','--prefix='+path.resolve(d,'c')+'/']);",test="fs.readFileSync(d+'/c/fixtures/in/value','utf8')!=='1'",names='')
brings('spawn, not waited for by a call',"await new Promise((done,no)=>cp.spawn('cp',['-r','fixtures',d+'/c']).on('exit',done).on('error',no));")
brings('a thread copies',"const {Worker}=await import('node:worker_threads');await new Promise((done)=>new Worker('require(\"fs\").cpSync(\"fixtures\",'+JSON.stringify(d+'/c')+',{recursive:true})',{eval:true}).on('exit',done));",only=('vitest','node'))
brings('callback cp',"await new Promise((done,no)=>fs.cp('fixtures',d+'/c',{recursive:true},(e)=>e?no(e):done()));")
brings('cp through a link',"fs.symlinkSync('../../fixtures',d+'/l');fs.cpSync(d+'/l/in',d+'/c/in',{recursive:true});")
brings('link to the folder',"fs.symlinkSync('../../fixtures',d+'/c');",names='')
brings('link to the folder, asks for a name',"fs.symlinkSync('../../fixtures',d+'/c');",names="fs.existsSync(d+'/c/in/extra')")
brings('link to the folder, its names',"fs.symlinkSync('../../fixtures',d+'/c');")
brings('absolute link',"fs.symlinkSync(path.resolve('fixtures'),d+'/c','dir');",names="fs.existsSync(d+'/c/in/extra')")
brings('link to a file',"fs.mkdirSync(d+'/c/in',{recursive:true});fs.symlinkSync(path.resolve('fixtures/in/value'),d+'/c/in/value');")
brings('hard link',"fs.mkdirSync(d+'/c/in',{recursive:true});fs.linkSync('fixtures/in/value',d+'/c/in/value');")
brings('copy of a linked file',"fs.mkdirSync(d+'/c/in',{recursive:true});fs.symlinkSync(path.resolve('fixtures'),d+'/l');fs.copyFileSync(d+'/l/in/value',d+'/c/in/value');")
brings('rename there and back',"fs.renameSync('fixtures/in',d+'/in');const ok=fs.readFileSync(d+'/in/value','utf8');const n=fs.readdirSync(d+'/in').length;fs.renameSync(d+'/in','fixtures/in');",test="ok!=='1'",names='n!==1')
brings('glob and copy',"fs.mkdirSync(d+'/c/in',{recursive:true});for(const f of fs.globSync('fixtures/in/*'))fs.copyFileSync(f,d+'/c/in/'+path.basename(f));")
brings('opendir and streams',"fs.mkdirSync(d+'/c/in',{recursive:true});for await(const e of await fs.promises.opendir('fixtures/in'))await fs.promises.writeFile(d+'/c/in/'+e.name,fs.createReadStream('fixtures/in/'+e.name));")
brings('descriptor',"fs.mkdirSync(d+'/c/in',{recursive:true});const h=fs.openSync('fixtures/in/value');const b=Buffer.alloc(1);fs.readSync(h,b);fs.closeSync(h);fs.writeFileSync(d+'/c/in/value',b);",names='')
brings('size by stat',"fs.writeFileSync(d+'/f','x');fs.readFileSync(d+'/f');",test="fs.statSync('fixtures/in/value').size!==1",names='',value=('1','22'))
brings('an ignored folder copied',"fs.cpSync('out/made',d+'/c',{recursive:true});",src0='out/made/in')
brings('an ignored file read',"fs.mkdirSync(d+'/c/in',{recursive:true});fs.copyFileSync('out/made/in/value',d+'/c/in/value');",src0='out/made/in',names='')
brings('names of an ignored folder',"fs.writeFileSync(d+'/f','x');fs.readFileSync(d+'/f');",test="fs.readFileSync('out/made/in/value','utf8')!=='1'",names="fs.readdirSync('out/made/in').length!==1",src0='out/made/in')
brings('a module in the folder imports the project',"fs.writeFileSync(d+'/x.mjs','import v from \"../../fixtures/in/value.mjs\";export default v;');const ok=(await import(path.resolve(d,'x.mjs'))).default;",test='ok!==1',names='',file='value.mjs',value=('export default 1;','export default 2;'),only=('vitest','node'))
brings('a module in the folder requires the project',"fs.writeFileSync(d+'/x.js','module.exports=require(\"../../fixtures/in/value.js\")');const ok=require(path.resolve(d,'x.js'));",test='ok!==1',names='',file='value.js',value=('module.exports=1;','module.exports=2;'),only=('jest',))
# 1401: folders that come, go and change places. The truth is the value at the path.
def places(r,arm):
    import random
    rnd=random.Random(269); ign='out/x'
    w=World('places',r,arm,{A:T(r,'',"",use=False).replace("../src/m.js","../src/x/a/m.js") if False else head(r)+mod(r,'x/a/m')+"it('t',()=>{if(v!==1)throw Error('v '+v)});\n",'test/b.test.js':head(r)+f"it('t',()=>{{if(fs.readFileSync('{ign}/a/value','utf8')!=='1')throw Error('value')}});\n",**{f'src/{x}/{y}/m.js':src(r,1+(x!='x' or y!='a')) for x in('x','x-b','x.c') for y in('a','a-b')}},
            extra=lambda w:[w.put(f'out/{x}/{y}/value','1' if (x,y)==('x','a') else '2') for x in('x','x-b','x.c') for y in('a','a-b')])
    root=w.trees[0]; w.sq('start'); w.sq('status','--wait',60000,A); w.sq('status','--wait',60000,'test/b.test.js'); wrong=late=0
    for n in range(70):
        said=[]
        for top in ('src','out'):
            k=rnd.randrange(6); a,b=rnd.sample(['x','x-b','x.c'],2)
            pa,pb=(root/top/a,root/top/b) if k<2 else (root/top/a/'a',root/top/b/'a') if k<4 else (root/top/a/'a',root/top/a/'a-b')
            if k==5: # goes and comes again in one moment, same size
                f=root/top/'x'/'a'/('m.js' if top=='src' else 'value')
                t=f.read_text(); shutil.rmtree(f.parent); f.parent.mkdir(); f.write_text(t.replace('1','#').replace('2','1').replace('#','2'))
            else:
                x=root/top/'_x'; pa.rename(x); pb.rename(pa); x.rename(pb)
            said.append((top,k,a,b))
        want=['pass' if '1' in (root/'src/x/a/m.js').read_text().split('v')[-1] else 'FAIL','pass' if (root/'out/x/a/value').read_text()=='1' else 'FAIL']
        for t,e in zip((A,'test/b.test.js'),want):
            c,o,_,took=w.sq('status','--json','--wait',30000,t); got={0:'pass',1:'FAIL'}.get(c,f'exit{c}')
            if got!=e:
                time.sleep(2); c2,o2,_,_=w.sq('status','--json',t); still={0:'pass',1:'FAIL'}.get(c2,f'exit{c2}')
                log('PLACE',r,arm,n,t,'want',e,'got',got,'2 s later',still,said,f'{took}s')
                if got=='pass' or still=='pass' and e=='FAIL': wrong+=1
                elif got!=e: late+=1
    with lock: table.append(dict(runner=r,scene='places',step='70 moves',test=A,arm=arm,wait=f'wrong passes {wrong}',now=f'others {late}',hand='-',runs=w.runs(A),took=0,fault='WRONG-PASS' if wrong else '',why=''))
    return w
SC['places']=places
# A second test that lists the folder in which the first one leaves folders, asked for again after each new run of the first.
B='test/b.test.js'
def besides(limit,read):
    def run(r,arm):
        body="const n="+read+".filter(x=>x.startsWith('t-')).length;if(n>%d)throw Error('count '+n);"%limit
        w=World('beside %d %s'%(limit,'names' if 'readdirSync' in read else 'glob'),r,arm,{A:T(r,M),B:T(r,body,use=False)}); w.sq('start'); w.check('first')
        for i in range(3):
            w.put('src/m.js',src(r,2)); w.check(f'break {i}'); w.put('src/m.js',src(r,1)+f'// {i}\n'); w.check(f'mend {i}')
        w.sq('stop'); w.sq('start'); w.check('restart')
        w.sq('stop'); (w.trees[0]/'out'/'t-zzzzzz').mkdir(); w.sq('start'); w.check('one more while stopped')
        for d in list((w.trees[0]/'out').glob('t-*')): d.rename(w.b/('gone-'+d.name))
        w.check('all gone')
        return w
    return run
for l in(1,4,6):
    SC['beside %d names'%l]=besides(l,"fs.readdirSync('out')")
    SC['beside %d glob'%l]=besides(l,"fs.globSync('out/*').map(x=>x.slice(4))")

# ---- Recorder 11: a copy with a filter, a move, a name in node_modules, a blob, and a store of recorder 10.
OSD="const d=fs.mkdtempSync(path.join(process.env.TMPDIR,'x-'));"
def project_copy(r,arm):
    # A test that copies its project without what git ignores. Changes of what is left out are no change for it.
    body=OSD+"fs.cpSync('.',d+'/c',{recursive:true,filter:(s)=>!/^(node_modules|out|\\.git)([\\\\/]|$)/.test(s)});const ok=fs.readFileSync(d+'/c/fixtures/in/value','utf8')==='1';fs.rmSync(d,{recursive:true});if(!ok)throw Error('value');"
    w=World('project copy, filter',r,arm,{A:T(r,body),'fixtures/in/value':'1'}); w.sq('start'); w.check('first'); w.check('asked again'); w.check('asked a third time')
    w.put('out/log','1'); time.sleep(3); w.check('a left out log is new'); w.put('out/log','2'); time.sleep(3); w.check('a left out log changed')
    w.g('commit','-q','--allow-empty','-m','two'); time.sleep(3); w.check('a commit')
    w.put('fixtures/in/value','2'); w.check('the source changed'); w.put('fixtures/in/value','1'); w.check('back')
    return w
SC['project copy, filter']=project_copy
def filtered(r,arm):
    body=OSD+"fs.cpSync('fixtures',d+'/c',{recursive:true,filter:(s)=>!s.includes('logs')});const ok=fs.readFileSync(d+'/c/in/value','utf8')==='1'&&!fs.existsSync(d+'/c/logs');fs.rmSync(d,{recursive:true});if(!ok)throw Error('value');"
    w=World('copy, logs left out',r,arm,{A:T(r,body),'fixtures/in/value':'1','fixtures/logs/l':'1'}); w.sq('start'); w.check('first')
    for i in (2,3): w.put('fixtures/logs/l',str(i)); w.check(f'left out log {i}')
    w.put('fixtures/in/value','2'); w.check('the source changed'); w.put('fixtures/in/value','1'); w.check('back')
    return w
SC['copy, logs left out']=filtered
def moved(what,frm,end):
    def run(r,arm):
        # The folder or file goes away, is read at its new place, and comes back.
        to="d+'/c'"; read="fs.readFileSync(%s,'utf8')"%(to+("+'/value'" if what=='folder' else ''))
        body=OSD.replace("process.env.TMPDIR,'x-'","process.cwd(),'out','t-'")+f"fs.renameSync('{frm}',{to});const ok={read}==='1';fs.renameSync({to},'{frm}');"+("fs.rmSync(d,{recursive:true});" if end=='cleans up' else '')+"if(!ok)throw Error('value');"
        w=World(f'rename a {what}, {end}',r,arm,{A:T(r,body),'fixtures/in/value':'1'}); w.sq('start'); w.check('first'); w.put('fixtures/in/value','2'); w.check('the source changed'); w.put('fixtures/in/value','1'); w.check('back')
        return w
    SC[f'rename a {what}, {end}']=run
for e in('cleans up','leaves'): moved('folder','fixtures/in',e); moved('file','fixtures/in/value',e)
def child_built(r,arm):
    # A tool writes into a folder beside the last place, and the test moves it there, as an atomic build does.
    body="fs.rmSync('out/final',{recursive:true,force:true});cp.execFileSync('/bin/sh',['-c','mkdir -p out/new && echo 1 > out/new/f']);fs.renameSync('out/new','out/final');const ok=fs.readFileSync('out/final/f','utf8')==='1\\n';if(!ok)throw Error('value');"
    w=World('a tool builds, the test moves it',r,arm,{A:T(r,body)}); w.sq('start'); w.check('first'); w.check('asked again'); w.put('src/m.js',src(r,2)); w.check('break'); w.put('src/m.js',src(r,1)); w.check('mend'); return w
SC['a tool builds, the test moves it']=child_built
def atomic(r,arm):
    body="fs.mkdirSync('out/a',{recursive:true});fs.writeFileSync('out/a/x.tmp','1');fs.renameSync('out/a/x.tmp','out/a/x');const ok=fs.readFileSync('out/a/x','utf8')==='1';fs.rmSync('out/a',{recursive:true});if(!ok)throw Error('value');"
    w=World('atomic write',r,arm,{A:T(r,body)}); w.sq('start'); w.check('first'); w.check('asked again'); w.put('src/m.js',src(r,2)); w.check('break'); w.put('src/m.js',src(r,1)); w.check('mend'); return w
SC['atomic write']=atomic
def last_in_modules(r,arm):
    # The next run finds the last one's folder by a note in node_modules, and fails.
    body="const n='node_modules/.cache/last';if(fs.existsSync(n)&&fs.existsSync(fs.readFileSync(n,'utf8')))throw Error('last');"+M+"fs.mkdirSync('node_modules/.cache',{recursive:true});fs.writeFileSync(n,d);"
    w=World('a name in node_modules',r,arm,{A:T(r,body)}); w.sq('start'); w.check('first'); w.check('asked again'); return w
SC['a name in node_modules']=last_in_modules
brings('blob',"fs.mkdirSync(d+'/c/in',{recursive:true});fs.writeFileSync(d+'/c/in/value',await (await fs.openAsBlob('fixtures/in/value')).text());",names='',only=('vitest',))
C='test/c.test.js'; E='test/e.test.js'
def upgrade(r,arm):
    """A store that `arm` filled; then the version under test takes it over. Each test file runs once more, and then no more."""
    copy=OSD+"fs.cpSync('fixtures',d+'/c',{recursive:true});const ok=fs.readFileSync(d+'/c/in/value','utf8')==='1';fs.rmSync(d,{recursive:true});if(!ok)throw Error('value');"
    plain="if(fs.readFileSync('fixtures/other','utf8')!=='1')throw Error('other');"
    w=World('upgrade',r,arm,{A:T(r,copy),B:T(r,plain),C:T(r,'',use=False),'fixtures/in/value':'1','fixtures/other':'1'})
    def count(step):
        time.sleep(4); n={t:w.runs(t) for t in w.tests}; log('UPGRADE',r,arm,step,json.dumps(n))
        with lock: table.append(dict(runner=r,scene='upgrade',step='runs: '+step,test='all',arm=arm,wait=json.dumps(list(n.values())),now='',hand='-',runs=sum(n.values()),took=0,fault='',why=''))
    w.sq('start'); w.check('first'); count('first')
    w.worktree(); w.check('second worktree',w=1); count('second worktree')
    w.put('fixtures/in/value','2'); w.check('the source changed')   # a wrong pass is saved here by recorder 10
    for i in(0,1): w.sq('stop',w=i)
    w.bin=str(PK/'repair'/'bin/squeal'); w.sq('start'); w.sq('start',w=1)
    w.check('after the update'); count('after the update')
    w.check('second worktree after the update',w=1); count('second worktree after the update')
    for n in(1,2):
        for i in(0,1): w.sq('stop',w=i)
        w.sq('start'); w.sq('start',w=1); w.check(f'restart {n}'); w.check(f'second worktree, restart {n}',w=1); count(f'restart {n}')
    w.put('fixtures/in/value','1'); w.check('the source back'); count('the source back')
    return w
SC['upgrade']=upgrade

def deref(kept,call):
    """A copy with a filter that follows links: the folder `other` behind a link is in the copy, or the filter leaves the link out."""
    name=f"filter and dereference, {call}, link {'kept' if kept else 'left out'}"
    def run(r,arm):
        opts="{recursive:true,dereference:true,filter:(s)=>!/%s$/.test(s)}"%('none' if kept else '[\\\\/]l')
        do="fs.cpSync('fixtures',d+'/c',%s);"%opts if call=='sync' else "await fs.promises.cp('fixtures',d+'/c',%s);"%opts
        want="fs.readFileSync(d+'/c/l/value','utf8')==='1'&&fs.readdirSync(d+'/c/l').length===1" if kept else "!fs.existsSync(d+'/c/l')"
        body=OSD+do+"const ok=fs.readFileSync(d+'/c/in/value','utf8')==='1'&&"+want+";fs.rmSync(d,{recursive:true});if(!ok)throw Error('value');"
        w=World(name,r,arm,{A:T(r,body),'fixtures/in/value':'1','other/value':'1'},extra=lambda w:os.symlink('../other',w.trees[0]/'fixtures/l'))
        w.sq('start'); w.check('first'); w.put('other/value','2'); w.check('behind the link changed'); w.put('other/value','1'); w.check('back'); w.put('other/extra','x'); w.check('a new file behind the link')
        w.put('fixtures/in/value','2'); w.check('the source changed'); return w
    SC[name]=run
for k in(True,False):
    for c in('sync','promise'): deref(k,c)
def mixed(r,arm):
    """More than 200 test files, an edit every 2 s. Two tests write a declared file of their own, one copies a folder, one makes a name from the time, one reads what another writes."""
    N=230; jsn=lambda f:f"fs.writeFileSync('gen/{f}.json',JSON.stringify({{ok:true,at:String(process.hrtime.bigint())}}));await new Promise(r=>setTimeout(r,500));"
    fs={A:T(r,jsn('a')),B:T(r,jsn('b')+"if(JSON.parse(fs.readFileSync('gen/b.json','utf8')).ok!==true)throw Error('ok');"),
        C:T(r,"const d='out/t-c'+Date.now();fs.mkdirSync(d);fs.cpSync('fixtures',d+'/c',{recursive:true});const x=fs.readFileSync(d+'/c/in/value','utf8');fs.rmSync(d,{recursive:true});if(x!=='1')throw Error('value');"),
        'test/d.test.js':T(r,"const d='out/t-d'+Date.now();fs.mkdirSync(d);fs.writeFileSync(d+'/f','x');"),
        E:T(r,"if(JSON.parse(fs.readFileSync('gen/a.json','utf8')).ok!==true)throw Error('ok');"),
        'fixtures/in/value':'1','gen/a.json':'{"ok":true}','gen/b.json':'{"ok":true}'}
    for i in range(N): fs[f'test/x{i}.test.js']=T(r,'')
    conf=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),runtimeFiles=[dict(project='' if r!='jest' else 'jest',tests=[f'test/{x}.test.js'],paths=[f'gen/{x}.json'],createdByRun=False) for x in 'ab'])
    if r=='jest': conf['jest']=[dict(name='jest',config='jest.config.js',include=['test/**/*.test.js'])]
    fs['squeal.config.json']=json.dumps(conf)
    w=World('mixed',r,arm,fs); w.sq('start'); five=[A,B,C,'test/d.test.js',E,'test/x7.test.js']
    c,o,e,t=w.sq('run','--all','--wait',300000,limit=400); log('MIXED',r,arm,'first',c,t,(o+e)[-200:])
    total=lambda: sum(n for (n,) in w.q('select count(*) from runs'))
    def rest(step):
        time.sleep(6); n=total(); time.sleep(15); more=total()-n; per={t:w.runs(t) for t in five}
        log('REST',r,arm,step,'runs in 15 s at rest',more,json.dumps(per))
        with lock: table.append(dict(runner=r,scene='mixed',step='at rest after: '+step,test='all',arm=arm,wait=f'{more} runs in 15 s',now='',hand='-',runs=sum(per.values()),took=0,fault='',why=''))
    w.check('first',tests=five); rest('first')
    def steady(end,n=10):
        for i in range(n):
            last=i==n-1
            if i%5==3: w.put('test/a.test.js',fs[A]+f'// {end} {i}\n')
            elif i%5==4: w.put('fixtures/other',str((end,i)))
            else: w.put('src/m.js',src(r,(1,2)[i%2])+f'// {end} {i}\n')
            if last: w.put('src/m.js',src(r,end)+f'// {end} last\n')
            time.sleep(2)
    steady(2); w.check('steady edits, then broken',tests=five,wait=120000); rest('broken')
    steady(1); w.check('steady edits, then mended',tests=five,wait=120000); rest('mended')
    w.put('fixtures/in/value','2'); w.check('the copied source broken',tests=five); w.put('fixtures/in/value','1'); w.check('the copied source back',tests=five)
    w.put('gen/a.json','{"ok":false}'); w.check('a program writes the declared file',tests=five); rest('program')
    return w
SC['mixed']=mixed
def one(job):
    r,name,arm=job; w=None
    try: w=SC[name](r,arm)
    except Exception:
        log('ERROR',job); traceback.print_exc()
        with lock: table.append(dict(runner=r,scene=name,step='error',test='',arm=arm,wait='',now='',hand='',runs=0,took=0,fault='ERROR',why=''))
    finally:
        for i in range(len(w.trees) if w else 0):
            with contextlib.suppress(Exception): w.sq('stop',w=i)
        if w: shutil.rmtree(w.b,ignore_errors=True)
runners=sys.argv[1].split(','); only=sys.argv[2].split(';') if len(sys.argv)>2 and sys.argv[2] else list(SC)
arms=['repair','base','stable']
with cf.ThreadPoolExecutor(int(os.environ.get('POOL') or (3 if MAC else 5))) as pool: list(pool.map(one,[(r,n,a) for r in runners for n in only for a in arms]))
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
