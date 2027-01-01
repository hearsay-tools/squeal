import os, json, tempfile, time, subprocess as sp
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from collections import Counter

def now(): return time.time_ns()//1000000
def trial(arm,rd):
    home=Path(tempfile.mkdtemp()).resolve(); tree=[home/f'r{w}' for w in range(6)]
    env=dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),GIT_NO_REPLACE_OBJECTS='1')
    exe=str(Path('target/debug',arm).resolve()); N=40
    def run(w,*args,ok=True):
        p=sp.run(args,env=env,cwd=tree[w],text=True,capture_output=True,timeout=105)
        if ok and p.returncode: raise RuntimeError((w,args,p.stdout[-900:],p.stderr[-900:]))
        return p
    def git(*args): run(0,'git',*args)
    def wait(w,n):
        p=run(w,exe,'status','--wait=60000','--json',f'{n}.test.mjs',ok=False)
        s=json.loads(p.stdout)['selection']; assert s['code']==p.returncode,s
        return (w,n,s['result'],s.get('reason'))
    t=tree[0]; t.mkdir(); git('init','-q')
    checks=[dict(name='suite',runner='nodeTest',tests=['manual.test.mjs'],at='manual')]
    cfg=dict(nodeTest=[dict(name='app',include=['*.test.mjs'])],checks=checks,coverage=dict(enabled=False),runner=dict(tierSize=2))
    (t/'squeal.config.json').write_text(json.dumps(cfg));(t/'input.mjs').write_text('export const id="zero";')
    (t/'elsewhere.txt').write_text('0'); (t/'ready.test.mjs').write_text("import test from 'node:test';test('ready',()=>{});")
    log=home/'starts'; log.touch()
    for n in list(range(N))+['manual']:
        (t/f'{n}.test.mjs').write_text("import test from 'node:test';import {appendFileSync} from 'node:fs';import {id} from './input.mjs';\n"+
            "appendFileSync('../starts',id+' "+str(n)+" '+Date.now()+'\\n');\n"+
            "test('run',()=>new Promise(r=>setTimeout(r,"+str(65 if n!=N-1 else 180)+")));\n")
    git('add','.');git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
    for w in range(1,6): git('worktree','add','-q','--detach',str(tree[w]))
    def events(): return [tuple(map(int,s.split())) for s in log.read_text().splitlines() if 'manual' not in s and 'zero' not in s]
    print('BEGIN',arm,rd)
    try:
        for w,root in enumerate(tree):
            (root/'node_modules').mkdir();run(w,exe,'start'); assert wait(w,'ready')[2]=='pass'
        assert not log.read_text(),log.read_text()
        begin=now()
        for w,root in enumerate(tree):
            (root/'input.mjs').write_text(f'export const id={w};\n')
        with ThreadPoolExecutor(max_workers=10) as pool:
            pending=[pool.submit(wait,w,n) for w in (0,1,2) for n in (39,38,39)]
            pending.append(pool.submit(wait,0,'manual'))
            for step in range(12):
                time.sleep(.31)
                for w,root in enumerate(tree): (root/'elsewhere.txt').write_text(f'{step+1}')
                pending.append(pool.submit(wait,step%3,37-step))
            results=[p.result() for p in pending]
        print('ANSWERS',arm,rd,Counter(x[2] for x in results),[x for x in results if x[2]!='pass'])
        while now()-begin < 90000 and len(set((w,n) for w,n,t in events()))<6*N: time.sleep(.25)
        time.sleep(2)
        print('MANUAL',arm,rd,log.read_text().count('manual'))
        for w in range(6):
            times=[(ts-begin,n) for i,n,ts in events() if i==w]; times.sort()
            counts=Counter(n for ts,n in times); stamps=[0]+[ts for ts,n in times]
            if len(counts)<N: stamps.append(now()-begin)
            gap=max(b-a for a,b in zip(stamps,stamps[1:]))
            print('ROW',arm,rd,w,'gap',gap,'last',stamps[-1],'hist',dict(Counter(counts[n] for n in range(N))),'first',times[:4],'counts',[counts[n] for n in range(N)])
    finally:
        for w in range(6): run(w,exe,'stop',ok=False)
for rd in (1,2,3):
    for arm in ('base','head'): trial(arm,rd)
