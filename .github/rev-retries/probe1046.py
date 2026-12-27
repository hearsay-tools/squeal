"""Independent release-binary evidence for row 1046. Run only on GitHub runners."""
import collections, hashlib, json, os, shutil, signal, sqlite3, subprocess as sp, sys, tempfile, time, traceback
from pathlib import Path

HERE = Path(os.environ['GITHUB_WORKSPACE'])
VERSION = sys.argv[1]
RUNNER = sys.argv[2] if len(sys.argv) > 2 else 'node'
REPS = int(sys.argv[3]) if len(sys.argv) > 3 else 30
OUT = HERE / 'evidence1046'; OUT.mkdir(exist_ok=True)
BIN = HERE / 'binaries' / VERSION / 'squeal'
RESULTS = OUT / f'{VERSION}-{RUNNER}.jsonl'


def now(): return time.time_ns() // 1_000_000

def wait(fn, label, timeout=30):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        value = fn()
        if value: return value
        time.sleep(.025)
    raise RuntimeError('timeout: ' + label)


def emit(row):
    with RESULTS.open('a') as f: f.write(json.dumps(row) + '\n')
    print(json.dumps(row), flush=True)


class Project:
    def __init__(self, case, round):
        self.case, self.round = case, round
        self.home = Path(tempfile.mkdtemp(prefix=f'r1046-{VERSION}-{RUNNER}-{case}-{round}-'))
        self.root = self.home / 'repo'; self.root.mkdir(); (self.home/'tmp').mkdir()
        (self.root/'tests').mkdir(); (self.root/'node_modules').mkdir()
        self.control = self.home/'control'; self.control.mkdir()
        (self.control/'runs').write_text(''); (self.control/'want').write_text('fail')
        self.env = {k:v for k,v in os.environ.items() if k not in ('GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN')}
        self.env.update(SQUEAL_RUNNER_HOST=str(HERE/'binaries'/VERSION/'dist/cli/squeal.mjs'),
                        PROBE_DIR=str(self.control), CLAUDE_CODE_SESSION_ID=f'{case}-{round}',
                        TMPDIR=str(self.home/'tmp'), XDG_RUNTIME_DIR=str(self.home))
        self.children = []; self.log = []; self.edits = []
        cfg = {'baseline':{'onStart':'lookup-only'}, 'coverage':{'enabled':False}, 'vitest':{'exclude':['**/*']}}
        header = "import test from 'node:test';"
        if RUNNER == 'node':
            cfg['nodeTest'] = [{'name':'app','node':shutil.which('node'),'include':['tests/*.test.mjs']}]
        else:
            cfg['vitest'] = {}; header = "import {test} from 'vitest';"
            for name in ('vitest','@vitest'):
                (self.root/'node_modules'/name).symlink_to((HERE/'node_modules'/name).resolve())
            (self.root/'vitest.config.mjs').write_text("export default {test:{include:['tests/*.test.mjs'],minWorkers:1,maxWorkers:1}};")
        self.text = header + """import fs from 'node:fs'; import path from 'node:path';
const d=process.env.PROBE_DIR;
fs.appendFileSync(path.join(d,'runs'),'x'); const n=fs.readFileSync(path.join(d,'runs'),'utf8').length;
const want=fs.readFileSync(path.join(d,'want'),'utf8').trim();
fs.appendFileSync(path.join(d,'trace'),JSON.stringify({n,want,at:Date.now(),phase:'start'})+'\\n');
test('probe',async()=>{
 while(fs.existsSync(path.join(d,'hold'+n))) await new Promise(r=>setTimeout(r,10));
 fs.appendFileSync(path.join(d,'trace'),JSON.stringify({n,want,at:Date.now(),phase:'end'})+'\\n');
 if(want==='fail') throw Error('probe failure');
});
"""
        (self.root/'tests/probe.test.mjs').write_text(self.text)
        (self.root/'package.json').write_text('{"name":"review1046","private":true,"type":"module"}')
        (self.root/'.gitignore').write_text('node_modules/\n')
        (self.root/'squeal.config.json').write_text(json.dumps(cfg))
        for args in (['git','init','-q','-b','main'],['git','add','-A'],['git','-c','user.name=review','-c','user.email=review@example.test','commit','-qm','fixture']):
            result=self.command(args); assert result['exit']==0, result

    def command(self,args,env=None,timeout=75,input=None):
        at=now(); p=sp.run(list(map(str,args)),cwd=self.root,env=env or self.env,text=True,capture_output=True,timeout=timeout,input=input)
        row={'args':list(map(str,args)), 'begin':at,'at':now(),'exit':p.returncode,'out':p.stdout,'err':p.stderr}
        self.log.append(row); return row
    def cli(self,*args,**kw): return self.command([BIN,*args],**kw)
    def spawn(self,*args,env=None):
        p=sp.Popen([str(BIN),*args],cwd=self.root,env=env or self.env,text=True,stdout=sp.PIPE,stderr=sp.PIPE)
        self.children.append(p); return p
    def finish(self,p):
        out,err=p.communicate(timeout=70); return {'exit':p.returncode,'out':out,'err':err,'at':now()}
    def count(self): return len((self.control/'runs').read_bytes())
    def trace(self):
        try: return [json.loads(s) for s in (self.control/'trace').read_text().splitlines() if s]
        except FileNotFoundError: return []
    def sql(self,sql,args=()):
        db=self.root/'.git/squeal/store.sqlite'
        if not db.exists(): return []
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True,timeout=2) as c:
            c.row_factory=sqlite3.Row
            return [dict(r) for r in c.execute(sql,args)]
    def retries(self):
        rows=self.sql("select value from meta where key='retries'")
        return json.loads(rows[0]['value']) if rows else []
    def keys(self): return self.sql('select worktree_id,project,path,key,revision,pending from test_file_keys')
    def hold(self,n): (self.control/f'hold{n}').write_text('')
    def release(self,n): (self.control/f'hold{n}').unlink(missing_ok=True)
    def repair(self):
        at=now(); (self.control/'want').write_text('pass'); self.edits.append({'at':at,'kind':'external-repair'})
    def start(self):
        r=self.cli('start'); assert r['exit']==0,r
    def initial(self,held=True):
        if held: self.hold(2)
        child=self.spawn('run','tests','--wait','60000')
        wait(lambda:self.count()>=2,'second start')
        # Observe the failure through SQLite, without requesting additional work.
        wait(lambda:self.sql("select * from known_states where outcome='fail'"),'stored failure')
        return child
    def ask(self,sessions=1):
        children=[]
        for n in range(sessions):
            env=dict(self.env); env['CLAUDE_CODE_SESSION_ID']=f'{self.case}-{self.round}-{n}'
            children.append(self.spawn('retry','tests/probe.test.mjs','--reason','environment',env=env))
        replies=[self.finish(p) for p in children]
        assert all(r['exit']==0 for r in replies), replies
        wait(lambda:len(self.retries())==sessions,'retry count')
        wait(lambda:all(r.get('claim') for r in self.retries()),'retry claimed')
        return replies
    def ended(self): return wait(lambda:self.retries() and all(r.get('end') for r in self.retries()),'retry ended',45)
    def stable(self):
        result=self.cli('status','--wait','20000','tests/probe.test.mjs')
        time.sleep(.5); return result
    def plain(self):
        control=self.home/'plain'; control.mkdir(); (control/'runs').write_text(''); (control/'want').write_text((self.control/'want').read_text())
        env=dict(self.env); env['PROBE_DIR']=str(control)
        args=['node','--test','tests/probe.test.mjs'] if RUNNER=='node' else ['node',HERE/'node_modules/vitest/vitest.mjs','run','tests/probe.test.mjs']
        if self.case=='checkpoint':
            (control/'z-end').write_text(''); args.append('tests/z.test.mjs')
        result=self.command(args,env=env); result['testSha256']=hashlib.sha256((self.root/'tests/probe.test.mjs').read_bytes()).hexdigest()
        result['want']=(control/'want').read_text(); return result
    def evidence(self):
        raw=self.retries(); runs=self.sql('select id,revision,started_at,ended_at,end_state,test_files,checkpoint_id from runs order by rowid')
        for retry in raw:
            run=next((x for x in runs if x['id']==(retry.get('end') or {}).get('runId')),None)
            retry['observedRun']=run
            retry['runAfterAsk']=None if not run else run['started_at']>=retry['askedAt']
        return {'began':self.count(),'trace':self.trace(),'retryRows':raw,'runs':runs,'keys':self.keys(),
                'known':self.sql('select worktree_id,check_id,outcome,validity,pending_phase,observed_at from known_states'),
                'edits':self.edits,'commands':self.log}
    def kill(self):
        found=[]
        for proc in Path('/proc').glob('[0-9]*'):
            try:
                args=(proc/'cmdline').read_bytes().split(b'\0')
                if any(a.startswith(b'--serve-live') for a in args) and str(self.root/'.git').encode() in args: found.append(int(proc.name))
            except OSError: pass
        assert len(found)==1,found
        os.kill(found[0],signal.SIGKILL); time.sleep(.3); return {'pid':found[0],'at':now()}
    def close(self):
        for p in self.children:
            if p.poll() is None:
                try:p.terminate(); p.wait(2)
                except Exception:pass
        try:self.cli('stop')
        except Exception:pass
        # All intended diagnostic files are in the published evidence, before cleanup.
        shutil.rmtree(self.home,ignore_errors=True)


