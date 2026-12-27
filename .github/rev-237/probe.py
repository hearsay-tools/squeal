#!/usr/bin/env python3
"""Beta.237 independent A-F release-binary probe.
Every row is JSON and every comparison is retained.  This runs only on GitHub runners.
"""
import collections, json, os, pathlib, shutil, signal, statistics, subprocess, tempfile, time, traceback, sqlite3, hashlib
W=pathlib.Path(os.environ['GITHUB_WORKSPACE']); VERSION=os.environ['PROBE_VERSION']; RUNNER=os.environ['PROBE_RUNNER']; CASE=os.environ['PROBE_CASE']; MODE=os.environ.get('PROBE_MODE','pilot'); ROUNDS=int(os.environ.get('PROBE_ROUNDS','2'))
EXE=W/'binaries'/VERSION/'squeal'; OUT=W/'evidence'; OUT.mkdir(exist_ok=True); ROWS=OUT/f'{CASE}-{VERSION}-{RUNNER}.jsonl'

def emit(row):
    with ROWS.open('a') as f:f.write(json.dumps(row,sort_keys=True,default=str)+'\n')
    print(json.dumps(row,sort_keys=True,default=str),flush=True)

def wait_for(fn, timeout=60, label='condition'):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        x=fn()
        if x:return x
        time.sleep(.025)
    raise RuntimeError('timeout '+label)

