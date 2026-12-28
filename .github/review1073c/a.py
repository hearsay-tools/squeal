"""Cell A. usage: a.py <rounds> [side ...]"""
import sys,itertools;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','b.test.mjs']
def row(arg):
    rnd,side,v,reset,tmp=arg
    f=Fx(side,f'/fx/{v}','a');rec=dict(cell='A',side=side,sha=f.sha,round=rnd,asked=dict(vitest=v,reset=reset,tmp=tmp))
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs']}};\n")
        f.write('a.test.mjs',"import {test,expect,vi} from 'vitest';import {mkdtempSync,writeFileSync,rmSync,appendFileSync} from 'node:fs';import {tmpdir,userInfo} from 'node:os';import {join} from 'node:path';import {load,answer} from './lib/load.mjs';\n"
          +say(f,FILES[0])+"test('temporary import',async()=>{"+('vi.resetModules();' if reset else '')+
          "const d=mkdtempSync(join(tmpdir(),'rev-'));const m=join(d,'m.mjs');writeFileSync(m,'export default 1');let got;try{got=(await load(m)).default}finally{rmSync(d,{recursive:true})}say('ran',{m,got,want:answer()});expect(got).toBe(answer())});\n")
        f.write('b.test.mjs',"import {test,expect} from 'vitest';import {appendFileSync} from 'node:fs';import {userInfo} from 'node:os';import {load} from './lib/load.mjs';\n"
          +say(f,FILES[1])+"test('loader',()=>{say('ran');expect(typeof load).toBe('function')});\n")
        if tmp: f.write('tmp/keep.txt','here before\n')
        f.commit()
        rec['fixture']=dict(vitest=json.loads((f.root/'node_modules/vitest/package.json').read_text())['version'],tracked=f.git('ls-files').split(),reset='resetModules' in (f.root/'a.test.mjs').read_text(),tmpHere=(f.root/'tmp').is_dir())
        t=time.monotonic();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        steps=[]
        def step(name):
            got,p=quiet(f,FILES);steps.append(dict(step=name,s=round(time.monotonic()-t,1),squeal=got,store=stored(f),failing=[k.get('testFile',k) for k in p.get('knownFailures',[])],executions=collections.Counter((r['file']+' as '+r['user']) for r in f.ran()),plain=plain(f,FILES)))
        step('first')
        f.write('lib/load.mjs',LOADER.replace('=>1;','=>2;'));step('broken')
        f.write('lib/load.mjs',LOADER+'// repaired\n');step('repaired')
        rec['steps']=steps;rec['ran']=f.ran()
        # judged from what was read, never from what was asked
        first=steps[0]['squeal'];g=[r for r in f.ran() if r['user']=='guest']
        rec['firstResultForBoth']=all(first[p]['state']=='current' and first[p]['verdict']=='pass' for p in FILES)
        rec['refused']={p:first[p]['reason'] for p in FILES if first[p]['reason']}
        rec['guestRuns']=len(g);rec['differsFromPlain']=[(s['step'],p,s['squeal'][p]['verdict'],s['plain'][p]) for s in steps for p in FILES if s['squeal'][p]['state']=='current' and s['squeal'][p]['verdict']!=s['plain'][p]]
        rec['noResult']=[(s['step'],p) for s in steps for p in FILES if s['squeal'][p]['state']!='current']
        rec['brokenTold']=steps[1]['squeal'][FILES[0]]
    except Exception as e: rec['error']=repr(e)[:4000]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    sides=sys.argv[2:] or ['base','head','stable']
    rows=[(r,s,v,x,t) for r in range(int(sys.argv[1])) for v in ('4.1.10','5.0.3') for x in (0,1) for t in (0,1) for s in sides]
    with ThreadPoolExecutor(int(os.environ.get('PAR','6'))) as ex:
        for rec in ex.map(row,rows):
            out('A',[rec]);print(rec['side'],rec['round'],rec['asked'],'ERROR '+rec['error'][:600] if 'error' in rec else dict(first=rec['firstResultForBoth'],refused=[x[:60] for x in rec['refused'].values()],guest=rec['guestRuns'],differs=rec['differsFromPlain'],none=rec['noResult'],broken=rec['brokenTold']['verdict'],exec1=dict(rec['steps'][0]['executions']),execAll=dict(rec['steps'][2]['executions'])),flush=True)
