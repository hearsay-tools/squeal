import json, os, shutil, sqlite3, subprocess, tempfile, time
from pathlib import Path

ROOT=Path(os.environ['GITHUB_WORKSPACE']); OUT=ROOT/'evidence'; OUT.mkdir(exist_ok=True)
BIN=ROOT/'binaries'; BASE='4fe98a6a7cfc95799005f2dfc157b426c7ff5106'; HEAD='f6ec517f6e1e075632764eb839578d6e0e424370'

def run(cmd,cwd,env,timeout=60):
    p=subprocess.run(cmd,cwd=cwd,env=env,text=True,capture_output=True,timeout=timeout)
    return {'exit':p.returncode,'out':p.stdout,'err':p.stderr}

def wait_for(fn, timeout=30):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        v=fn()
        if v: return v
        time.sleep(.02)
    raise RuntimeError('timeout waiting for condition')

def fixture(version, runner, round):
    root=Path(tempfile.mkdtemp(prefix=f'retry-{version}-{runner}-{round}-',dir='/tmp'))
    (root/'tests').mkdir(); (root/'package.json').write_text('{"name":"retry-probe","private":true}')
    (root/'node_modules').symlink_to(ROOT/'node_modules')
    # The test increments this file before entering its held body. Seed it so
    # the real runner can reach the body instead of failing during module load.
    if runner=='node':
        cfg={'nodeTest':[{'name':'app','node':shutil.which('node'),'include':['tests/*.test.mjs']}]}
        test="""import test from 'node:test'; import fs from 'node:fs';
const n=Number(fs.readFileSync(process.env.PROBE_RUNS,'utf8')||0)+1; fs.writeFileSync(process.env.PROBE_RUNS,String(n)); const want=fs.readFileSync('want','utf8').trim();
test('probe',async()=>{ while(n===2 && fs.existsSync('hold2')) await new Promise(r=>setTimeout(r,10)); await new Promise(r=>setTimeout(r,25)); if(want==='fail') throw Error('probe failure'); });
"""
        ext='mjs'
    else:
        cfg={'vitest':{}}
        test="""import {test} from 'vitest'; import fs from 'node:fs';
const n=Number(fs.readFileSync(process.env.PROBE_RUNS,'utf8')||0)+1; fs.writeFileSync(process.env.PROBE_RUNS,String(n)); const want=fs.readFileSync('want','utf8').trim();
test('probe',async()=>{ while(n===2 && fs.existsSync('hold2')) await new Promise(r=>setTimeout(r,10)); await new Promise(r=>setTimeout(r,25)); if(want==='fail') throw Error('probe failure'); });
"""
        ext='mjs'; (root/'vitest.config.mjs').write_text('export default {test:{include:["tests/*.test.mjs"],minWorkers:1,maxWorkers:1}};')
    (root/'squeal.config.json').write_text(json.dumps({**cfg,'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
    (root/'tests'/f'probe.test.{ext}').write_text(test); (root/'want').write_text('fail'); (root/'hold2').write_text('')
    run(['git','init','-q','-b','main'],root,os.environ.copy()); run(['git','add','-A'],root,os.environ.copy()); run(['git','-c','user.name=p','-c','user.email=p@e','commit','-qm','init'],root,os.environ.copy())
    counter=root.parent/'counter'; counter.write_text('')
    env={**os.environ,'SQUEAL_RUNNER_HOST':str(BIN/version/'dist/cli/squeal.mjs'),'CLAUDE_CODE_SESSION_ID':f'{version}-{runner}-{round}','PROBE_RUNS':str(counter)}; exe=str(BIN/version/'squeal')
    def cli(*args, **kw): return run([exe,*args],root,env,kw.get('timeout',60))
    def count():
        try:return int(counter.read_text() or 0)
        except OSError:return 0
    try:
        started = cli('start')
        assert started['exit']==0, started
        initial=subprocess.Popen([exe,'run','tests','--wait','30000'],cwd=root,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:
            wait_for(lambda: count()==1)
        except RuntimeError:
            raise RuntimeError({'started':started,'initial':initial.poll(),'runsText':counter.read_text(),'initialOut':initial.stdout.read() if initial.stdout else '','initialErr':initial.stderr.read() if initial.stderr else ''})
        # The second look is held; retry now must be answered only by its own later run.
        wait_for(lambda: count()==2)
        # Vitest's worker teardown can lag its counter write; let the daemon
        # commit the second-look claim before recording the retry.
        time.sleep(2)
        asked = cli('retry',f'tests/probe.test.{ext}','--reason','environment')
        wait_for(lambda: (root/'.git/squeal/store.sqlite').exists())
        def row():
            c=sqlite3.connect(root/'.git/squeal/store.sqlite');
            try:
                raw=c.execute("select value from meta where key='retries'").fetchone(); return json.loads(raw[0]) if raw else []
            finally:c.close()
        try:
            wait_for(lambda: row() and row()[-1].get('claim') is not None, 60)
        except RuntimeError:
            raise RuntimeError({'asked':asked,'retryRows':row(),'initial':initial.poll(),'started':started})
        (root/'want').write_text('pass'); (root/'hold2').unlink()
        try:
            wait_for(lambda: row() and row()[-1].get('end') is not None, 60)
        except RuntimeError:
            raise RuntimeError({'asked':asked,'retryRows':row(),'initial':initial.poll()})
        initial.wait(timeout=60); stored=row()[-1]['end']; daemon_runs = count(); plain=run([shutil.which('node'),'--test',str(root/f'tests/probe.test.{ext}')],root,env,60) if runner=='node' else run([shutil.which('node'),str(ROOT/'node_modules/vitest/vitest.mjs'),'run'],root,env,60)
        result={'version':version,'runner':runner,'round':round,'stored':stored,'plainExit':plain['exit'],'runs':daemon_runs,'initialExit':initial.returncode,'startedExit':started['exit']}
        expected = 'failed' if version == 'base' else 'passed'
        if stored.get('outcome')!=expected or plain['exit']!=0: raise RuntimeError(result)
        return result
    finally:
        try: cli('stop',timeout=30)
        except Exception: pass
        shutil.rmtree(root,ignore_errors=True)

def main():
    rows=[]
    runners = ('node',) if os.environ.get('PROBE_RUNNERS') == 'node' else ('node','vitest')
    for version in ('base','head'):
        for runner in runners:
            for round in range(1,31):
                rows.append(fixture(version,runner,round)); print(json.dumps(rows[-1]),flush=True)
    (OUT/'pilot.json').write_text(json.dumps(rows,indent=2))
main()
