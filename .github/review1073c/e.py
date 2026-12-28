"""Cell E: kinds of the import of #393. Does the file get its result at the FIRST run, and is it told after a break?  usage: e.py <rounds> <side,..> [kind,..]"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
W="const w=(n,s)=>writeFileSync(join(d,n),s);const got=async p=>{try{return (await load(join(d,p))).default}catch{return 'error'}};"
KINDS={ # body, in a new temporary folder d; each ends in `v`, which is 1
 'plain':"w('m.mjs','export default 1');const v=await got('m.mjs');",
 'ts':"w('m.ts','export default 1 as number');const v=await got('m.ts');",
 'dep':"w('dep.mjs','export default 1');w('m.mjs',\"export {default} from './dep.mjs'\");const v=await got('m.mjs');",
 'two':"w('m.mjs','export default 1');w('n.mjs','export default 1');const v=await got('m.mjs')*await got('n.mjs');",
 'deep':"mkdirSync(join(d,'a/b'),{recursive:true});w('a/b/m.mjs','export default 1');const v=await got('a/b/m.mjs');",
 'dots':"w('m.config.mjs','export default 1');const v=await got('m.config.mjs');",
 'json':"w('m.json','{\"default\":1}');const v=(await got('m.json')).default??await got('m.json');",
 'cjs':"w('m.cjs','module.exports=1');const v=await got('m.cjs');",
 'noext':"w('m.mjs','export default 1');const v=await got('m')==='error'?1:await got('m');",
 'throws':"w('m.mjs','throw new Error(1)');const v=Number(await got('m.mjs')==='error');",
 'syntax':"w('m.mjs','export default (');const v=Number(await got('m.mjs')==='error');",
 'missing':"const v=Number(await got('none.mjs')==='error');",
 'listsroot':"w('m.mjs','export default 1');const v=readdirSync('.').length&&await got('m.mjs');",
 'link':"w('m.mjs','export default 1');symlinkSync(d,d+'-link');let v;try{v=(await load(d+'-link/m.mjs')).default}finally{rmSync(d+'-link')}",
}
FILES=['a.test.mjs','b.test.mjs']
def one(a):
    n,side,kind,v=a;f=Fx(side,f'/fx/{v}','e');rec=dict(cell=f'E/guest/{kind}',side=side,sha=f.sha,round=n,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs']}};\n")
        f.write(FILES[0],"import {test,expect} from 'vitest';import {appendFileSync,mkdirSync,mkdtempSync,readdirSync,rmSync,symlinkSync,writeFileSync} from 'node:fs';import {tmpdir,userInfo} from 'node:os';import {join} from 'node:path';import {load,answer} from './lib/load.mjs';\n"+say(f,FILES[0])
         +"test('own',async()=>{const d=mkdtempSync(join(tmpdir(),'rev-'));"+W+"try{"+KINDS[kind]+"say('ran',{v});expect(v).toBe(answer())}finally{rmSync(d,{recursive:true})}});\n")
        f.write(FILES[1],"import {test,expect} from 'vitest';import {load} from './lib/load.mjs';\ntest('loader',()=>expect(typeof load).toBe('function'));\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        S=[]
        for text in (None,LOADER.replace('=>1;','=>2;'),LOADER+'// repaired\n'):
            if text: f.write('lib/load.mjs',text)
            k=len(f.ran());got,_=quiet(f,FILES);S.append(dict(squeal=got,plain=plain(f,FILES),runs=len([r for r in f.ran()[k:] if r['user']=='guest'])))
        rec['steps']=S;rec['saw']=f.ran()[0].get('v') if f.ran() else None
        cur=[(s['squeal'][x],s['plain'][x],x) for s in S for x in FILES]
        rec['runsToFirst']=S[0]['runs'] if S[0]['squeal'][FILES[0]]['state']=='current' else None
        rec['wrongPass']=[x for a,b,x in cur if a['state']=='current' and a['verdict']=='pass' and b=='fail'];rec['wrongFail']=[x for a,b,x in cur if a['state']=='current' and a['verdict']=='fail' and b=='pass'];rec['none']=[x for a,b,x in cur if a['state']!='current'];rec['why']=[a['reason'] for a,b,x in cur if a['state']!='current']
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    kinds=sys.argv[3].split(',') if len(sys.argv)>3 else list(KINDS)
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(n,s,k,v) for n in range(1,int(sys.argv[1])+1) for v in os.environ.get('VITEST_V','4.1.10,5.0.3').split(',') for k in kinds for s in sys.argv[2].split(',')]):
            out('E',[r]);print(r['cell'],r['side'],r['vitest'],r.get('error','')[:300] or (r['runsToFirst'],r['saw'],[s['runs'] for s in r['steps']],r['wrongPass'],r['wrongFail'],(r['why'] or [''])[0][:70]),flush=True)
