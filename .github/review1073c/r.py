"""Cell R: the name comes HERE <lo..hi> s after the edit that starts the run, and stays. a passes only if it does not find it, so the final files fail.
form + '+own': the file also loads a module of a new temporary folder, the shape of #393 (base then has no result).
form: new (x<n>.mjs, a name no run named before), known (the same x.mjs in each round, missing in the round before), shadow (an absolute path outside, which Vite looks for below the project first).
usage: r.py <seconds> <where> <side> <form>    env LO HI. One daemon; rounds until the time is up. Each row is written at once."""
import sys,random;sys.path.insert(0,'/probe')
from fx import *
secs,where,side,asked=float(sys.argv[1]),*sys.argv[2:5];form=asked.removesuffix('+own');OWN=asked!=form;LO,HI=float(os.environ.get('LO','.2')),float(os.environ.get('HI','.65'))
FILES=['a.test.mjs'];f=Fx(side,'/fx/5.0.3','r',pool=where=='guest');T0=time.monotonic();C=collections.Counter()
def test(n,target):
    f.write('a.test.mjs',"import {test,expect} from 'vitest';import {appendFileSync,mkdtempSync,rmSync,writeFileSync} from 'node:fs';import {tmpdir} from 'node:os';import {join} from 'node:path';import {userInfo} from 'node:os';import {load} from './lib/load.mjs';\n"+say(f,FILES[0])
     +("test('own',async()=>{const d=mkdtempSync(join(tmpdir(),'rev-'));const m=join(d,'m.mjs');writeFileSync(m,'export default 7');let got;try{got=(await load(m)).default}finally{rmSync(d,{recursive:true})}expect(got).toBe(7)});\n" if OWN else '')
     +f"test('missed name',async()=>{{let one=0;try{{one=(await load({target})).default}}catch{{}}say('ran',{{round:{n},one}});await new Promise(r=>setTimeout(r,150));expect(one).toBe(0)}});\n")
def ask(): 
    by=time.monotonic()+30
    while True:
        got,p=quiet(f,FILES)
        if FILES[0] in got: return got[FILES[0]],p
        if time.monotonic()>by: raise RuntimeError(dict(noFile=str(p)[:1500]))
