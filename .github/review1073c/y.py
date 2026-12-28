"""Cell Y: X with the moment of the removal swept: <ms> after the second look has FOUND the name; the test ends at once after that look.
usage: y.py <rounds> <where,..> <side,..> <ms,..>"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
FILES=['a.test.mjs','b.test.mjs']
def one(arg):
    n,side,where,ms,v,name,known=arg;f=Fx(side,f'/fx/{v}','y',pool=where=='guest');rec=dict(cell=f'Y/{where}/{ms}/{name}/{known}',side=side,sha=f.sha,round=n,vitest=v)
    try:
        f.write('vitest.config.mjs',"export default {test:{include:['*.test.mjs'],testTimeout:60000}};\n")
        f.write('lib/load.mjs',"import {pathToFileURL} from 'node:url';\nexport const load=(p,q='')=>import(pathToFileURL(p).href+q);\n")
        # the removal is done by a helper that waits in the tree of the run, so no ssh start is in the measured time
        f.write('a.test.mjs',"import {test,expect} from 'vitest';import {appendFileSync,existsSync,writeFileSync} from 'node:fs';import {userInfo} from 'node:os';import {join} from 'node:path';import {load} from './lib/load.mjs';\n"
         +say(f,FILES[0])+f"const G={json.dumps(str(f.gate))},name=join(process.cwd(),{json.dumps(name)});const get=async q=>{{try{{return (await load(name,q)).default}}catch{{return 0}}}};\n"
         "const hold=async w=>{say(w);if(process.env.PROBE_PLAIN)return;const by=Date.now()+30000;while(!existsSync(`${G}/${w}`)){if(Date.now()>by)throw new Error('gate');await new Promise(r=>setTimeout(r,5))}};\n"
         "test('missed name',async()=>{const one=await get('');await hold('one');const two=await get('?again');if(two)writeFileSync(`${G}/found`,'');say('ran',{one,two});expect(two).toBe(WANT)},60000);\n".replace('WANT','0' if known=='old' else '1').replace('?again','?first' if known=='old' else '?again'))
        if '/' in name and name.startswith('src/'): f.write('src/keep.mjs','export {}\n')
        f.write('b.test.mjs',"import {test,expect} from 'vitest';import {load} from './lib/load.mjs';\ntest('loader',()=>expect(typeof load).toBe('function'));\n")
        b=f.base/'bin';b.mkdir();(b/'ssh').write_text('#!/bin/bash\nexec 3>&1\n/usr/bin/ssh "$@" 3>&- | tee -a '+str(f.base)+'/frames-$$ >&3\nexit ${PIPESTATUS[0]}\n');(b/'ssh').chmod(0o755)
        if os.environ.get('FRAMES'): f.env['PATH']=f'{b}:'+f.env['PATH']
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        k=0
        if known=='old':
            (f.gate/'one').touch();f.sq('status','--wait','1','a.test.mjs');got,p=quiet(f,FILES);rec['before']=got;(f.gate/'one').unlink();k=len(f.ran())
            t=(f.root/'a.test.mjs').read_text();f.write('a.test.mjs',t.replace('?first','?again').replace('toBe(0)','toBe(1)'))
        w=subprocess.Popen([*f.cmd,'status','--wait','30000','a.test.mjs'],cwd=f.root,env=f.env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        by=time.monotonic()+30
        while not [r for r in f.ran()[k:] if r['phase']=='one']:
            if time.monotonic()>by: raise RuntimeError(dict(never='one',status=f.sq('status','--json')['out'][-3000:]))
            time.sleep(.01)
        a=f.ran()[k];rec['ranAs']=a['user'];g=str(f.gate)
        js=f"const fs=require('fs');fs.writeFileSync('{g}/ready','');const p=()=>{{if(fs.existsSync('{g}/found')){{setTimeout(()=>{{fs.rmSync('{name}');fs.writeFileSync('{g}/gone',String(Date.now()))}},{ms})}}else setTimeout(p,1)}};fs.mkdirSync(require('path').dirname('{name}'),{{recursive:true}});fs.writeFileSync('{name}','export default 1');p()"
        script=f"cd '{a['cwd']}' && {NODE} -e \"{js}\""
        h=subprocess.Popen(['ssh',*SSH,'guest@127.0.0.1',script] if a['user']=='guest' else ['bash','-c',script])
        while not (f.gate/'ready').exists(): time.sleep(.01)
        time.sleep(.1);(f.gate/'one').touch();rec['helper']=h.wait(30);w.wait(40)
        got,p=quiet(f,FILES);rec['squeal']=got;rec['plain']=plain(f,FILES)
        rec['looks']=[[r['one'],r['two']] for r in f.ran()[k:] if r['phase']=='ran' and r['user']!='plain'];rec['goneAfterLook']=int((f.gate/'gone').read_text())-[r for r in f.ran()[k:] if r['phase']=='ran'][0]['at']
        rec['runs']=f.db('select id,log_dir,started_at,ended_at,end_state from runs order by started_at');rec['files']=[str(x.relative_to(f.root/'.git/squeal')) for x in (f.root/'.git/squeal').rglob('*') if x.is_file()][:60]
        rec['reports']=[]
        for r in rec['runs']:
            for x in pathlib.Path(r['log_dir']).rglob('*') if r['log_dir'] else []:
                if x.is_file(): rec['reports'].append([r['id'][-6:],x.name,x.read_text(errors='replace')[:6000]])
        rec['frames']=[l for x in sorted(f.base.glob('frames-*')) for l in x.read_text(errors='replace').splitlines() if name in l and 'observed' in l]
        rec['why']=[got[x]['reason'] for x in FILES if got[x]['reason']]
        rec['wrongPass']=[x for x in FILES if got[x]['state']=='current' and got[x]['verdict']=='pass' and rec['plain'][x]=='fail'];rec['wrongFail']=[];rec['none']=[x for x in FILES if got[x]['state']!='current']
    except Exception as e: rec['error']=repr(e)[:3500]
    finally:
        (f.gate/'one').touch();f.stop();f.clean()
    return rec
if __name__=='__main__':
    n,wh,sd,ms=int(sys.argv[1]),*[a.split(',') for a in sys.argv[2:5]];v=os.environ.get('VITEST_V','5.0.3');T=collections.defaultdict(list)
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(i,s,w,int(m),v,x,k) for i in range(1,n+1) for x in os.environ.get('NAMES','x.mjs').split(',') for k in os.environ.get('KNOWN','new').split(',') for w in wh for m in ms for s in sd]): out('Y',[r]);T[(r['cell'],r['side'])].append(r)
    for k,rs in sorted(T.items(),key=lambda k:k[0]):
        ok=[r for r in rs if 'error' not in r];print(k[0].ljust(38),k[1].ljust(6),f"n={len(ok)} wrongPass={sum(bool(r['wrongPass']) for r in ok)} none={sum(bool(r['none']) for r in ok)}",'gone after look ms',sorted(r['goneAfterLook'] for r in ok),'runs',[len(r['looks']) for r in ok],[r['error'][:900] for r in rs if 'error' in r][:1],flush=True)
