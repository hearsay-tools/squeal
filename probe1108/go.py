import json, os, random, shutil, signal, subprocess as sp, sys, threading, time, traceback
from pathlib import Path
from fixture import Fixture, put, emit, SIDE, CASE

rng=random.Random(1108)
def wire(x):
    p=x.h/'wire.jsonl'
    if not p.exists():return []
    rows=[]
    for line in p.read_text().splitlines():
        try:rows.append(json.loads(line))
        except ValueError:pass
    return rows
def configure(x):
    shutil.copy(Path(__file__).with_name('ssh.py'),x.h/'ssh');(x.h/'ssh').chmod(0o700)
    # The assertion reads the file set at run time, with an explicit observation.
    put(x.r/'setup.mjs', "import fs from 'node:fs';const names=fs.readdirSync('data').sort();globalThis.snapshot=Object.fromEntries(names.map(n=>[n,fs.readFileSync('data/'+n,'utf8')]));globalThis.bad=Object.entries(globalThis.snapshot).some(([n,s])=>n.endsWith('.mjs')&&s.includes('bad'));globalThis.observedAt=Date.now();")
    put(x.r/'a.test.mjs',"import {it} from 'vitest';import fs from 'node:fs';it('current tree',()=>{fs.appendFileSync("+json.dumps(str(x.mark))+",JSON.stringify({at:globalThis.observedAt,snapshot:globalThis.snapshot})+'\\n');if(globalThis.bad)throw Error('bad snapshot '+JSON.stringify(globalThis.snapshot));});")
    x.commit('observable assertion')
def finish(x,n,kind,action,marks,wait_start):
    # A quiet current status is read after the last edit, allowing up to 30 s.
    deadline=time.monotonic()+30
    final=None;first=None
    while time.monotonic()<deadline:
        final=x.status(700)
        r=x.result(final)
        if r and all(v in ['pass','fail'] for v in r.values()):
            if first is None:first=round((time.monotonic()-wait_start)*1000)
            time.sleep(.25)
            final=x.status()
            if all(v in ['pass','fail'] for v in x.result(final).values()):break
        time.sleep(.05)
    before_plain=x.records();oracle=x.plain();observed=x.result(final)
    mismatch={p:[v,oracle.get(p)] for p,v in observed.items() if v in ['pass','fail'] and v!=oracle.get(p)}
    events=wire(x);trees=[r['at'] for r in events if r.get('method')=='tree' and r['event']=='request' and r['at']>=marks['begin']]
    starts=[r['at'] for r in events if r.get('method')=='start' and r['event']=='reply' and r['at']>=marks['begin']]
    runs=[r['at'] for r in events if r.get('method')=='run' and r['event']=='request' and r['at']>=marks['begin']]
    mutation=marks.get('mutationAt',0)
    hit=bool(trees and runs and min(trees)<=mutation<=min(runs))
    absent={p:v for p,v in observed.items() if v not in ['pass','fail']}
    details={}
    if absent:
        details=dict(selection=final.get('selection'),logs=[dict(path=str(p.relative_to(x.h)),tail=p.read_text(errors='replace')[-2500:]) for p in x.h.rglob('*.log') if p.stat().st_size<1000000][:4])
    observed_times=[json.loads(line)['at'] for line in before_plain if line.startswith('{') and json.loads(line).get('at',0)>=marks['begin']]
    emit(round=n,kind=kind,action=action,version=x.v,marks=marks,treeTimes=trees,startReplyTimes=starts,runTimes=runs,hitWindow=hit,starts=len(starts),firstExecutionMs=min(observed_times)-marks['begin'] if observed_times else None,firstCurrentAfterEditMs=first,final=observed,plain=oracle,mismatch=mismatch,unfinished=bool(absent),unfinishedDetails=details,observations=before_plain,db=x.db())
def configure_nested(x,n,marks):
    if os.environ.get('REVIEW_R2') and n < 6:
        # Track in the outer repository before establishing the boundary.
        put(x.r/'vendor/data','good')
        x.commit('outer tracked nested member')
        x.cmd('git','init','-q','vendor')
        marks['nestedRepository']=True
        marks['readsNestedDuringStart']=n in [1,2]
        if n in [1,2]:
            setup=x.r/'setup.mjs'
            put(setup,setup.read_text()+"globalThis.snapshot.vendor=fs.readFileSync('vendor/data','utf8');globalThis.bad ||= globalThis.snapshot.vendor.includes('bad');")

def mutate_nested(x,marks):
    if marks.get('readsNestedDuringStart'):
        put(x.r/'vendor/data','bad')

