import json, os, random, shutil, subprocess as sp, sys, time
from pathlib import Path
from collections import Counter
sys.path.insert(0,str(Path.cwd()/'test/keys/program'))
from side import Side
TMP=Path(os.environ['TMPDIR']); which,runner=sys.argv[1:]; vt=runner=='vitest'
cli=Path.cwd()/'rust/target/debug/squeal'
print('SEED',1324,which,runner,sp.check_output(['node','-v'],text=True))
head="import {it as test} from 'vitest';import fs from 'node:fs';import {execFileSync} from 'node:child_process';import {Worker} from 'node:worker_threads';import {once} from 'node:events';import {promisify} from 'node:util';" if vt else "const fs=require('node:fs'),{execFileSync}=require('node:child_process'),{Worker}=require('node:worker_threads'),{once}=require('node:events'),{promisify}=require('node:util');"
import threading,heapq
# Each case records markers outside the project. The test doesn't look at writer markers or its own log.
# External and peer writers do not run on the cold copy.
head+="import {pathToFileURL} from 'node:url';import * as p from 'node:fs/promises';import {resolve} from 'node:path';"
forms=['plain','url','buf','chdir']
classes=['blob','chmod','chmodP','chmodC','utimes','utimesP','utimesC','readlink','readlinkP','readlinkC','statfs','statfsP','statfsC','cp','cpP','cpC','rename','renameP','renameC','handle','child','worker','blobRestore','blobOnly','blobLast','fd','statfsDir','statfsDirP','statfsDirC','glob']
def test(i,kind,form):
    n=f't{i:03}.test.mjs';f=f'out/nested/d{i}/f';d=f'out/nested/d{i}'
    code="fs.writeFileSync(f,'one');"
    if kind not in ['blobOnly','blobLast']: code+="eq(fs.readFileSync(f,'utf8'),'one');"
    action='two'; phase=form
    wrap={'url':'pathToFileURL({})','buf':'Buffer.from({})','chdir':'{}.slice(4)','plain':'{}'}[form]
    make=lambda a:wrap.format(a)
    q='const x='+make('f')+',y='+make('d')+',z='+make('(d+"to")')+',dst='+make('(d+"to/f")')+';'
    if form=='chdir': q+='process.chdir("out");'
    read=''; method=kind[:-1] if kind.endswith(('P','C')) else kind
    def fn(m,a):
        if kind.endswith('P'):return f'await p.{m}({a})'
        if kind.endswith('C'):return f'await promisify(fs.{m})({a})'
        return f'fs.{m}Sync({a})'
    if method in ['chmod','utimes','readlink','statfs','statfsDir']:
        params={'chmod':'x,0o644','utimes':'x,1,1','readlink':'x','statfs':'x','statfsDir':'y'}[method]
        action='dir' if method=='statfsDir' else 'unlink'
        read="let err;try{"+fn('statfs' if method=='statfsDir' else method,params)+"}catch(e){err=e.code}eq(err,'ENOENT');"
    elif method=='cp': read=fn('cp','y,z,{recursive:true}')+";eq(fs.readFileSync(dst,'utf8'),'two');"
    elif method=='rename': read=fn('rename','y,z')+';'+fn('rename','z,y')+";eq(await (await fs.openAsBlob(x)).text(),'two');"
    elif method=='handle': read="const h=await p.open(x,'r');try{eq(await h.readFile('utf8'),'two')}finally{await h.close()}"
    elif method=='fd': read="const h=fs.openSync(x,'r');try{eq(fs.readFileSync(h,'utf8'),'two')}finally{fs.closeSync(h)}"
    elif method in ['child','worker']:
        expr=make('"'+f+'"'); script='const fs=require("node:fs"),{pathToFileURL}=require("node:url");const x='+expr+';fs.openAsBlob(x).then(b=>b.text()).then(t=>{if(t!=="two")throw Error(t)})'
        if method=='child': read=f"execFileSync(process.execPath,['-e',{script!r}]);"
        else: read=f"const w=new Worker({script!r},{{eval:true}});eq((await once(w,'exit'))[0],0);"
    elif method=='glob':
        action='unlink';read="eq(fs.globSync('"+(f[4:] if form=='chdir' else f)+"').length,0);"
    else:
        read="eq(await (await fs.openAsBlob(x)).text(),'two');"
        if kind=='blobLast':read+="fs.writeFileSync(x,'end');eq(fs.readFileSync(x,'utf8'),'end');"
        if kind=='blobRestore':read+="fs.writeFileSync(x,'one');eq(fs.readFileSync(x,'utf8'),'one');"
    if action=='dir': code="fs.mkdirSync(d,{recursive:true});"+code
    body=head+f'''\ntest('probe{i}',async()=>{{const f='{f}',d='{d}',cwd=process.cwd(),eq=(a,b)=>{{if(a!==b) throw Error(a+' != '+b)}};let result='P';try{{{code}const sign='{i}-'+Date.now();fs.writeFileSync('../go/'+sign,'');await new Promise(r=>setTimeout(r,160));{q}{read}}}catch(e){{result='F:'+e.message.split('\\n')[0];throw e}}finally{{if(cwd!==process.cwd())process.chdir(cwd);fs.appendFileSync('../res{i}',result+'\\n')}}}},10000);'''
    return dict(i=i,k=kind,delay=5,f=f,name=n,body=body,act=action,phase=phase)
