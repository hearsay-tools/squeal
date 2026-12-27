import os, sys, json, time, sqlite3, subprocess as sp, random, shutil, threading, traceback, signal
from pathlib import Path
from collections import Counter

REPO=Path(os.environ['GITHUB_WORKSPACE']); OUT=REPO/'evidence'; OUT.mkdir(exist_ok=True)
BINROOT=REPO/'binaries'; TOOLS=REPO/'tools'; NODE=shutil.which('node'); PY=str(TOOLS/'venv/bin/python')
RUNNER=sys.argv[1]; SHARD=int(sys.argv[2]); MODE=sys.argv[3] if len(sys.argv)>3 else 'pilot'
os.environ.update(GIT_AUTHOR_NAME='Independent reviewer',GIT_AUTHOR_EMAIL='review@example.test',GIT_COMMITTER_NAME='Independent reviewer',GIT_COMMITTER_EMAIL='review@example.test',GIT_NO_REPLACE_OBJECTS='1',PYTHONDONTWRITEBYTECODE='1')

def command(args,cwd,env=None,timeout=120,input=None):
    t=time.time_ns(); p=sp.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,text=True,timeout=timeout,input=input)
    return {'cmd':list(map(str,args)), 'exit':p.returncode,'out':p.stdout,'err':p.stderr,'begin':t,'end':time.time_ns()}

def readlines(p):
    try:return [json.loads(s) for s in p.read_text().splitlines() if s]
    except (OSError,ValueError):return []

