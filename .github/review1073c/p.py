"""Cell P: no outsider. Another test FILE of the same run (c) makes the name and removes it; a looks twice, at 0 and 700 ms.
c makes it 350 ms after its start and removes it at 700+<ms>. No gate: the two files meet by time only, so the plain run is unsteady by itself
and is taken three ways: all files together, and a alone twice.
usage: p.py <rounds> <where,..> <side,..> <ms,..>"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','c.test.mjs']
def one(arg):
    n,side,where,ms=arg;f=Fx(side,'/fx/5.0.3','p',pool=where=='guest');rec=dict(cell=f'P/{where}/{ms}',side=side,sha=f.sha,round=n,vitest='5.0.3')
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        f.write('lib/load.mjs',"import {pathToFileURL} from 'node:url';\nexport const load=(p,q='')=>import(pathToFileURL(p).href+q);\n")
        head="import {test,expect} from 'vitest';import {appendFileSync,rmSync,writeFileSync} from 'node:fs';import {userInfo} from 'node:os';import {join} from 'node:path';\nconst name=join(process.cwd(),'x.mjs');const nap=ms=>new Promise(r=>setTimeout(r,ms));\n"
        f.write(FILES[0],head+"import {load} from './lib/load.mjs';\n"+say(f,FILES[0])+"const get=async q=>{try{return (await load(name,q)).default}catch{return 0}};\n"
         "test('missed name',async()=>{const one=await get('');await nap(700);const two=await get('?again');say('ran',{one,two});expect(two).toBe(1)});\n")
        f.write(FILES[1],head+say(f,FILES[1])+f"test('maker',async()=>{{await nap(350);writeFileSync(name,'export default 1');await nap({350+ms});rmSync(name);say('ran',{{gone:1}})}});\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        (_,_)=verdicts(f,[FILES[0]]);got,_=quiet(f,FILES);rec['squeal']=got
        a=[r for r in f.ran() if r['file']==FILES[0]]
        if not a: raise RuntimeError('a never ran')
        rec['ranAs']=sorted({r['user'] for r in a});rec['looks']=[[r['one'],r['two']] for r in a];rec['nameLeft']=(f.root/'x.mjs').exists()
        rec['together']=plain(f,FILES);rec['alone']=[plain(f,FILES[:1])[FILES[0]] for _ in range(2)]
        v=got[FILES[0]];rec['stored']=v['verdict'] if v['state']=='current' else 'none';rec['why']=v['reason']
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    n,wh,sd,ms=int(sys.argv[1]),*[a.split(',') for a in sys.argv[2:5]];T=collections.defaultdict(collections.Counter)
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(i,s,w,int(m)) for i in range(1,n+1) for w in wh for m in ms for s in sd]):
            out('P',[r]);T[(r['cell'],r['side'])]['error '+r['error'][:300] if 'error' in r else f"stored={r['stored']} together={r['together'][FILES[0]]} alone={'/'.join(r['alone'])} as={'+'.join(r['ranAs'])} why={(r['why'] or '')[:60]}"]+=1
    for k,c in sorted(T.items()): print(*k,dict(c),flush=True)