def race(who,cmd,cs,peer=False):
    place=TMP/f'{who}-{runner}-r{cs[0]["i"]}'; files={c['name']:c['body'] for c in cs}; files['package.json']='{"name":"sample","private":true}'
    links={}; config={}
    if vt:
        links['node_modules/vitest']=(Path.cwd()/'node_modules/vitest').resolve(); files['vitest.config.mjs']="export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:3}};"
    else:
        files['jest.config.js']="module.exports={testEnvironment:'node',transform:{},testMatch:['<rootDir>/*.test.js']};"; config={'jest':[{'name':'app','config':'jest.config.js'}]}
    if peer:
        c=cs[0];value='hi' if c['k']=='hex' else 'two';f=c['f']; delay=c['delay']
        files['u.test.mjs']=head+f'''\ntest('peer',async()=>{{const start=Date.now();let next;do{{next=fs.readdirSync('../go').find(p=>!fs.existsSync('../done/'+p));if(!next)await new Promise(r=>setTimeout(r,3))}}while(!next&&Date.now()-start<1800);if(next){{await new Promise(r=>setTimeout(r,{delay}));fs.writeFileSync('{f}','{value}');fs.writeFileSync('../done/'+next,String(Date.now()-Number(next.split('-')[1])));}}}},10000);'''
    side=Side(who,[str(cmd)],place,files,config,{'GIT_NO_REPLACE_OBJECTS':'1'},links,ignored='out/\nnode_modules/\n'); root=side.root
    if not vt: sp.run(['cp','-a',TMP/'jest/node_modules',root],check=True)
    (root/'out/nested').mkdir(parents=True);(place/'go').mkdir();(place/'done').mkdir()
    byid={c['i']:c for c in cs}
    for c in cs:
        (root/c['f']).parent.mkdir(exist_ok=True)
        if c['act']=='viaLink': (root/(c['f']+'alias')).symlink_to(Path(c['f']).name)
    def snap():
        res=sp.run([cmd,'status','--json',*[c['name'] for c in cs]],cwd=root,env=side.shell,capture_output=True,text=True,timeout=40)
        val=json.loads(res.stdout)['selection']; rows=val['testFiles']; print('STATUS',who,cs[0]['i'],res.returncode,val['result'],len(rows))
        return {x.get('testFile',x).get('path'):('P' if x.get('state')=='current' and x.get('verdict')=='pass' else x.get('state','?')[:1]) for x in rows}
    def marks(home,i):
        mark=home/f'res{i}';return mark.read_text().splitlines() if mark.exists() else ['?']
    def keys(): return {r['path']:r['key'] for r in side.rows('SELECT path,key FROM test_file_keys')}
    stopped=threading.Event()
    def writer():
        pending=[];seen=set()
        while not stopped.is_set():
            for k in set(os.listdir(place/'go'))-seen:
                i,at=map(int,k.split('-')); c=byid[i];seen.add(k);heapq.heappush(pending,(at+c['delay'],k))
            while pending and pending[0][0] <= time.time()*1000:
                _,k=heapq.heappop(pending); i,at=map(int,k.split('-')); c=byid[i];p=root/c['f'];a=c['act']
                if a=='unlink': p.unlink(missing_ok=True)
                elif a=='dir': p.unlink(missing_ok=True);p.parent.rmdir()
                elif a=='exec': p.write_text('one');p.chmod(0o755)
                elif a=='ascii': p.write_bytes(bytes([193]))
                elif a=='utf16': p.write_bytes('hi'.encode('utf-16le'))
                elif a=='viaLink': Path(str(p)+'alias').write_text('two')
                elif a=='swap': q=place/'swap';q.write_text('two');q.replace(p)
                elif a=='append':
                    with p.open('a') as h: h.write('!')
                else: p.write_text(a)
                (place/'done'/k).write_text(str(int(time.time()*1000)-at))
            time.sleep(.001)
    t=threading.Thread(target=writer)
    if not peer:t.start()
    try:
        side.cli('start');side.cli('run','tests','--wait','90000');print('START',who,*side.log[-2:]);time.sleep(.6)
        initial=snap(); k0=keys(); observed={c['i']:marks(place,c['i']) for c in cs};done=list((place/'done').iterdir())
        fresh=place/'cold'/'repo';fresh.mkdir(parents=True);(fresh.parent/'go').mkdir();(fresh.parent/'done').mkdir()
        for file in files: shutil.copy2(root/file,fresh/file)
        (fresh/'node_modules').symlink_to(root/'node_modules');sp.run(['cp','-a',root/'out',fresh],check=True)
        for c in cs:
            for trial in [fresh,root]:
                p=trial/c['f'];p.parent.mkdir(exist_ok=True);p.write_text('outside');p.chmod(0o644)
        time.sleep(2);final=snap(); k1=keys()
        for c in cs:
            if initial.get(c['name'])=='P' and final.get(c['name'])=='P' and c['k'] not in ('after','syncafter','same') and (who=='head' or c['delay']==0):
                res=sp.run([cmd,'status','--json',c['name']],cwd=root,env=side.shell,capture_output=True,text=True,timeout=30)
                data=json.loads(res.stdout);sel=data['selection'];print('NAMED',who,c['i'],res.returncode,sel['result'],data.get('revision'),k0.get(c['name']),k1.get(c['name']))
    finally:
        stopped.set()
        if not peer:t.join()
        side.stop()
    run=['node','node_modules/vitest/vitest.mjs','run','--no-cache'] if vt else ['node','node_modules/jest/bin/jest.js','--runInBand','--no-cache','--ci']
    if peer: run.append(cs[0]['name'])
    actual=sp.run(run,cwd=fresh,env=side.shell,text=True,capture_output=True,timeout=150)
    print('FRESH',who,actual.returncode,actual.stdout[-240:],actual.stderr[-200:]); counts=Counter()
    for c in cs:
        i=c['i'];nm=c['name']; a=observed[i]; b=marks(fresh.parent,i); before=initial.get(nm,'?');after=final.get(nm,'?');key='=' if k0.get(nm) and k0[nm]==k1.get(nm) else '!';v=before+after+key+b[-1][:1];counts[v]+=1
        wrong=before==after=='P' and b[-1].startswith('F:') and a[-1]=='P'
        elapsed=','.join(x.read_text() for x in sorted(done) if x.name.startswith(str(i)+'-')) or 'none'
        print('ROW',who,runner,i,('peer-' if peer else '')+c['k'],c['phase'],c['delay'],''.join(x[0] for x in a),v,'OLD' if wrong else '-',elapsed,b[-1][2:100])
        if wrong or a[0]!='P': print('REPRO',who,i,c['body'])
    print('COUNT',who,runner,counts)
cs=[test(600+j*4+k,kind,form) for j,kind in enumerate(classes) for k,form in enumerate(forms)]
if which=='stable': cli=TMP/'stable/plugins/claude-code/bin/squeal'
if which in ['control','stable']: cs=[c for c in cs if c['k'] in ['blobOnly','blob','blobLast','statfsDir','chmod','readlink','utimes','statfs','rename','cp','child','worker']]
for i in range(0,len(cs),40):race(which,cli,cs[i:i+40])