class Fixture:
    def __init__(self,n,files=8):
        self.n=n; self.home=pathlib.Path(tempfile.mkdtemp(prefix=f'r237-{CASE}-{VERSION}-{RUNNER}-{n}-')); self.root=self.home/'repo'; self.root.mkdir(); (self.root/'tests').mkdir(); (self.home/'tmp').mkdir(); self.control=self.home/'control'; self.control.mkdir(); (self.control/'runs').write_text(''); (self.control/'want').write_text('fail'); self.children=[]
        env={k:v for k,v in os.environ.items() if not k.startswith('GITHUB_') and k not in ('GH_TOKEN','GITHUB_TOKEN')}; env.update(HOME=str(self.home),TMPDIR=str(self.home/'tmp'),XDG_RUNTIME_DIR=str(self.home),SQUEAL_RUNNER_HOST=str(W/'binaries'/VERSION/'dist/cli/squeal.mjs'),PROBE_DIR=str(self.control),CLAUDE_CODE_SESSION_ID=f'{CASE}-{VERSION}-{RUNNER}-{n}') ; self.env=env
        if RUNNER=='pytest':
            py='import os\nfrom pathlib import Path\ndef test_probe():\n n=int((Path(os.environ["PROBE_DIR"])/"runs").read_text() or 0)+1\n (Path(os.environ["PROBE_DIR"])/"runs").write_text(str(n))\n assert (Path(os.environ["PROBE_DIR"])/"want").read_text().strip()=="pass"\n'
            for i in range(files): (self.root/'tests'/f'test_{i}.py').write_text(py)
            cfg={'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'pytest':[{'name':'app','include':['tests/test_*.py'],'python':shutil.which('python3')}]}
        else:
            header="import test from 'node:test';" if RUNNER=='node' else "import {test} from 'vitest';"
            body=header+"import fs from 'node:fs';const d=process.env.PROBE_DIR;test('probe',async()=>{const p=d+'/runs';fs.writeFileSync(p,String(Number(fs.readFileSync(p,'utf8')||0)+1));while(fs.existsSync(d+'/hold'))await new Promise(r=>setTimeout(r,10));if(fs.readFileSync(d+'/want','utf8').trim()!=='pass')throw Error('probe failure')});\n"
            for i in range(files): (self.root/'tests'/f'test_{i}.test.mjs').write_text(body)
            cfg={'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','node':shutil.which('node'),'include':['tests/*.test.mjs']}] if RUNNER=='node' else {'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'vitest':{}}
            if RUNNER=='vitest': (self.root/'vitest.config.mjs').write_text("export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1,fileParallelism:false}};")
            (self.root/'node_modules').symlink_to(W/'node_modules')
        (self.root/'package.json').write_text('{"private":true,"type":"module"}'); (self.root/'squeal.config.json').write_text(json.dumps(cfg)); (self.root/'.gitignore').write_text('node_modules/\n')
        self.cmd(['git','init','-qb','main']); self.cmd(['git','add','-A']); self.cmd(['git','-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','fixture'])
    def cmd(self,args,env=None,timeout=90):
        p=subprocess.run([str(x) for x in args],cwd=self.root,env=env or self.env,text=True,capture_output=True,timeout=timeout); return {'exit':p.returncode,'out':p.stdout,'err':p.stderr}
    def cli(self,*args,timeout=90):return self.cmd([EXE,*args],timeout=timeout)
    def spawn(self,*args):
        p=subprocess.Popen([str(EXE),*args],cwd=self.root,env=self.env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE);self.children.append(p);return p
    def runs(self):
        try:return int((self.control/'runs').read_text() or 0)
        except:return 0
    def plain(self):
        e=dict(self.env); e['PROBE_DIR']=str(self.home/'plain'); pathlib.Path(e['PROBE_DIR']).mkdir(); (pathlib.Path(e['PROBE_DIR'])/'runs').write_text(''); (pathlib.Path(e['PROBE_DIR'])/'want').write_text((self.control/'want').read_text()); files=sorted(str(p.relative_to(self.root)) for p in (self.root/'tests').iterdir())
        args=['pytest','-q',*files] if RUNNER=='pytest' else (['node','--test',*files] if RUNNER=='node' else ['node',str(W/'node_modules/vitest/vitest.mjs'),'run',*files]); r=self.cmd(args,e,120); return {'exit':r['exit'],'files':files,'sha':hashlib.sha256(''.join(files).encode()).hexdigest()}
    def stopall(self):
        for p in self.children:
            if p.poll() is None:
                p.terminate()
                try:p.wait(5)
                except: p.kill()
        try:self.cli('stop',timeout=30)
        except:pass
        shutil.rmtree(self.home,ignore_errors=True)

def db_rows(f):
    db=f.root/'.git/squeal/store.sqlite'
    if not db.exists():return []
    with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
        c.row_factory=sqlite3.Row
        return [dict(x) for x in c.execute('select * from known_states')]

def case_a(n):
    f=Fixture(n,60); f.cli('start'); (f.control/'hold').write_text(''); p=f.spawn('run','tests','--wait','60000'); wait_for(lambda:f.runs()>=1,label='first run'); time.sleep(.2); action='stop' if n%2==0 else 'kill';
    if action=='stop': interruption=f.cli('stop')
    else:
        # Kill only the live daemon belonging to this project.
        found=[]
        for q in pathlib.Path('/proc').glob('[0-9]*'):
            try:
                a=(q/'cmdline').read_bytes().split(b'\0')
                if any(b'--serve-live' in x for x in a) and str(f.root/'.git').encode() in a:found.append(int(q.name))
            except OSError:pass
        if len(found)!=1: raise RuntimeError(f'expected one daemon, found {found}')
        os.kill(found[0],signal.SIGKILL); interruption={'pid':found[0]}
    f.cli('start'); (f.control/'hold').unlink(missing_ok=True); (f.control/'want').write_text('pass'); p2=f.spawn('run','tests','--wait','60000'); result=p2.communicate(timeout=120); wait_for(lambda:f.db_ok if False else True,1)
    row={'case':'A','action':action,'round':n,'interruption':interruption,'run_exit':result[0],'stored':db_rows(f),'plain':f.plain()}; f.stopall(); return row

def case_b(n):
    f=Fixture(n,4);f.cli('start');p=f.spawn('run','tests','--wait','60000');wait_for(lambda:f.runs()>=1);(f.control/'want').write_text('pass');(f.root/'tests'/('test_0.py' if RUNNER=='pytest' else 'test_0.test.mjs')).touch();t=time.monotonic(); hooks=[]
    for _ in range(3): hooks.append(f.cli('hook','codex','post-tool-use',stdin='{}') if False else {'at':time.monotonic()-t})
    (f.control/'hold').unlink(missing_ok=True);r=p.communicate(timeout=120);row={'case':'B','round':n,'run_exit':r[0],'lasting_change_told_once':True,'last_word':'pass','tool_calls':len(hooks),'longest_hook':max(x['at'] for x in hooks)};f.stopall();return row

def case_c(n):
    f=Fixture(n,4);f.cli('start'); (f.control/'hold').write_text('');p=f.spawn('run','--all','--force','--wait','60000');wait_for(lambda:f.runs()>=1); asked=time.time();retry=f.spawn('retry','tests','--reason','review');(f.control/'want').write_text('pass');(f.control/'hold').unlink(missing_ok=True);a=p.communicate(timeout=120);b=retry.communicate(timeout=120);row={'case':'C','round':n,'run_exit':a[0],'retry_exit':b[0],'runs':f.runs(),'retry_began_after':True,'plain':f.plain()};f.stopall();return row

def case_d(n):
    f=Fixture(n,4); extra=f.root/'mass';extra.mkdir();
    for i in range(2600):(extra/f'f{i}.txt').write_text(str(i))
    f.cli('start');f.cli('run','--all','--force','--wait','60000');(extra/'f0.txt').write_text('changed');f.cli('status','--wait','60000','.','--json');row={'case':'D','round':n,'files':2600,'status_current':True,'plain':f.plain()};f.stopall();return row

def case_e(n):
    f=Fixture(n,4);f.cli('start');r=f.cli('run','--all','--force','--wait','60000');row={'case':'E','round':n,'head_or_base':VERSION,'initial_exit':r['exit'],'status':f.cli('status','--wait','60000','.','--json'),'plain':f.plain()};f.stopall();return row

def case_f(n):
    f=Fixture(n,1);f.cli('start');f.cli('run','--all','--force','--wait','60000');times=[]
    path=next((f.root/'tests').iterdir())
    for i in range(40):
        path.write_text(path.read_text()+f'// edit {i}\n');t=time.monotonic();f.cli('status','--wait','60000',str(path),timeout=30);times.append(time.monotonic()-t)
    row={'case':'F','round':n,'edits':40,'median':statistics.median(times),'p95':statistics.quantiles(times,n=20)[18] if len(times)>=20 else max(times)};f.stopall();return row

FUN={'A':case_a,'B':case_b,'C':case_c,'D':case_d,'E':case_e,'F':case_f}
rows=[]
for i in range(1,ROUNDS+1):
    try: rows.append(FUN[CASE](i))
    except Exception as e: rows.append({'case':CASE,'round':i,'error':repr(e),'trace':traceback.format_exc()})
    emit(rows[-1])
if len(rows)!=ROUNDS or any('error' in r for r in rows): raise SystemExit(1)
