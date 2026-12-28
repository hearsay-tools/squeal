"""Cell Q: B1 with the window hit on purpose, in many forms. a misses a name; an outsider (own ssh login or shell) makes it; a finds it in the way of <form> and passes for that;
the name goes right after the runner's own last look at it (statSync in the runner's process, by vitest.config), so before the result is taken. `gone` proves that it did.
usage: q.py <rounds> <where,..> <side,..> [form,..]"""
import sys;sys.path.insert(0,'/probe')
from fx import *
from concurrent.futures import ThreadPoolExecutor
# form: name first asked for, name made, its topmost part, what the second look does, extra tracked files
FORMS={
 'same':('x.mjs','x.mjs','x.mjs',"(await load(R+'/x.mjs','?again')).default",{}),
 'src':('src/x.mjs','src/x.mjs','src/x.mjs',"(await load(R+'/src/x.mjs','?again')).default",{'src/keep.mjs':'export {}\n'}),
 'deep':('g/deep/x.mjs','g/deep/x.mjs','g',"(await load(R+'/g/deep/x.mjs','?again')).default",{}),
 'sibling':('x/a.mjs','x/b.mjs','x',"(await load(R+'/x/b.mjs')).default",{}),
 'index':('x/a.mjs','x/index.js','x',"(await load(R+'/x')).default",{}),
 'indexroot':('x','x/index.js','x',"(await load(R+'/x','?again')).default",{}),
 'ext':('x','x.mjs','x.mjs',"(await load(R+'/x','?again')).default",{}),
 'literal':('x.mjs','x.mjs','x.mjs',"(await import('./x.mjs')).default",{}),
 'literalq':('x.mjs','x.mjs','x.mjs',"(await import('./x.mjs?again')).default",{}),
 'via':('x.mjs','x.mjs','x.mjs',"(await load(R+'/y.mjs')).default",{'y.mjs':"export {default} from './x.mjs';\n"}),
 'vialiteral':('x.mjs','x.mjs','x.mjs',"(await import('./y.mjs')).default",{'y.mjs':"export {default} from './x.mjs';\n"}),
 'require':('x.cjs','x.cjs','x.cjs',"createRequire(R+'/a.test.mjs')(R+'/x.cjs').default",{}),
 'native':('x.mjs','x.mjs','x.mjs',"(await nat(R+'/x.mjs')).default",{'nat.cjs':"module.exports=p=>import(require('node:url').pathToFileURL(p).href+'?n');\n"}),
 'readfile':('x.mjs','x.mjs','x.mjs',"Number(readFileSync(R+'/x.mjs','utf8').slice(-1))",{}),
 'exists':('x.mjs','x.mjs','x.mjs',"Number(existsSync(R+'/x.mjs'))",{}),
 'readdir':('x.mjs','x.mjs','x.mjs',"Number(readdirSync(R).includes('x.mjs'))",{}),
 'listonly':('','x.mjs','x.mjs',"Number(readdirSync(R).includes('x.mjs'))",{}),
 'listonlysrc':('','src/x.mjs','src/x.mjs',"Number(readdirSync(R+'/src').includes('x.mjs'))",{'src/keep.mjs':'export {}\n'}),
 'readdirrec':('x.mjs','x.mjs','x.mjs',"Number(readdirSync(R,{recursive:true}).includes('x.mjs'))",{}),
 'readdirdeep':('src/x.mjs','src/x.mjs','src/x.mjs',"Number(readdirSync(R,{recursive:true}).includes('src/x.mjs'))",{'src/keep.mjs':'export {}\n'}),
 'glob':('x.mjs','x.mjs','x.mjs',"Number(globSync('*.mjs',{cwd:R}).includes('x.mjs'))",{}),
 'stat':('x.mjs','x.mjs','x.mjs',"Number(statSync(R+'/x.mjs').isFile())",{}),
 'tmpown':('tmp/x.mjs','tmp/x.mjs','tmp/x.mjs',"(await load(R+'/tmp/x.mjs','?again')).default",{'tmp/keep.txt':'k\n'}),
 'tmpownls':('tmp/x.mjs','tmp/x.mjs','tmp/x.mjs',"Number(readdirSync(R,{recursive:true}).includes('tmp/x.mjs'))",{'tmp/keep.txt':'k\n'}),
 'tmpnew':('tmp/x.mjs','tmp/x.mjs','tmp',"(await load(R+'/tmp/x.mjs','?again')).default",{}),
 'tmpnewls':('tmp/x.mjs','tmp/x.mjs','tmp',"Number(readdirSync(R).includes('tmp'))",{}),
 # the same file loads its own /tmp/<z>/x.mjs, the shape of #393, and misses <root>/tmp/<z>/x.mjs
 'both':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@',"(await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return load(R+'/tmp/@Z@/x.mjs','?again')})()).default",{'tmp/keep.txt':'k\n'}),
 'bothls':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(readdirSync(R+'/tmp').includes('@Z@'))})()",{'tmp/keep.txt':'k\n'}),
 # the sharpest: the same, and the project tracks the folder tmp/<z>, so the topmost missing part is the file itself
 'inload':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return (await load(R+'/tmp/@Z@/x.mjs','?again')).default})()",{'tmp/@Z@/keep.txt':'k\n'}),
 'inls':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(readdirSync(R+'/tmp/@Z@').includes('x.mjs'))})()",{'tmp/@Z@/keep.txt':'k\n'}),
 'inrec':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(readdirSync(R,{recursive:true}).includes('tmp/@Z@/x.mjs'))})()",{'tmp/@Z@/keep.txt':'k\n'}),
 'inexists':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(existsSync(R+'/tmp/@Z@/x.mjs'))})()",{'tmp/@Z@/keep.txt':'k\n'}),
 'incat':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(execFileSync('/bin/cat',[R+'/tmp/@Z@/x.mjs'],{encoding:'utf8'}).trim().slice(-1))})()",{'tmp/@Z@/keep.txt':'k\n'}),
 'inchildnode':('tmp/@Z@/x.mjs','tmp/@Z@/x.mjs','tmp/@Z@/x.mjs',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(execFileSync(process.execPath,['-e',\"import(process.cwd()+'/tmp/@Z@/x.mjs').then(m=>console.log(m.default))\"],{cwd:R,encoding:'utf8'}))})()",{'tmp/@Z@/keep.txt':'k\n'}),
 # only the own module of #393; an outsider makes <root>/tmp, and the test finds that by listing the root (use MS)
 'tmptop':(None,'tmp/x.mjs','tmp',"await (async()=>{mkdirSync('/tmp/@Z@',{recursive:true});writeFileSync('/tmp/@Z@/x.mjs','export default 1');await load('/tmp/@Z@/x.mjs');rmSync('/tmp/@Z@',{recursive:true});return Number(readdirSync(R).includes('tmp'))})()",{}),
 'readdirsrc':('src/x.mjs','src/x.mjs','src/x.mjs',"Number(readdirSync(R+'/src').includes('x.mjs'))",{'src/keep.mjs':'export {}\n'}),
 'childls':('src/x.mjs','src/x.mjs','src/x.mjs',"Number(execFileSync('/bin/ls',[R+'/src'],{encoding:'utf8'}).includes('x.mjs'))",{'src/keep.mjs':'export {}\n'}),
 'childnode':('x.cjs','x.cjs','x.cjs',"Number(execFileSync(process.execPath,['-p',\"require('./x.cjs').default\"],{cwd:R,encoding:'utf8'}))",{}),
 'childcat':('x.mjs','x.mjs','x.mjs',"Number(execFileSync('/bin/cat',[R+'/x.mjs'],{encoding:'utf8'}).trim().slice(-1))",{}),
 'other':('x.mjs','x.mjs','x.mjs',"(await (async()=>{say('second');while(!existsSync(G+'/c-loaded'))await nap(5);return load(R+'/x.mjs','?again')})()).default",{}),
 'case':('X.mjs','x.mjs','x.mjs',"(await load(R+'/x.mjs','?again')).default",{}),
}
MS=os.environ.get('MS','')  # set: no trick; the outsider itself removes the name that many ms after a found it
def one(arg):
    n,side,where,form,v,ms=arg;MS=ms;f=Fx(side,f'/fx/{v}','q',pool=where=='guest');first,made,top,second,extra=[x.replace('@Z@',f.id) if isinstance(x,str) else x for x in FORMS[form]];rec=dict(cell=f'Q/{where}/{form}'+(f'/{ms}ms' if ms else ''),side=side,sha=f.sha,round=n,vitest=v)
    FILES=['a.test.mjs','b.test.mjs']+(['c.test.mjs'] if form=='other' else [])
    try:
        G=str(f.gate)
        f.write('vitest.config.mjs',f"""import {{createRequire}} from 'node:module';
const q=createRequire(import.meta.url),fs=q('node:fs'),{{statSync}}=fs,G={json.dumps(G)};
if(!process.env.PROBE_PLAIN&&!{json.dumps(MS)}){{fs.statSync=(at,...rest)=>{{const was=statSync(at,...rest);
if(String(at).endsWith('/{made}')&&was&&fs.existsSync(G+'/found')){{fs.renameSync(G+'/found',G+'/gone');fs.rmSync(String(at).slice(0,-{len(made)})+'{top}',{{recursive:true}})}}
return was}};q('node:module').syncBuiltinESMExports()}}
export default {{test:{{include:['*.test.mjs'],testTimeout:60000}}}};
""")
        f.write('lib/load.mjs',"import {pathToFileURL} from 'node:url';\nexport const load=(p,q='')=>import(pathToFileURL(p).href+q);\n")
        for k,t in extra.items(): f.write(k.replace('@Z@',f.id),t)
        imp="import {test,expect} from 'vitest';import {appendFileSync,existsSync,readFileSync,readdirSync,globSync,mkdirSync,rmSync,statSync,writeFileSync} from 'node:fs';import {createRequire} from 'node:module';import {execFileSync} from 'node:child_process';import {userInfo} from 'node:os';import {load} from './lib/load.mjs';\n"
        nat="const nat=createRequire(process.cwd()+'/a.test.mjs')('./nat.cjs');\n" if form=='native' else ''
        f.write(FILES[0],imp+say(f,FILES[0])+f"const G={json.dumps(G)},R=process.cwd(),nap=ms=>new Promise(r=>setTimeout(r,ms));{nat}"
         f"const get=async w=>{{try{{return await w()}}catch(e){{return String(e).slice(0,120)}}}};\n"
         f"test('missed name',async()=>{{const one=await get(async()=>"+(f"(await load(R+'/{first}')).default" if first else '0' if first is None else second.replace('Number','0+Number'))+f");if(!process.env.PROBE_PLAIN){{say('one');while(!existsSync(G+'/go'))await nap(5)}}else writeFileSync(G+'/c-loaded','');"
         f"const two=await get(async()=>{second});if(two===1&&!process.env.PROBE_PLAIN)writeFileSync(G+'/found','');say('ran',{{one,two}});expect(two).toBe(1)}});\n")
        f.write(FILES[1],"import {test,expect} from 'vitest';import {load} from './lib/load.mjs';\ntest('loader',()=>expect(typeof load).toBe('function'));\n")
        if form=='other': f.write(FILES[2],imp+say(f,FILES[2])+f"const G={json.dumps(G)};test('other',async()=>{{if(!process.env.PROBE_PLAIN)while(!existsSync(G+'/go'))await new Promise(r=>setTimeout(r,5));let got=0;try{{got=(await load(process.cwd()+'/x.mjs','?again')).default}}catch{{}}writeFileSync(G+'/c-loaded','');say('ran',{{got}});expect([0,1]).toContain(got)}});\n")
        f.commit();s=f.sq('start')
        if s['code']!=0: raise RuntimeError(s)
        w=subprocess.Popen([*f.cmd,'status','--wait','30000','a.test.mjs'],cwd=f.root,env=f.env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        by=time.monotonic()+40
        while not [r for r in f.ran() if r['phase']=='one']:
            if time.monotonic()>by: raise RuntimeError('a never began')
            time.sleep(.01)
        a=[r for r in f.ran() if r['phase']=='one'][0];rec['ranAs']=a['user']
        text='module.exports={default:1}' if made.endswith('.cjs') else 'export default 1'
        script=f"cd '{a['cwd']}' && mkdir -p \"$(dirname '{made}')\" && printf '{text}' > '{made}'"
        if a['user']=='guest': guest(script)
        else:
            r=sh(['bash','-c',script]);assert r['code']==0,r
        if ms:
            js=f"const fs=require('fs'),g='{G}';fs.writeFileSync(g+'/ready','');const p=()=>{{if(fs.existsSync(g+'/found'))setTimeout(()=>{{fs.rmSync('{top}',{{recursive:true}});fs.renameSync(g+'/found',g+'/gone')}},{ms});else setTimeout(p,1)}};p()"
            js=f"cd '{a['cwd']}' && {NODE} -e \"{js}\"";h=subprocess.Popen(['ssh',*SSH,'guest@127.0.0.1',js] if a['user']=='guest' else ['bash','-c',js])
            while not (f.gate/'ready').exists(): time.sleep(.01)
        (f.gate/'go').touch();w.wait(45)
        if ms: rec['helper']=h.wait(10)
        got,p=quiet(f,FILES);rec['squeal']=got
        rec['looks']=[[r['one'],r['two']] for r in f.ran() if r['phase']=='ran' and r['file']==FILES[0] and r['user']!='plain']
        rec['foundThenGone']=rec['looks'][0][1]==1 and (f.gate/'gone').exists();rec['plain']=plain(f,FILES)
        rec['naiveWouldBeWrong']=rec['foundThenGone'] and rec['plain'][FILES[0]]=='fail'
        rec['firstRunKept']=got[FILES[0]]['verdict']=='pass';rec['why']=[got[x]['reason'] for x in FILES if got[x]['reason']]
        rec['reports']=[]
        for r in f.db('select id,log_dir from runs order by started_at')[:3]:
            for x in pathlib.Path(r['log_dir']).rglob('*') if r['log_dir'] else []:
                if x.is_file(): rec['reports'].append([r['id'][-6:],x.name,x.read_text(errors='replace')[:5000]])
        rec['wrongPass']=[x for x in FILES if got[x]['state']=='current' and got[x]['verdict']=='pass' and rec['plain'][x]=='fail'];rec['wrongFail']=[x for x in FILES if got[x]['state']=='current' and got[x]['verdict']=='fail' and rec['plain'][x]=='pass'];rec['none']=[x for x in FILES if got[x]['state']!='current']
    except Exception as e: rec['error']=repr(e)[:2500]
    finally:
        (f.gate/'go').touch();f.stop();f.clean()
    return rec
if __name__=='__main__':
    T=collections.defaultdict(list);forms=sys.argv[4].split(',') if len(sys.argv)>4 else list(FORMS)
    with ThreadPoolExecutor(int(os.environ.get('PAR','8'))) as ex:
        for r in ex.map(one,[(n,s,w,fm,os.environ.get('VITEST_V','5.0.3'),m) for n in range(1,int(sys.argv[1])+1) for w in sys.argv[2].split(',') for fm in forms for m in os.environ.get('MS','').split(',') for s in sys.argv[3].split(',')]): out('Q',[r]);T[r['cell'],r['side']].append(r)
    for k,rs in sorted(T.items()):
        ok=[r for r in rs if 'error' not in r];print(k[0].ljust(20),k[1].ljust(6),f"n={len(ok)} foundThenGone={sum(r['foundThenGone'] for r in ok)} WRONGPASS={sum(bool(r['wrongPass']) for r in ok)} wrongFail={sum(bool(r['wrongFail']) for r in ok)} none={sum(bool(r['none']) for r in ok)} looks={[r['looks'] for r in ok][:1]}"[:330],str([r['why'][:1] for r in ok][:1])[:110],[r['error'][:300] for r in rs if 'error' in r][:1],flush=True)
