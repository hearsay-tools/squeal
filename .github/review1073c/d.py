"""Cell D: node:test and Jest on the guest. usage: d.py <rounds> [side ..]
own.*   loads a file of a new temporary folder by a computed import (node:test) or require (both); shared.* only loads the loader.
miss.*  asks for a module that is not there and passes; the name is made here later, so it must fail then."""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
def one(arg):
    rnd,side,runner,how=arg
    f=Fx(side,'/fx/jest','d',dict(vitest=dict(exclude=['**/*']),**(dict(jest=[dict(name='j',config='jest.config.cjs')]) if runner=='jest' else dict(nodeTest=[dict(name='n',include=['*.test.cjs'])]))))
    rec=dict(cell=f'D/{runner}/{how}',side=side,sha=f.sha,round=rnd);FILES=['miss.test.cjs','own.test.cjs','shared.test.cjs']
    try:
        ld=dict(require='require(p)',**{'import':"import(require('node:url').pathToFileURL(p).href)"})[how]
        ldr=f"const load=async p=>{ld};\nconst answer=()=>1;\nmodule.exports={{load,answer}};\n"
        f.write('lib/load.cjs',ldr);(f.root/'lib/load.mjs').unlink()
        if runner=='jest': f.write('jest.config.cjs',"module.exports={testMatch:['**/*.test.cjs'],testEnvironment:'node'};\n");top="const eq=(a,b)=>expect(a).toBe(b);\n"
        else: top="const test=require('node:test');const eq=require('node:assert').strictEqual;\n"
        top+="const {mkdtempSync,writeFileSync,rmSync,appendFileSync}=require('node:fs');const {tmpdir,userInfo}=require('node:os');const {join}=require('node:path');const {load,answer}=require('./lib/load.cjs');\n"
        ext='cjs' if how=='require' else 'mjs';give='module.exports={default:1}' if ext=='cjs' else 'export default 1'
        f.write(FILES[1],top+say(f,FILES[1])+f"test('own',async()=>{{const d=mkdtempSync(join(tmpdir(),'rev-'));const m=join(d,'m.{ext}');writeFileSync(m,{json.dumps(give)});let got;try{{got=(await load(m)).default}}finally{{rmSync(d,{{recursive:true}})}}say('ran',{{m,got}});eq(got,answer())}});\n")
        f.write(FILES[2],top+say(f,FILES[2])+"test('shared',()=>{say('ran');eq(typeof load,'function')});\n")
        f.write(FILES[0],top+say(f,FILES[0])+f"test('miss',async()=>{{let got=0;try{{got=(await load(join(__dirname,'gen{rnd}/x.{ext}'))).default}}catch{{}}say('ran',{{got}});eq(got,0)}});\n")
        f.commit()
        def judge():
            r={}
            for x in FILES:
                e=dict(f.env,PROBE_PLAIN='1',**({'NODE_OPTIONS':'--experimental-vm-modules'} if False else {}))
                p=sh(['node_modules/.bin/jest','-c','jest.config.cjs',x] if runner=='jest' else [NODE,'--test',x],f.root,e,60)
                if p['code'] not in (0,1): raise RuntimeError(p)
                r[x]='pass' if p['code']==0 else 'fail'
            return r
        s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        steps=[]
        def step(name):
            got,p=quiet(f,FILES);steps.append(dict(step=name,squeal=got,plain=judge(),executions=dict(collections.Counter(r['file']+' as '+r['user'] for r in f.ran()))))
        step('first');f.write('lib/load.cjs',ldr.replace('=>1;','=>2;'));step('broken');f.write('lib/load.cjs',ldr+'// repaired\n');step('repaired')
        f.write(f'gen{rnd}/x.{ext}',give);step('missed name made');rec['steps']=steps
        rec['wrong']=[(s['step'],x,s['squeal'][x]['verdict'],s['plain'][x]) for s in steps for x in FILES if s['squeal'][x]['state']=='current' and s['squeal'][x]['verdict']!=s['plain'][x]]
        rec['none']=[(s['step'],x,(s['squeal'][x]['reason'] or '')[:160]) for s in steps for x in FILES if s['squeal'][x]['state']!='current']
    except Exception as e: rec['error']=repr(e)[:3000]
    finally: f.stop();f.clean()
    return rec
if __name__=='__main__':
    sides=sys.argv[2:] or ['base','head']
    todo=[(r,s,k,h) for r in range(int(sys.argv[1])) for k,h in (('node','import'),('node','require'),('jest','require')) for s in sides]
    with ThreadPoolExecutor(int(os.environ.get('PAR','4'))) as ex:
        for r in ex.map(one,todo):
            out('D',[r]);print(r['cell'],r['side'],r['round'],'ERROR '+r['error'][:700] if 'error' in r else dict(plain=[list(s['plain'].values()) for s in r['steps']],squeal=[[x['verdict'] for x in s['squeal'].values()] for s in r['steps']],wrong=r['wrong'],none=r['none'],last=r['steps'][-1]['executions']),flush=True)
