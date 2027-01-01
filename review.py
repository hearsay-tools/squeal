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
delays=[0,1,4,10,25,50]
classes=['sync','promise','after','again','asyncagain','lost','long','append','mode','hex','base64','binary','viaLink','swap','twolooks','same','afterstat','getbad','mixed','syncafter','forced','ascii','utf16','executable']
def test(i,kind,delay,peer):
    n=f't{i:03}.test.'+('mjs' if vt else 'js');f='out/nested/x'+str(i)
    code="fs.writeFileSync(f,'one');"; read="eq(fs.readFileSync(f,'utf8'),'two');";action='two'; phase='between'
    if kind in ('promise','asyncagain','after','mixed'):
        code="await fs.promises.writeFile(f,'one');"; read="eq(await fs.promises.readFile(f,'utf8'),'two');"
    if kind in ('again','asyncagain','after','syncafter','afterstat','mixed'):
        phase='after';code+="eq(fs.readFileSync(f,'utf8'),'one');"
    if kind in ('after','syncafter'): read=''
    if kind=='lost': action='unlink';read='eq(fs.existsSync(f),false);'
    if kind=='long': action='long';read='eq(fs.statSync(f).size,4);'
    if kind=='append': action='append';read="eq(fs.readFileSync(f,'utf8'),'one!');"
    if kind=='mode': action='exec';read="eq(fs.statSync(f).mode&0o111,0o111);"
    if kind=='forced': code="fs.rmSync(f,{force:true});fs.writeFileSync(f,'one');"; action='exec'; read="eq(fs.statSync(f).mode&0o111,0o111);"
    if kind=='ascii': code="fs.writeFileSync(f,'A');"; action='ascii';read="eq(fs.readFileSync(f,'ascii'),'A');"
    if kind=='utf16': code="fs.writeFileSync(f,'hi');"; action='utf16';read="eq(fs.readFileSync(f,'utf16le'),'hi');"
    if kind=='executable': action='exec'; read="fs.accessSync(f,fs.constants.X_OK);eq(fs.readFileSync(f,'utf8'),'one');"
    if kind=='hex': code="fs.writeFileSync(f,'6869');"; action='hi';read="eq(fs.readFileSync(f,'hex'),'6869');"
    if kind=='base64': code="fs.writeFileSync(f,'aGk=');"; action='hi';read="eq(await fs.promises.readFile(f,'base64'),'aGk=');"
    if kind=='binary': read="eq(fs.readFileSync(f).toString(),'two');"
    if kind=='viaLink': action='viaLink'
    if kind=='swap': action='swap'
    if kind=='twolooks': code+="eq(fs.existsSync(f),true);";phase='afterLook'
    if kind=='same': action='one'; read="eq(fs.readFileSync(f,'utf8'),'one');"
    if kind=='afterstat': action='long'; read='eq((await fs.promises.stat(f)).size,4);'
    if kind=='getbad': read="eq(await promisify(fs.readFile)(f,'utf8'),'two');"
    if kind=='mixed': read="eq(fs.readFileSync(f,'utf8'),'two');fs.writeFileSync(f,'three');eq(fs.readFileSync(f,'utf8'),'three');"
    ms=800 if peer else 115
    body=head+f'''\ntest('probe{i}',async()=>{{const f='{f}',eq=(a,b)=>{{if(a!==b) throw Error(a+' != '+b)}};let result='P';try{{{code}const sign='{i}-'+Date.now();fs.writeFileSync('../go/'+sign,'');await new Promise(r=>setTimeout(r,{ms}));{read}}}catch(e){{result='F:'+e.message;throw e}}finally{{fs.appendFileSync('../res{i}',result+'\\n')}}}},10000);'''
    return dict(i=i,k=kind,delay=delay,f=f,name=n,body=body,act=action,phase=phase)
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
                p=trial/c['f'];p.write_text('outside');p.chmod(0o644)
        time.sleep(1);final=snap(); k1=keys()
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
        if wrong and c['delay']==0: print('REPRO',who,i,c['body'])
    print('COUNT',who,runner,counts)
cs=[test(300+j*6+k,kind,delay,False) for j,kind in enumerate(classes) for k,delay in enumerate(delays)]
sides=[(which,cli)]
if (which=='base')==vt: sides.append(('stable',TMP/'stable/plugins/claude-code/bin/squeal'))
for who,cmd in sides:
    for i in range(0,len(cs),36): race(who,cmd,cs[i:i+36])
    if vt:
        for j,kind in enumerate(['sync','again','after','hex','promise','asyncagain']):
            race(who,cmd,[test(444+j,kind,delays[j],True)],True)