b=f.base/'bin';b.mkdir();(b/'ssh').write_text(f'#!/bin/bash\nA="$*"; printf "%s %s\\n" "$(date +%s%3N)" "${{A: -160}}" | tr "\\n" " " >> {f.base}/ssh.log; echo >> {f.base}/ssh.log\nexec 3>&1; /usr/bin/ssh "$@" 3>&- | tee -a {f.base}/frames-$$ >&3; exit ${{PIPESTATUS[0]}}\n');(b/'ssh').chmod(0o755);f.env['PATH']=f'{b}:'+f.env['PATH']
try:
    f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n");f.write('src/keep.mjs','export {};\n')
    f.write('lib/load.mjs',"import {pathToFileURL} from 'node:url';\nexport const load=p=>import(p.startsWith('/gates')||p.startsWith('/tmp')?p:pathToFileURL(p).href);\n");(f.gate/'pub').mkdir()
    test(0,"process.cwd()+'/x.mjs'");f.commit();s=f.sq('start')
    if s['code']!=0: raise RuntimeError(s)
    ask();rnd=random.Random(f'{where}{side}{form}{os.environ.get("SEED","")}');n=0;aim=os.environ.get('AIM');seen=[]
    while time.monotonic()-T0<secs:
        n+=1;rel={'known':'x.mjs','folder':'g/deep/x.mjs','foldernew':f'g/deep/x{n}.mjs'}.get(form,f'x{n}.mjs');target=f"process.cwd()+'/{rel}'"
        if form=='shadow':
            pub=f.gate/'pub'/f'm{n}.mjs';pub.write_text('export default 0');pub.chmod(0o644);rel=str(pub)[1:];target=json.dumps(str(pub))
        rec=dict(cell=f'R/{where}/{asked}',side=side,sha=f.sha,round=n,vitest='5.0.3');k=len(f.ran());d=rnd.uniform(LO,HI);t=time.time()
        if aim and len(seen)>=2: lo,hi=map(float,aim.split(','));d=max(.02,sorted(seen[-5:])[len(seen[-5:])//2]-rnd.uniform(lo,hi)/1000)
        test(n,target);time.sleep(d);p=f.root/rel;p.parent.mkdir(parents=True,exist_ok=True);folder=time.time();gap=rnd.uniform(0,float(os.environ.get('GAP','0')));time.sleep(gap);p.write_text('export default 1');came=time.time()
        got,_=ask();rec.update(name=rel,delay=round(d,3),gap=round(gap,3),folderAt=int(folder*1000),editAt=int(t*1000),cameAt=int(came*1000),answer=got);mine=[r for r in f.ran()[k:]]
        rec['looks']=[[r['round'],r['user'],r['one'],r['at']-int(came*1000)] for r in mine];
        if mine: seen.append(mine[0]['at']/1000-t)
        rec['naive']=bool(mine) and mine[0]['one']==0
        rec['wrongPass']=[];rec['wrongFail']=[];rec['none']=[FILES[0]] if got['state']!='current' else [];rec['why']=[got['reason']] if got['reason'] else []
        if got['state']=='current' and got['verdict']=='pass':
            rec['plain']=plain(f,FILES);rec['final']=p.read_text()
            if rec['plain'][FILES[0]]=='fail':
                rec['wrongPass']=FILES;rec['runs']=f.db('select * from runs order by started_at desc limit 3');rec['keys']=f.db('select * from test_file_keys');rec['inClosure']=[x for r in f.db('select closure_paths c from test_files') for x in json.loads(r['c']) if rel in x];rec['hashes']=[r for r in f.db('select * from file_hashes') if rel in r['path']];rec['frames']=[l[:6000] for x in sorted(f.base.glob('frames-*')) for l in x.read_text(errors='replace').splitlines() if rel in l][-6:]
                names=[r['name'] for r in f.db("select name from sqlite_master where type='table'")];rec['tables']=names;rec['store']={}
                for x in names:
                    try: rec['store'][x]=[str(r)[:700] for r in f.db(f'select * from "{x}"') if rel in str(r) or 'a.test.mjs' in str(r)][-4:]
                    except Exception as e: rec['store'][x]=repr(e)[:80]
                rec['ssh']=(f.base/'ssh.log').read_text()[-3000:] if (f.base/'ssh.log').exists() else '';rec['log']=''.join(x.read_text(errors='replace') for x in (f.root/'.git/squeal').rglob('*') if x.is_file() and x.suffix in('.log','.txt','.jsonl'))[-5000:]
                time.sleep(3);rec['after3s']=ask()[0];f.write('src/keep.mjs',f'export {{}}; // {n}\n');rec['afterEditElsewhere']=ask()[0]
                f.stop();s=f.sq('start');rec['afterRestart']=ask()[0];p.write_text('export default 2');rec['afterEditOfTheFile']=ask()[0]
        elif got['state']=='current' and n%8==1: rec['plain']=plain(f,FILES);rec['wrongFail']=[] if rec['plain'][FILES[0]]=='fail' else FILES
        C['rounds']+=1;C['guest first saw it missing']+=rec['naive'];C['WRONG PASS']+=bool(rec['wrongPass']);C['none']+=bool(rec['none']);out('R',[rec])
        top=f.root/(rel.split('/')[0]);shutil.rmtree(top) if top.is_dir() else top.unlink()
        if form in('known','folder'): ask()
except Exception as e: out('R',[dict(cell=f'R/{where}/{asked}',side=side,error=repr(e)[:2500])]);C['ERR '+repr(e)[:200]]+=1
finally: f.stop();f.clean()
print(where,asked,side,dict(C),flush=True)
