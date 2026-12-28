"""Cell C: cost and equality. usage: c.py <rounds> <files> <case,..>; base and head in turn on the same machine
plain    <files> test files that miss no names.   fixed  the same, one file imports 100 missing names that stay the same.
new      the same, one file imports 100 modules of a new temporary folder: 100 new missed names per run."""
import sys;sys.path.insert(0,'/probe')
from fx import *
def one(rnd,side,case,N,v='4.1.10'):
    f=Fx(side,f'/fx/{v}','c');rec=dict(cell='C/'+case,side=side,sha=f.sha,round=rnd,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['t/**/*.test.mjs'],isolate:false,pool:'threads'}};\n")
        for i in range(50): f.write(f'lib/m{i}.mjs',f'export const v={i};\n')
        head="import {test,expect} from 'vitest';import {appendFileSync} from 'node:fs';import {userInfo} from 'node:os';\n"
        for i in range(N):
            p=f't/d{i%40}/f{i}.test.mjs';f.write(p,head+f"import {{v}} from '../../lib/m{i%50}.mjs';\n"+say(f,p)+f"test('t{i}',()=>{{say('ran');expect(v).toBe({i%50})}});\n")
        if case!='plain':
            p='t/many.test.mjs';f.write('t/loader.mjs',LOADER)
            body=("const d=mkdtempSync(join(tmpdir(),'rev-'));const want=[];for(let i=0;i<100;i++){const m=join(d,`m${i}.mjs`);writeFileSync(m,`export default ${i}`);want.push(m)}let got=[];try{for(const m of want)got.push((await load(m)).default)}finally{rmSync(d,{recursive:true})}say('ran',{asked:want.length});expect(got.length).toBe(100);expect(got[99]).toBe(99)"
              if case=='new' else "let missed=0;for(let i=0;i<100;i++){try{await load(join(process.cwd(),`never/n${i}.mjs`))}catch{missed++}}say('ran',{asked:missed});expect(missed).toBe(100)")
            f.write(p,"import {test,expect} from 'vitest';import {mkdtempSync,writeFileSync,rmSync,appendFileSync} from 'node:fs';import {tmpdir,userInfo} from 'node:os';import {join} from 'node:path';import {load} from './loader.mjs';import {v} from '../lib/m7.mjs';\n"+say(f,p)+f"test('many',async()=>{{{body};expect(v).toBeGreaterThan(-1)}});\n")
        f.commit()
        tests=[x for x in f.git('ls-files').split() if x.endswith('.test.mjs')];rec['testFiles']=len(tests)
        # the time ends at the store's last write for these files, polled by one status --wait
        t=time.monotonic();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        r=f.sq('status','--wait','150000','--json','t/d0/f0.test.mjs',timeout=180)  # a dormant remote wakes for a named test file, not for a folder
        def settle():
            r=f.sq('status','--wait','150000','--json','t',timeout=180);p=json.loads(r['out']);d=round(time.monotonic()-t,2);return d,p
        d,p=settle();rec['startToResult']=d;c=p['testFileCounts'];rec['afterStart']=c;rec['reason']=[u['reason'] for u in (p.get('unknownTestFiles') or {}).get('files',[])][:2]
        per=lambda rows:dict(collections.Counter(collections.Counter(r['file'] for r in rows).values()))
        ran=f.ran();rec['runsPerFileStart']=per(ran);rec['usersStart']=dict(collections.Counter(r['user'] for r in ran));rec['asked']=[r['asked'] for r in ran if 'asked' in r]
        edits=[]
        for k in range(4):
            time.sleep(.6);n0=len(f.ran());t=time.monotonic();val=1007 if k%2==0 else 7
            f.write('lib/m7.mjs',f'export const v={val};// edit {k}\n')
            d,p=settle();ran=f.ran()[n0:]
            fails=sorted({x['check']['testPath'] for x in p.get('knownFailures',[])})
            edits.append(dict(value=val,s=d,files=len({r['file'] for r in ran}),runsPerFile=per(ran),current=p['testFileCounts'],failing=p['knownFailureCounts']['current'],failSample=fails[:2]))
        rec['edits']=edits
        rec['storeOutcomes']=dict(collections.Counter(r['outcome'] for r in stored(f)))
    except Exception as e: rec['error']=repr(e)[:2000]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    rounds,N,cases=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3].split(',')
    for r in range(rounds):
        for case in cases:
            for side in (['base','head'] if r%2==0 else ['head','base']):
                rec=one(r,side,case,N);out('C',[rec]);print(json.dumps({k:x for k,x in rec.items() if k!='sha'}),flush=True)
