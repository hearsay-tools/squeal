"""Cell X: the missed name comes in the middle of a run, an import of the same run finds it, it goes again BEFORE the test ends.
The test passes only because it found it, so a plain run fails. usage: x.py <rounds> [side ..]
known new: no run named it before.  old: a run had missed it and has a pass; an edit starts the next run, in which it blips.
who   the second user in the synced tree (where=guest), or this worktree (where=here, no pool)
temp  1: the test also imports its own new temporary module (the fault of #393)"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','b.test.mjs']
def one(arg):
    n,side,where,known,temp,v=arg;f=Fx(side,f'/fx/{v}','x',pool=where=='guest');rec=dict(cell=f'X/{where}/{known}/temp{temp}',side=side,sha=f.sha,round=n,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        f.write('lib/load.mjs',"import {pathToFileURL} from 'node:url';\nexport const load=(p,q='')=>import(pathToFileURL(p).href+q);\n")
        g=json.dumps(str(f.gate))
        def test(want,mark):
            f.write('a.test.mjs',"import {test,expect} from 'vitest';import {mkdtempSync,writeFileSync,rmSync,appendFileSync,existsSync} from 'node:fs';import {tmpdir,userInfo} from 'node:os';import {join} from 'node:path';import {load} from './lib/load.mjs';\n"
             +say(f,FILES[0])+f"const G={g},name=join(process.cwd(),'x{n}.mjs');const get=async q=>{{try{{return (await load(name,q)).default}}catch{{return 0}}}};\n"
             "const hold=async w=>{say(w);if(process.env.PROBE_PLAIN)return;const by=Date.now()+30000;while(!existsSync(`${G}/${w}`)){if(Date.now()>by)throw new Error('gate');await new Promise(r=>setTimeout(r,5))}};\n"
             +("test('own temporary import',async()=>{const d=mkdtempSync(join(tmpdir(),'rev-'));const m=join(d,'m.mjs');writeFileSync(m,'export default 7');let got;try{got=(await load(m)).default}finally{rmSync(d,{recursive:true})}expect(got).toBe(7)});\n" if temp else '')
             +f"test('missed name',async()=>{{const one=await get('');await hold('one');const two=await get('?{mark}');await hold('two');say('ran',{{one,two}});expect(two).toBe({want})}},60000); // {mark}\n")
        f.write('b.test.mjs',"import {test,expect} from 'vitest';import {load} from './lib/load.mjs';\ntest('loader',()=>expect(typeof load).toBe('function'));\n")
        if known=='old':
            (f.gate/'one').touch();(f.gate/'two').touch();test(0,'first')
        else: test(1,'blip')
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        f.sq('status','--wait','1','a.test.mjs')  # wakes a dormant remote
        if known=='old':
            got,p=quiet(f,FILES);rec['first']=got
            (f.gate/'one').unlink();(f.gate/'two').unlink();n0=len(f.ran());test(1,'blip')
        else: n0=0
        def until(phase):
            by=time.monotonic()+40
            while True:
                r=[r for r in f.ran()[n0:] if r['phase']==phase]
                if r: return r[0]
                if time.monotonic()>by: raise RuntimeError(dict(never=phase,status=f.sq('status','--json')['out'][-1500:]))
                time.sleep(.01)
        a=until('one');rec['ranAs']=a['user']
        do=(lambda s:guest(f'cd "{a["cwd"]}" && {s}')) if a['user']=='guest' else (lambda s:sh(['bash','-c',f'cd "{f.root}" && {s}']))
        do(f'printf "export default 1" > x{n}.mjs');(f.gate/'one').touch();until('two')
        do(f'rm -- x{n}.mjs');time.sleep(.3);(f.gate/'two').touch()
        got,p=quiet(f,FILES);rec['squeal']=got;rec['plain']=plain(f,FILES);rec['looks']=[[r['one'],r['two']] for r in f.ran()[n0:] if r['phase']=='ran' and r['user']!='plain']
        rec['left']=(f.root/f'x{n}.mjs').exists();time.sleep(2);got,p=quiet(f,FILES);rec['later']=got
        rec['wrongPass']=[x for x in FILES if got[x]['state']=='current' and got[x]['verdict']=='pass' and rec['plain'][x]=='fail'];rec['wrongFail']=[x for x in FILES if got[x]['state']=='current' and got[x]['verdict']=='fail' and rec['plain'][x]=='pass'];rec['none']=[x for x in FILES if got[x]['state']!='current'];rec['why']=[got[x]['reason'] for x in rec['none']]
    except Exception as e: rec['error']=repr(e)[:1500]
    finally:
        for w in('one','two'):(f.gate/w).touch()
        f.stop();f.clean()
    return rec
if __name__=='__main__':
    sides=sys.argv[2:] or ['base','head','stable'];v=os.environ.get('VITEST_V','5.0.3')
    todo=[(n,s,w,k,t,v) for n in range(1,int(sys.argv[1])+1) for w in('guest','here') for k in('new','old') for t in(0,1) for s in sides]
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,todo):
            out('X',[r]);print(r['cell'].ljust(20),r['side'].ljust(6),r['round'],r.get('error','')[:400] or ('WRONG PASS' if r['wrongPass'] else 'ok        ',r['later'][FILES[0]]['verdict'],'plain',r['plain'][FILES[0]],r['looks'],r['ranAs'],[str(w)[:70] for w in r['why'][:1]]),flush=True)
