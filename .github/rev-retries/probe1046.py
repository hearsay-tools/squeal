import json, os, shutil, sqlite3, subprocess, tempfile, time
from pathlib import Path

ROOT = Path(os.environ['GITHUB_WORKSPACE']); BIN = ROOT / 'binaries'; OUT = ROOT / 'evidence1046'; OUT.mkdir(exist_ok=True)
ROUNDS = 30

def cmd(args, cwd, env, timeout=90):
    p = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True, timeout=timeout)
    return {'exit': p.returncode, 'out': p.stdout, 'err': p.stderr}

def wait(fn, seconds=45):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        value = fn()
        if value is not None and value is not False: return value
        time.sleep(.02)
    raise RuntimeError('timeout')

def round_one(version, number, two_sessions=False):
    root = Path(tempfile.mkdtemp(prefix=f'1046-{version}-{number}-', dir='/tmp'))
    counter = root.parent / f'{root.name}.counter'; counter.write_text('')
    (root/'tests').mkdir(); (root/'package.json').write_text('{"name":"retry-1046","private":true}')
    (root/'tests/probe.test.mjs').write_text("""import test from 'node:test'; import fs from 'node:fs';
const n=Number(fs.readFileSync(process.env.PROBE_RUNS,'utf8')||0)+1; fs.writeFileSync(process.env.PROBE_RUNS,String(n));
test('probe',async()=>{ while(n===2 && fs.existsSync(process.env.PROBE_HOLD)) await new Promise(r=>setTimeout(r,10)); if(fs.readFileSync('want','utf8').trim()==='fail') throw Error('probe'); });
""")
    (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','node':shutil.which('node'),'include':['tests/*.test.mjs']}], 'baseline':{'onStart':'lookup-only'}, 'coverage':{'enabled':False}}))
    (root/'want').write_text('fail'); hold=root/'hold2'; hold.write_text('')
    for path in (root/'tests/probe.test.mjs',root/'squeal.config.json',root/'want'):
        pass
    base_env={**os.environ,'SQUEAL_RUNNER_HOST':str(BIN/version/'dist/cli/squeal.mjs'),'CLAUDE_CODE_SESSION_ID':f'1046-{version}-{number}','PROBE_RUNS':str(counter),'PROBE_HOLD':str(hold)}
    exe=str(BIN/version/'squeal')
    cmd(['git','init','-q','-b','main'],root,base_env); cmd(['git','add','-A'],root,base_env); cmd(['git','-c','user.name=p','-c','user.email=p@e','commit','-qm','init'],root,base_env)
    def cli(*args): return cmd([exe,*args],root,base_env)
    def count(): return int(counter.read_text() or 0)
    def rows():
        db=root/'.git/squeal/store.sqlite'
        if not db.exists(): return []
        with sqlite3.connect(db) as c:
            raw=c.execute("select value from meta where key='retries'").fetchone()
            return json.loads(raw[0]) if raw else []
    try:
        started=cli('start'); assert started['exit']==0, started
        initial=subprocess.Popen([exe,'run','tests','--wait','60000'],cwd=root,env=base_env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        wait(lambda: count()>=2)
        asked_ms=int(time.time()*1000)
        asked=[]
        for session in (('one','two') if two_sessions else ('one',)):
            env=dict(base_env); env['CLAUDE_CODE_SESSION_ID']=f'1046-{version}-{number}-{session}'
            asked.append(cmd([exe,'retry','tests/probe.test.mjs','--reason','environment'],root,env))
        wait(lambda: rows() and rows()[-1].get('claim') is not None)
        (root/'want').write_text('pass'); hold.unlink()
        wait(lambda: rows() and rows()[-1].get('end') is not None)
        ended=rows(); initial.wait(60)
        db=root/'.git/squeal/store.sqlite'
        with sqlite3.connect(db) as c:
            cols=[x[1] for x in c.execute('pragma table_info(runs)')]
            fields=[x for x in ('run_id','started_at','ended_at','revision') if x in cols]
            runs=[dict(zip(fields,row)) for row in c.execute('select '+','.join(fields)+' from runs order by rowid')]
        retry=ended[-1]['end']; run=next((r for r in runs if r.get('run_id')==retry.get('runId')), {})
        plain_counter=root.parent/f'{root.name}.plain'; plain_counter.write_text('')
        plain=cmd(['node','--test','tests/probe.test.mjs'],root,{**base_env,'PROBE_RUNS':str(plain_counter)})
        result={'version':version,'round':number,'sessions':2 if two_sessions else 1,'began':count(),'askedAt':asked_ms,'stored':retry,'run':run,'runAfterAsk':(run.get('started_at') or 0)>=asked_ms,'plainExit':plain['exit'],'initialExit':initial.returncode}
        return result
    finally:
        try: cli('stop')
        except Exception: pass
        counter.unlink(missing_ok=True); shutil.rmtree(root,ignore_errors=True)

def main():
    rows=[]
    for version in ('base','head'):
        for n in range(1, ROUNDS+1):
            row=round_one(version,n,False); rows.append(row); print(json.dumps(row),flush=True)
        for n in range(1, ROUNDS+1):
            row=round_one(version,n,True); rows.append(row); print(json.dumps(row),flush=True)
    (OUT/'rows.json').write_text(json.dumps(rows,indent=2))
    assert all(r['plainExit']==0 and r['stored']['outcome']=='passed' for r in rows)

if __name__=='__main__': main()
