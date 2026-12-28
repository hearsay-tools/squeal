"""Cell N: a test that makes, uses and removes its OWN file in the project, in the forms in which Squeal may give a result. A repair must not lose it.
form: node-import, node-require, jest-require (own module), vitest-fs (own file read by fs), vitest-mixed (caught import of gen/a.mjs that is never made, own gen/b.json read by fs).
usage: n.py <rounds> <where,..> <side,..> [form,..]   look1: the test asks for the name before it makes it"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FORMS=['node-import','node-require','jest-require','vitest-fs','vitest-mixed']
def one(arg):
    n,side,where,form,look=arg;kind,how=form.split('-');vt=kind=='vitest';x='mjs' if vt else 'cjs';FILES=[f'a.test.{x}',f'b.test.{x}']
    f=Fx(side,'/fx/5.0.3' if vt else '/fx/jest','n',None if vt else dict(vitest=dict(exclude=['**/*']),**(dict(jest=[dict(name='j',config='jest.config.cjs')]) if kind=='jest' else dict(nodeTest=[dict(name='n',include=['*.test.cjs'])]))),pool=where=='guest')
    rec=dict(cell=f'N/{where}/{form}/look{look}',side=side,sha=f.sha,round=n,vitest='5.0.3' if vt else '')
    try:
        ext='mjs' if how=='import' else 'cjs' if how=='require' else 'json';give={'mjs':'export default 1','cjs':'module.exports={default:1}','json':'{"default":1}'}[ext]
        use={'import':"import(require('node:url').pathToFileURL(p).href+(q||''))",'require':'require(p)'}.get(how,"JSON.parse(readFileSync(p,'utf8'))")
        if vt:
            f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs']}};\n")
            lib="import {readFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';\nexport const load=async(p,q)=>"+use+";\nexport const miss=p=>import(pathToFileURL(p).href);\nexport const answer=()=>1;\n"
            top="import {test,expect} from 'vitest';import {appendFileSync,writeFileSync,rmSync,mkdirSync} from 'node:fs';import {userInfo} from 'node:os';import {join} from 'node:path';import {load,miss,answer} from './lib/load.mjs';\nconst eq=(a,b)=>expect(a).toBe(b);\n"
        else:
            (f.root/'lib/load.mjs').unlink();lib="const {readFileSync}=require('node:fs');\nconst load=async(p,q)=>"+use+";\nconst answer=()=>1;\nmodule.exports={load,answer};\n"
            top=("const eq=(a,b)=>expect(a).toBe(b);\n" if kind=='jest' else "const test=require('node:test');const eq=require('node:assert').strictEqual;\n")+"const {appendFileSync,writeFileSync,rmSync,mkdirSync}=require('node:fs');const {userInfo}=require('node:os');const {join}=require('node:path');const {load,answer}=require('./lib/load.cjs');\n"
            if kind=='jest': f.write('jest.config.cjs',"module.exports={testMatch:['**/*.test.cjs'],testEnvironment:'node'};\n")
        L=f'lib/load.{x}';f.write(L,lib)
        f.write(FILES[0],top+say(f,FILES[0])+f"test('own',async()=>{{const d=join(process.cwd(),'gen'),p=join(d,'own.{ext}');let one=null,got;"
          +("try{await load(p);one=1}catch{one=0}" if look else '')+("try{await miss(join(d,'a.mjs'))}catch{}" if how=='mixed' else '')
          +f"mkdirSync(d,{{recursive:true}});writeFileSync(p,{json.dumps(give)});try{{got=(await load(p,'?2')).default}}catch(e){{got=String(e).slice(0,80)}}finally{{rmSync(d,{{recursive:true}})}}say('ran',{{one,got}});eq(got,answer())}});\n")
        f.write(FILES[1],top+"test('lib',()=>{eq(typeof load,'function')});\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        def judge():
            if vt: return plain(f,FILES)
            r={}
            for t in FILES:
                q=sh(['node_modules/.bin/jest','-c','jest.config.cjs',t] if kind=='jest' else [NODE,'--test',t],f.root,dict(f.env,PROBE_PLAIN='1'),60)
                if q['code'] not in (0,1): raise RuntimeError(q)
                r[t]='pass' if q['code']==0 else 'fail'
            return r
        steps=[]
        for text in (None,lib.replace('=>1;','=>2;')):
            if text: f.write(L,text)
            got,_=quiet(f,FILES);steps.append(dict(squeal=got,plain=judge(),runs=len([r for r in f.ran() if r['user']!='plain'])))
        rec['steps']=steps;rec['saw']=[[r['user'],r['one'],r['got']] for r in f.ran()][:3]
        S=[(s['squeal'][t],s['plain'][t],t) for s in steps for t in FILES]
        rec['wrongPass']=[t for a,b,t in S if a['state']=='current' and a['verdict']=='pass' and b=='fail'];rec['wrongFail']=[t for a,b,t in S if a['state']=='current' and a['verdict']=='fail' and b=='pass']
        rec['none']=[t for a,b,t in S if a['state']!='current'];rec['why']=[a['reason'] for a,b,t in S if a['state']!='current'];rec['plain']={'a.test.mjs':steps[0]['plain'][FILES[0]]}
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    T=collections.defaultdict(list);forms=sys.argv[4].split(',') if len(sys.argv)>4 else FORMS
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(n,s,w,fm,l) for n in range(1,int(sys.argv[1])+1) for w in sys.argv[2].split(',') for fm in forms for l in (0,1) for s in sys.argv[3].split(',')]): out('N',[r]);T[r['cell'],r['side']].append(r)
    for k,rs in sorted(T.items()):
        ok=[r for r in rs if 'error' not in r];print(k[0].ljust(34),k[1].ljust(6),f"n={len(ok)} none={sum(bool(r['none']) for r in ok)} wrongPass={sum(bool(r['wrongPass']) for r in ok)} wrongFail={sum(bool(r['wrongFail']) for r in ok)} runs={[[s['runs'] for s in r['steps']] for r in ok]} saw={ok[0]['saw'][0] if ok else ''}",str(((ok or [{}])[0].get('why') or [''])[0])[:90],[r['error'][:300] for r in rs if 'error' in r][:1],flush=True)