class Project:
    def __init__(self,version,name,count=240,copy=None):
        self.version=version; self.d=OUT/f'{RUNNER}-{SHARD}'/version/name;self.w=self.d/'w';self.n=count
        self.d.mkdir(parents=True,exist_ok=True); self.log=[]; self.bin=BINROOT/version/'squeal'
        self.env=os.environ.copy();self.env['SQUEAL_RUNNER_HOST']=str(BINROOT/version/'dist/cli/squeal.mjs')
        self.env['SQUEAL_PROBE_TRACE']=str(self.d/'trace.jsonl');self.env['SQUEAL_PROBE_GATE']=str(self.d/'gate')
        if copy:
            shutil.copytree(copy.w,self.w,ignore=shutil.ignore_patterns('.git','node_modules','__pycache__','.pytest_cache','.scratch'))
        else:
            self.w.mkdir(); (self.w/'src').mkdir();(self.w/'tests').mkdir();(self.w/'.scratch').mkdir()
            (self.w/'package.json').write_text(json.dumps({'name':'independent-review','version':'1.0.0','private':True,'type':'commonjs'}))
            (self.w/'.gitignore').write_text('node_modules/\n.scratch/\n__pycache__/\n.pytest_cache/\n')
            for n in range(count):
                self.module(n,1);self.test(n,1)
            self.config(1)
        (self.w/'node_modules').symlink_to(TOOLS/'node_modules')
        (self.w/'.scratch').mkdir(exist_ok=True)
        for args in [['git','init','-q'],['git','add','-A'],['git','commit','-qm','fixture']]:
            x=self.run(args);assert x['exit']==0,x
        self.db=self.w/'.git/squeal/store.sqlite'

    def run(self,args,**kw):
        x=command(args,self.w,env=self.env,**kw);self.log.append(x);return x
    def cli(self,*args,**kw):return self.run([self.bin,*args],**kw)
    def hook(self,event='PostToolUse'):
        name={'SessionStart':'session-start','UserPromptSubmit':'user-prompt-submit','PostToolUse':'post-tool-batch'}[event]
        payload=json.dumps({'cwd':str(self.w),'session_id':self.d.name,'hook_event_name':event,'source':'startup','prompt':'continue'})
        return self.cli('hook','claude-code',name,input=payload,timeout=30)
    def path(self,n):return f'tests/test_{n:03}.py' if RUNNER=='pytest' else f'tests/t{n:03}.test.'+('mjs' if RUNNER in ('node','vitest') else 'cjs')
    def module(self,n,value):
        ext='py' if RUNNER=='pytest' else ('mjs' if RUNNER in ('node','vitest') else 'cjs')
        text=f'N={value}\n' if RUNNER=='pytest' else (f'export const N={value};\n' if ext=='mjs' else f'exports.N={value};\n')
        (self.w/f'src/mod_{n:03}.{ext}').write_text(text)
    def config(self,value):
        cfg={'vitest':{'exclude':['**/*']},'runner':{'tierSize':4},'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
        if RUNNER=='vitest':
            cfg['vitest']={};(self.w/'vitest.config.mjs').write_text(f"export default {{define:{{PROBE_CONFIG:'{value}'}},test:{{cache:false,include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1}}}};")
        if RUNNER=='node':cfg['nodeTest']=[{'name':'app','node':NODE,'include':['tests/*.test.mjs'],'env':{'PROBE_CONFIG':str(value)}}]
        if RUNNER=='jest':
            cfg['jest']=[{'name':'app','config':'jest.config.cjs','include':['tests/*.test.cjs']}]
            (self.w/'jest.config.cjs').write_text(f"module.exports={{testEnvironment:'node',testMatch:['<rootDir>/tests/*.test.cjs'],globals:{{PROBE_CONFIG:{value}}},maxWorkers:2,cache:false}};")
        if RUNNER=='pytest':
            cfg['pytest']=[{'name':'app','python':PY,'include':['tests/test_*.py'],'batchSize':1}]
            (self.w/'pytest.ini').write_text('[pytest]\nprobe_value = '+str(value)+'\n')
            (self.w/'conftest.py').write_text("def pytest_addoption(parser):\n    parser.addini('probe_value','value',default='1')\n")
        (self.w/'squeal.config.json').write_text(json.dumps(cfg))
    def test(self,n,expect):
        # The assertion's observable result is logged by the plain runner too.
        # Both endpoints use wall nanoseconds on the same host.
        if RUNNER=='pytest':
            source=f'''import os,time,json
from pathlib import Path
from src.mod_{n:03} import N
def test_it(request):
    trace=os.environ['SQUEAL_PROBE_TRACE']
    def tell(phase,ok=None):
        with open(trace,'a') as f: f.write(json.dumps(dict(id={n},phase=phase,at=time.time_ns(),ok=ok,pid=os.getpid()))+'\\n')
    tell('start')
    gate=Path(os.environ['SQUEAL_PROBE_GATE'])
    while gate.exists(): time.sleep(.002)
    time.sleep(.003)
    Path('.scratch/own-{n}').write_text('own')
    ok=N=={expect} and request.config.getini('probe_value')=='1' and not Path('src/new-{n}.json').exists()
    tell('end',ok)
    assert ok
'''
        else:
            prefix="import {it as test} from 'vitest';import fs from 'node:fs';" if RUNNER=='vitest' else ("import test from 'node:test';import fs from 'node:fs';" if RUNNER=='node' else "const fs=require('node:fs');")
            prefix+=f"import {{N}} from '../src/mod_{n:03}.mjs';" if RUNNER in ('node','vitest') else f"const {{N}}=require('../src/mod_{n:03}.cjs');"
            config="Number(process.env.PROBE_CONFIG)" if RUNNER=='node' else 'PROBE_CONFIG'
            source=prefix+f'''
const tell=(phase,ok=null)=>fs.appendFileSync(process.env.SQUEAL_PROBE_TRACE,JSON.stringify({{id:{n},phase,at:Date.now()*1e6,ok,pid:process.pid}})+'\\n');
test('check {n}',async()=>{{tell('start');while(fs.existsSync(process.env.SQUEAL_PROBE_GATE))await new Promise(r=>setTimeout(r,2));await new Promise(r=>setTimeout(r,3));fs.writeFileSync('.scratch/own-{n}','own');const ok=N==={expect}&&{config}===1&&!fs.existsSync('src/new-{n}.json');tell('end',ok);if(!ok)throw Error('wrong {n}');}});
'''
        (self.w/self.path(n)).write_text(source)

    def query(self,q):
        if not self.db.exists():return []
        c=sqlite3.connect(f'file:{self.db}?mode=ro',uri=True,timeout=1)
        try:return c.execute(q).fetchall()
        except sqlite3.Error:return []
        finally:c.close()
    def rows(self):
        return self.query("select c.test_path,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where c.kind='test'")
    def counts(self):return self.query('select end_state,count(*) from runs group by end_state')
    def settle(self,timeout=360):
        deadline=time.monotonic()+timeout;last=None;since=time.monotonic()
        while time.monotonic()<deadline:
            rows=self.rows();key=json.dumps(rows)
            if key!=last:last=key;since=time.monotonic()
            if len(rows)==self.n and all(r[2]=='current' for r in rows) and time.monotonic()-since>1.5:
                s=self.cli('status','--wait','60000','--json','--full')
                try:v=json.loads(s['out'])
                except ValueError:v={}
                if v.get('testFileCounts',{}).get('current')==self.n and not any(v.get('testFilesByPhase',{}).get(k,0) for k in ('running','queued')):
                    return {'rows':self.rows(),'status':v,'counts':self.counts()}
            time.sleep(.08)
        raise TimeoutError('not settled '+str(self.rows())[:1000]+' '+self.cli('status','--json')['out'][:2000])
    def start(self):
        x=self.cli('start');assert x['exit']==0,x
    def stop(self):return self.cli('stop',timeout=40)
    def plain(self):
        trace=self.d/'plain.jsonl';self.env['SQUEAL_PROBE_TRACE']=str(trace)
        if RUNNER=='vitest':cmd=[NODE,TOOLS/'node_modules/vitest/vitest.mjs','run']
        if RUNNER=='node':cmd=[NODE,'--test','--test-concurrency=4',*sorted(self.w.glob('tests/*.test.mjs'))];self.env['PROBE_CONFIG']=json.loads((self.w/'squeal.config.json').read_text())['nodeTest'][0]['env']['PROBE_CONFIG']
        if RUNNER=='jest':cmd=[NODE,TOOLS/'node_modules/jest/bin/jest.js','--runInBand','--no-cache']
        if RUNNER=='pytest':cmd=[PY,'-m','pytest','-q']
        result=self.run(cmd,timeout=240);self.env['SQUEAL_PROBE_TRACE']=str(self.d/'trace.jsonl')
        rows={self.path(r['id']):('pass' if r['ok'] else 'fail') for r in readlines(trace) if r['phase']=='end'}
        assert len(rows)==self.n,(len(rows),self.n,result)
        assert (result['exit']==0)==all(v=='pass' for v in rows.values()),result
        return {'rows':rows,'exit':result['exit']}
    def save(self,result):
        (self.d/'result.json').write_text(json.dumps(result,indent=2));(self.d/'commands.json').write_text(json.dumps(self.log,indent=2))
        if self.db.exists():
            c=sqlite3.connect(self.db);b=sqlite3.connect(self.d/'store.sqlite');c.backup(b);b.close();c.close()
    def close(self):
        try:self.stop()
        except Exception:pass

def equal(actual,plain):
    got={r[0]:r[1] for r in actual['rows'] if r[2]=='current'}
    return {f:{'squeal':got.get(f),'plain':v} for f,v in plain['rows'].items() if got.get(f)!=v}

def editing(version,rep):
    p=Project(version,f'edit-{rep}');rng=random.Random(103400+rep);result={'kind':'edit','version':version,'seed':103400+rep,'edits':[]}
    try:
        p.start();deadline=time.monotonic()+90
        while not readlines(p.d/'trace.jsonl'):
            assert time.monotonic()<deadline,'no starts';time.sleep(.005)
        for k in range(12):
            time.sleep(rng.uniform(.005,.04));seen=[r for r in readlines(p.d/'trace.jsonl') if r['phase']=='end'];n=seen[-1]['id'] if seen and k%2==0 else rng.randrange(p.n)
            action=k%6;before=time.time_ns()
            if action==0:p.module(n,0)
            if action==1:p.test(n,0)
            if action==2:
                p.module(n,0);time.sleep(.003);p.module(n,1)
            if action==3:
                (p.w/f'src/new-{n}.json').write_text('{}')
            if action==4:
                p.config(0);time.sleep(.005);p.config(1)
            if action==5:
                pkg=json.loads((p.w/'package.json').read_text());pkg['version']=f'1.0.{k+1}';(p.w/'package.json').write_text(json.dumps(pkg));p.module(n,1)
            result['edits'].append({'step':k,'action':action,'id':n,'at':before,'after_end_ms':(before-seen[-1]['at'])/1e6 if seen else None})
        result['final']=p.settle();p.stop();result['plain']=p.plain();result['differences']=equal(result['final'],result['plain'])
        fresh=Project(version,f'fresh-{rep}',copy=p)
        try:
            fresh.start();result['fresh']=fresh.settle();fresh.stop();result['fresh_differences']=equal(result['fresh'],result['plain']);fresh.save({'kind':'fresh','final':result['fresh']})
        finally:fresh.close()
    finally:p.close();p.save(result)
    print(json.dumps({'event':'edit','version':version,'rep':rep,'differences':result.get('differences'),'fresh_differences':result.get('fresh_differences')}),flush=True)
    return result

def latency(version,rep):
    p=Project(version,f'latency-{rep}',count=200);p.module(0,0);result={'kind':'latency','version':version,'rep':rep}
    try:
        (p.d/'gate').write_text('hold until the consumer has an active turn')
        result['register']=p.hook('SessionStart');result['prompt']=p.hook('UserPromptSubmit');p.start()
        (p.d/'gate').unlink();deadline=time.monotonic()+180;target=None
        # No foreground status reader while waiting for the failure to finish.
        while time.monotonic()<deadline:
            fails=[r for r in readlines(p.d/'trace.jsonl') if r['phase']=='end' and r['id']==0 and r['ok'] is False]
            if fails:target=fails[0];break
            time.sleep(.005)
        assert target,'failure did not run'
        result['failure_end']=target
        # A named waiter and a hook are started beside one another, once per failure.
        attempts=[]
        def deliver():
            deadline=time.monotonic()+45
            while time.monotonic()<deadline:
                h=p.hook();attempts.append(h)
                if 'FAIL' in h['out']:return h
                time.sleep(.025)
            raise TimeoutError('no failure message after hooks: '+str(attempts[-2:]))
        with __import__('concurrent.futures').futures.ThreadPoolExecutor(2) as pool:
            hook=pool.submit(deliver);waiter=pool.submit(p.cli,'status','--wait','60000',p.path(0),'--json')
            result['hook']=hook.result();result['waiter']=waiter.result()
        result['hook_attempts']=attempts
        result['hook_ms']=(result['hook']['end']-target['at'])/1e6;result['wait_ms']=(result['waiter']['end']-target['at'])/1e6
        result['final']=p.settle()
    finally:p.close();p.save(result)
    print(json.dumps({'event':'latency','version':version,'rep':rep,'hook_ms':result['hook_ms'],'wait_ms':result['wait_ms']}),flush=True)
    return result

def daemon_pid(p):
    # Only the dedicated native daemon executable, never runner/CLI processes.
    for proc in Path('/proc').glob('[0-9]*'):
        try:
            argv=(proc/'cmdline').read_bytes().split(b'\0');exe=os.readlink(proc/'exe')
            if str(p.bin)==exe and any(b'--serve-live' in a for a in argv) and str(p.w).encode() in b' '.join(argv):return int(proc.name)
        except OSError:pass
    # ps has the clone owner's PID even when the daemon has no root in argv.
    x=p.cli('ps','--json');v=json.loads(x['out'])
    (p.d/'ps.json').write_text(json.dumps(v,indent=2))
    candidates=[]
    for proc in Path('/proc').glob('[0-9]*'):
        try:
            argv=(proc/'cmdline').read_bytes().split(b'\0');exe=os.readlink(proc/'exe')
            if str(p.bin)==exe and any(b'--serve-live' in a for a in argv):candidates.append(int(proc.name))
        except OSError:pass
    assert len(candidates)==1,('daemon pid',candidates,v)
    return candidates[0]

def interruption(version,rep,kind='kill'):
    p=Project(version,f'{kind}-{rep}');rng=random.Random(73000+rep);result={'kind':kind,'version':version,'rep':rep}
    try:
        p.start();deadline=time.monotonic()+120;goal=rng.randrange(1,70)
        while len([r for r in readlines(p.d/'trace.jsonl') if r['phase']=='end'])<goal:
            assert time.monotonic()<deadline,'no test completions';time.sleep(.005)
        time.sleep(rng.uniform(0,.045));before=readlines(p.d/'trace.jsonl');result['before']=p.rows();result['counts_before']=p.counts()
        if kind=='kill':
            pid=daemon_pid(p);result['killed_pid']=pid;os.kill(pid,signal.SIGKILL);time.sleep(.5)
        elif kind=='stop':result['stop']=p.stop()
        elif kind=='branch':
            result['branch']=p.run(['git','switch','-c','other']);p.module(0,0);p.run(['git','add','src']);p.run(['git','commit','-qm','branch edit'])
        p.module(1,0);p.start();result['final']=p.settle();p.stop();result['plain']=p.plain();result['differences']=equal(result['final'],result['plain'])
        ended=[r['id'] for r in readlines(p.d/'trace.jsonl') if r['phase']=='end'];result['duplicate_files']=sum(n>1 for n in Counter(ended).values());result['unsaved_at_cut']=max(0,len([r for r in before if r['phase']=='end'])-len(result['before']))
        time.sleep(.2);result['scratch_remaining']=p.query('select count(*) from runs where ended_at is null')
    finally:p.close();p.save(result)
    print(json.dumps({'event':kind,'version':version,'rep':rep,'duplicates':result.get('duplicate_files'),'differences':result.get('differences')}),flush=True)
    return result

def large(version):
    p=Project(version,'large-reports',count=20);result={'kind':'large','version':version,'samples':[]}
    for n in range(20):
        path=p.w/p.path(n)
        path.write_text(path.read_text().replace("tell('start');", "tell('start');fs.writeSync(1,'X'.repeat(12*1024*1024));"))
    try:
        p.start();deadline=time.monotonic()+120;bad=False;first=None
        while time.monotonic()<deadline:
            trace=readlines(p.d/'trace.jsonl');starts=sum(r['phase']=='start' for r in trace);ends=sum(r['phase']=='end' for r in trace)
            committed=p.query('select count(*) from runs where ended_at is not null');saved=committed[0][0] if committed else 0
            sample={'at':time.time_ns(),'started':starts,'ended':ends,'saved':saved};result['samples'].append(sample)
            if saved and first is None:first=sample
            if starts>4 and saved==0:bad=True
            if ends>=20:break
            time.sleep(.005)
        result['final']=p.settle();result['started_before_first_save']=first;result['refilled_before_save']=bad
        assert all(r[1:] == ['pass','current'] or tuple(r[1:])==('pass','current') for r in result['final']['rows'])
    finally:p.close();p.save(result)
    print(json.dumps({'event':'large','version':version,'first_save':first,'refilled_before_save':bad}),flush=True)
    return result

def main():
    if MODE=='diag':
        for v in ('head','base'):
            p=Project(v,'diagnostic',count=16)
            try:
                print('START',v,p.cli('start'),flush=True)
                for n in range(8):
                    time.sleep(2);print('STATUS',v,n,p.cli('status','--json','--full'),p.rows(),flush=True)
                print('PLAIN',p.plain(),flush=True)
            finally:p.close();p.save({'kind':'diagnostic','rows':p.rows()})
        return
    results=[];errors=[]
    def case(fn,*args):
        try:results.append(fn(*args))
        except Exception:
            text=traceback.format_exc();errors.append({'fn':fn.__name__,'args':args,'error':text});print(text,flush=True)
    edits=range(SHARD*4,SHARD*4+(1 if MODE=='pilot' else 4))
    failures=range(SHARD*3,SHARD*3+(1 if MODE=='pilot' else (3 if SHARD<2 else 2)))
    for rep in edits:
        for v in ('head','base'):case(editing,v,rep)
    if True:
        for rep in failures:
            for v in ('head','base'):case(latency,v,rep)
        for rep in failures:
            for v in ('head','base'):case(interruption,v,rep)
        if SHARD==0:
            for kind in ('stop','branch'):
                for v in ('head','base'):case(interruption,v,40,kind)
            if RUNNER=='node':
                for v in ('head','base'):case(large,v)
    summary={'runner':RUNNER,'shard':SHARD,'mode':MODE,'results':results,'errors':errors}
    (OUT/f'summary-{RUNNER}-{SHARD}.json').write_text(json.dumps(summary,indent=2))
    print('COMPLETE',RUNNER,SHARD,'results',len(results),'errors',len(errors),flush=True)
    sys.exit(bool(errors))
if __name__=='__main__':main()