def scenario(case,n):
    p=Project(case,n); row={'version':VERSION,'runner':RUNNER,'case':case,'round':n,'start':now()}
    try:
        p.start()
        if case in ('one','two','edit','stop','kill'):
            initial=p.initial(); row['keyBefore']=p.keys(); row['asked']=p.ask(2 if case=='two' else 1)
            if case=='edit':
                p.repair(); at=now(); (p.root/'tests/probe.test.mjs').write_text(p.text+'\n// tracked edit while retry waits\n')
                p.edits.append({'kind':'test-edit','at':at}); p.release(2)
                row['status']=p.stable()
                wait(lambda:p.keys() and p.keys()[0]['key']!=row['keyBefore'][0]['key'] and all(not r.get('claim') for r in p.retries()),'old key claim released')
                row['lapsed']=True
            elif case in ('stop','kill'):
                row['interruptedAt']=now()
                row['interruption']=p.cli('stop') if case=='stop' else p.kill()
                row['beforeRestart']=p.retries(); p.repair(); p.release(2); p.start(); p.ended(); row['status']=p.stable()
                before=p.evidence(); p.cli('stop'); p.start(); time.sleep(.6)
                row['secondRestartBeganBefore']=before['began']; row['secondRestartBeganAfter']=p.count()
                row['endStableAfterRestart']=before['retryRows']==p.evidence()['retryRows']
            else:
                p.repair(); p.release(2); p.ended(); row['status']=p.stable()
            row['initial']=p.finish(initial)
        elif case in ('forced','checkpoint'):
            initial=p.initial(held=False); row['initial']=p.finish(initial)
            wait(lambda:len(p.sql('select id from runs where ended_at is not null'))>=2,'initial two ended')
            if case=='forced':
                p.hold(3); forced=p.spawn('run','--all','--force','--wait','60000')
                wait(lambda:p.count()>=3,'forced start'); row['asked']=p.ask()
                p.repair(); p.release(3); p.ended(); row['forced']=p.finish(forced)
            else:
                # Add a second, held file before the checkpoint. Its slow lane lets
                # the ordinary retry run while the full checkpoint still waits.
                (p.root/'tests/z.test.mjs').write_text("import test from 'node:test';import fs from 'node:fs';const d=process.env.PROBE_DIR;test('gate',async()=>{fs.writeFileSync(d+'/z-start','');while(!fs.existsSync(d+'/z-end'))await new Promise(r=>setTimeout(r,10));});")
                config=json.loads((p.root/'squeal.config.json').read_text());config['slow']={'include':['tests/z.test.mjs']}
                (p.root/'squeal.config.json').write_text(json.dumps(config))
                # Let the changed policy reconcile before asking the forced checkpoint.
                p.cli('status','--wait','500','tests/probe.test.mjs')
                forced=p.spawn('run','--all','--force','--wait','60000')
                wait(lambda:(p.control/'z-start').exists(),'checkpoint gate')
                wait(lambda:p.count()>=3 and len(p.sql('select id from runs where ended_at is not null'))>=3,'forced x ended')
                p.repair(); row['asked']=p.ask(); p.ended(); row['retryEndedBeforeGate']=now()
                (p.control/'z-end').write_text(''); row['forced']=p.finish(forced)
            row['status']=p.stable()
        row.update(p.evidence()); row['plain']=p.plain()
        row['agrees']=[(r.get('end') or {}).get('outcome')==('passed' if row['plain']['exit']==0 else 'failed') for r in row['retryRows']]
        row['end']=now()
    except Exception:
        row['error']=traceback.format_exc()
        try:row.update(p.evidence())
        except Exception:row['evidenceError']=traceback.format_exc()
        try:
            logs=[]
            for f in (p.root/'.git/squeal').rglob('*.log'):
                if f.is_file():logs.append({'path':str(f.relative_to(p.root)),'text':f.read_text(errors='replace')[-10000:]})
            row['daemonLogs']=logs
        except Exception:pass
    finally:p.close()
    emit(row)
    return row