def trial(n,kind='A'):
    version='4.1.10' if n%5==0 else '5.0.3'
    x=Fixture(version,['a.test.mjs']);configure(x)
    action=['add','change','delete','rename','mixed','branch','revert'][n%7] if kind=='A' else 'add'
    mode=['restart','first','reconnect'][n%3]
    adverse=(n//7)%2==1
    marks={};faults=[]
    try:
        if action in ['change','delete','mixed']:put(x.r/'data/bad.mjs','good' if adverse and action!='mixed' else 'bad')
        if action=='delete' and adverse:
            setup=x.r/'setup.mjs';put(setup,setup.read_text()+"globalThis.bad ||= !fs.existsSync('data/bad.mjs');")
        if action=='rename':put(x.r/'data/bad.txt','bad')
        if action=='branch':
            x.commit('good');x.cmd('git','checkout','-qb','other');put(x.r/'data/bad.mjs','bad');x.commit('bad branch');x.cmd('git','checkout','-q','-')
        if kind=='ignored':
            # Tracked under an ignore rule, thus carried by the actual sync.
            put(x.r/'data/ignored.mjs','good');x.commit('tracked');put(x.r/'.gitignore','node_modules/\ndata/ignored.mjs\n');action='ignored'
        configure_nested(x,n,marks)
        x.commit('initial tree')
        if mode=='first' and n%9==7:
            x.start();x.status(12000)
            linked=x.h/'linked'
            x.cmd('git','worktree','add','-qb','linked',str(linked))
            shutil.copytree(x.r/'node_modules',linked/'node_modules',symlinks=True)
            settings=x.h/'.config/squeal/pools.json'
            pools=json.loads(settings.read_text());pools['repositories'][str(linked)]=pools['repositories'][str(x.r)].copy();pools['pools']['box']['maxLeases']=2;put(settings,json.dumps(pools))
            x.r=linked;mode='first-linked'
        if mode not in ['first','first-linked']:
            x.start();x.status(12000)
            if mode=='restart':x.cli('stop')
            else:
                # Kill only this fixture's stand-in remote child processes.
                # The transport subprocess owns exactly the recorded command.
                events=wire(x);pids={r['pid'] for r in events if r.get('method')=='run'}
                for event in events:
                    if event['event']=='child' and event['pid'] in pids:
                        try:os.killpg(event['child'],signal.SIGTERM)
                        except ProcessLookupError:pass
                time.sleep(.3)
        marks['begin']=time.time_ns()//1000000
        def mutate():
            try:
                # Draw from the export-to-first-run interval on a 400 ms slow
                # link; some samples deliberately extend 200 ms beyond start.
                until=time.monotonic()+15
                trigger='tree' if n%4 else 'start'
                while time.monotonic()<until:
                    rows=wire(x)
                    if any(r.get('method')==trigger and r['event']=='request' and r['at']>=marks['begin'] for r in rows):break
                    time.sleep(.005)
                else:
                    faults.append('no new export/start observed');return
                delay=rng.randrange(0,601);marks['drawMs']=delay;marks['trigger']=trigger
                time.sleep(delay/1000);marks['mutationAt']=time.time_ns()//1000000
                mutate_nested(x,marks)
                if kind=='unchanged':return
                elif kind=='stream':
                    for i in range(100):put(x.r/f'data/new{i:03}.mjs','bad');time.sleep(.1)
                    marks['lastEditAt']=time.time_ns()//1000000
                elif action in ['add','branch']:
                    if action=='branch':x.cmd('git','checkout','-q','other')
                    else:put(x.r/'data/bad.mjs','bad')
                elif action=='change':put(x.r/'data/bad.mjs','bad' if adverse else 'good')
                elif action=='delete':(x.r/'data/bad.mjs').unlink()
                elif action=='rename':(x.r/'data/bad.txt').rename(x.r/'data/bad.mjs')
                elif action=='mixed':
                    (x.r/'data/bad.mjs').unlink();put(x.r/'data/new.mjs','bad');put(x.r/'data/seed.mjs','changed')
                elif action=='ignored':put(x.r/'data/ignored.mjs','bad')
                else:
                    put(x.r/'data/bad.mjs','bad');time.sleep(.08);(x.r/'data/bad.mjs').unlink();marks['revertedAt']=time.time_ns()//1000000
            except Exception as e:faults.append(str(e))
        worker=threading.Thread(target=mutate);worker.start()
        if mode!='reconnect':x.start()
        # A forced demand causes a new remote connection after simulated loss.
        if mode in ['restart','reconnect']:
            demand=x.cli('run','--all','--force','--wait=1000');marks['demandCode']=demand.returncode
            if demand.returncode not in [0,1,3]:faults.append('demand rejected: '+demand.stderr[-800:])
        else:x.status(1000)
        worker.join(28)
        if worker.is_alive():raise RuntimeError('mutation thread did not finish')
        if faults:emit(round=n,kind=kind,mode=mode,invalid=faults,wire=wire(x));return
        marks['mode']=mode
        finish(x,n,kind,action,marks,time.monotonic())
    finally:x.close()

if CASE=='pilot': rounds=[(0,'A'),(1,'A'),(2,'A')]
elif CASE.startswith('R'):rounds=[(n,'A') for n in range(int(CASE[1:])*5,int(CASE[1:])*5+5)]
elif CASE.startswith('A'):rounds=[(n,'A') for n in range(int(CASE[1:])*10,int(CASE[1:])*10+10)]
elif CASE.startswith('B'):rounds=[(n,'stream') for n in range(int(CASE[1:])*5,int(CASE[1:])*5+5)]
elif CASE.startswith('I'):rounds=[(n,'ignored') for n in range(int(CASE[1:])*5,int(CASE[1:])*5+5)]
elif CASE.startswith('N'):rounds=[(n,'unchanged') for n in range(5)]
else:raise ValueError(CASE)
for n,kind in rounds:
    try:trial(n,kind)
    except Exception as e:emit(round=n,kind=kind,invalid=str(e));traceback.print_exc()
