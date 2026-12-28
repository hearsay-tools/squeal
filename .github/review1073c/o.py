"""Cell O: a test that makes, loads and removes its OWN module in the project. A repair must not cost it the result that base gives.
usage: o.py <rounds> <side,..>   where: here (no pool) / guest.  look1: it asks for the name before it makes it.
name: fixed or random (randomUUID); at: '' the root, 'src/' a folder that git knows, 'gen/' a folder that it makes and removes too"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','b.test.mjs']
def one(arg):
    n,side,where,at,name,look1,v=arg;f=Fx(side,f'/fx/{v}','o',pool=where=='guest');rec=dict(cell=f'O/{where}/{at or "root"}/{name}/look{look1}',side=side,sha=f.sha,round=n,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs']}};\n");f.write('src/keep.mjs','export {}\n');f.write('.gitignore','node_modules\nig/\n');L=LOADER.replace('load=p=>','load=(p,q="")=>').replace('.href)','.href+q)');f.write('lib/load.mjs',L);(f.root/'ig').mkdir();(f.root/'ig/old.txt').write_text('x')
        nm="'own.mjs'" if name=='fixed' else "randomUUID()+'.mjs'"
        f.write('a.test.mjs',"import {test,expect} from 'vitest';import {appendFileSync,writeFileSync,rmSync,mkdirSync} from 'node:fs';import {randomUUID} from 'node:crypto';import {userInfo} from 'node:os';import {join} from 'node:path';import {load,answer} from './lib/load.mjs';\n"
         +say(f,FILES[0])+f"test('own file',async()=>{{const dir=join(process.cwd(),{json.dumps(at)});const p=join(dir,{nm});let one=null;"
         +("try{await load(p);one=1}catch{one=0}" if look1 else '')+f"mkdirSync(dir,{{recursive:true}});writeFileSync(p,'export default 1');let got;try{{got=(await load(p{',"?2"' if look1 else ''})).default}}catch(e){{got=String(e).slice(0,80)}}finally{{rmSync({'dir' if at in('gen/','ig/new/') else 'p'},{{recursive:true}})}}say('ran',{{one,got}});expect(got).toBe(answer())}});\n")
        f.write('b.test.mjs',"import {test,expect} from 'vitest';import {load} from './lib/load.mjs';\ntest('loader',()=>expect(typeof load).toBe('function'));\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        steps=[]
        for k,text in enumerate([None,L.replace('=>1;','=>2;')]):
            if text: f.write('lib/load.mjs',text)
            got,p=quiet(f,FILES);j=plain(f,FILES);steps.append(dict(squeal=got,plain=j,runs=len([r for r in f.ran() if r['user']!='plain'])))
        rec['steps']=steps;rec['saw']=[[r['user'],r['one'],r['got']] for r in f.ran()][:3]
        rec['wrongPass']=[x for s in steps for x in FILES if s['squeal'][x]['state']=='current' and s['squeal'][x]['verdict']=='pass' and s['plain'][x]=='fail'];rec['wrongFail']=[x for s in steps for x in FILES if s['squeal'][x]['state']=='current' and s['squeal'][x]['verdict']=='fail' and s['plain'][x]=='pass']
        rec['none']=[x for s in steps for x in FILES if s['squeal'][x]['state']!='current'];rec['why']=[s['squeal'][x]['reason'] for s in steps for x in FILES if s['squeal'][x]['state']!='current'];rec['plain']=steps[0]['plain']
    except Exception as e: rec['error']=repr(e)[:1500]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    T=collections.defaultdict(list)
    with ThreadPoolExecutor(int(os.environ.get('PAR','10'))) as ex:
        for r in ex.map(one,[(n,s,w,a,m,l,os.environ.get('VITEST_V','5.0.3')) for n in range(1,int(sys.argv[1])+1) for w in os.environ.get('WHERE','here,guest').split(',') for a in os.environ.get('AT',',src/,gen/,ig/,ig/new/').split(',') for m in('fixed','random') for l in(0,1) for s in sys.argv[2].split(',')]): out('O',[r]);T[r['cell'],r['side']].append(r);print('.',r['cell'],r['side'],r.get('error','')[:200] or (len(r['none']),[s['runs'] for s in r['steps']],str(r['why'][:1])[:100]),flush=True)
    for k,rs in sorted(T.items()):
        ok=[r for r in rs if 'error' not in r];print(k[0].ljust(34),k[1].ljust(6),f"n={len(ok)} none={sum(bool(r['none']) for r in ok)} wrong={sum(bool(r['wrongPass'] or r['wrongFail']) for r in ok)} runs={[[s['runs'] for s in r['steps']] for r in ok]} saw={ok[0]['saw'][0] if ok else ''}",str((ok or [{}])[0].get('why',[''])[:1])[:110],[r['error'][:200] for r in rs if 'error' in r][:1],flush=True)