def main():
    rows=[]
    cases=[('one',REPS),('two',REPS),('forced',REPS),('edit',REPS),('stop',min(REPS,10)),('kill',min(REPS,10)),('checkpoint',min(REPS,20))]
    if RUNNER=='vitest': cases=[('one',REPS),('two',REPS),('forced',REPS),('edit',REPS),('stop',min(REPS,10)),('kill',min(REPS,10))]
    if os.environ.get('PROBE_ONLY'): cases=[(case,n) for case,n in cases if case==os.environ['PROBE_ONLY']]
    for case,reps in cases:
        for n in range(1,reps+1):rows.append(scenario(case,n))
    summary=[]
    for case,reps in cases:
        selected=[r for r in rows if r['case']==case]; complete=[r for r in selected if not r.get('error')]
        summary.append({'case':case,'expected':reps,'rows':len(selected),'complete':len(complete),
                        'agrees':sum(sum(r.get('agrees',[])) for r in complete),
                        'retryCount':sum(len(r.get('retryRows',[])) for r in complete),
                        'runAfterAsk':sum(r.get('runAfterAsk') is True for row in complete for r in row.get('retryRows',[])),
                        'began':dict(collections.Counter(r.get('began') for r in complete)),
                        'forcedExits':dict(collections.Counter((r.get('forced') or {}).get('exit') for r in complete))})
    emit({'version':VERSION,'runner':RUNNER,'summary':summary})
    # Differences are data; a missing comparison is a failed probe, never a pass.
    if len(rows)!=sum(n for _,n in cases) or any(r.get('error') for r in rows):sys.exit(1)

if __name__=='__main__':main()
