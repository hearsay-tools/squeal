import json, os, random, shutil, subprocess as sp, sys, time
from pathlib import Path
from collections import Counter
sys.path.insert(0,str(Path.cwd()/'test/keys/program'))
from side import Side
TMP=Path(os.environ['TMPDIR']); which,runner=sys.argv[1:]; vt=runner=='vitest'
cli=Path.cwd()/'rust/target/debug/squeal'
print('SEED',1324,which,runner,sp.check_output(['node','-v'],text=True))
head="import {it as test} from 'vitest';import fs from 'node:fs';import {execFileSync} from 'node:child_process';import {Worker} from 'node:worker_threads';import {once} from 'node:events';import {promisify} from 'node:util';" if vt else "const fs=require('node:fs'),{execFileSync}=require('node:child_process'),{Worker}=require('node:worker_threads'),{once}=require('node:events'),{promisify}=require('node:util');"
scenarios=[
 ('normal','W R','change'),('old','O W R','change'),('prior','E W R','remove'),('size','S W R','change'),('list','L W R','remove'),
 ('newmode','W R M','chmod'),('replace','U W R','remove'),('failed','X W R','remove'),('empty','T W R','remove'),('absent','N W R U','add'),
 ('append','A B','change'),('copy','C R','seed'),('move','Y W R','remove'),('mkdir','D W R','change'),('twice','W R W R','remove'),
 ('callback','K R','change'),('stream','Z R','remove'),('child','H R','change'),('worker','J R','remove'),('link','W I','change'),
 ('hard','W G','change'),('dots','W P','remove'),('aliased','W Q R','link'),('symlink','W Q R','sym'),('mode','W M R','chmod'),
 ('check','O','change'),('new','W R','remove'),('access','V W R','remove'),('readback','W R U','add'),('mix','','change')]
ops={'W':"fs.writeFileSync(f,'new');",'R':"eq(fs.readFileSync(f,'utf8'),'new');",'O':"eq(fs.readFileSync(f,'utf8'),'old');",'E':'eq(fs.existsSync(f),true);','S':'eq(fs.statSync(f).size,3);','L':'eq(fs.readdirSync(d).includes(n),true);','M':'eq(fs.statSync(f).mode & 0o111,0);','U':'fs.unlinkSync(f);','X':"{let err;try{fs.writeFileSync(f,'x',{flag:'wx'})}catch(e){err=e.code}eq(err,'EEXIST')}",'T':'fs.truncateSync(f,0);','N':'eq(fs.existsSync(f),false);','A':"fs.appendFileSync(f,'!');",'B':"eq(fs.readFileSync(f,'utf8'),'old!');",'C':'fs.copyFileSync(f+"src",f);','Y':'fs.renameSync(f,f+"bak");','D':'fs.mkdirSync(d,{recursive:true});eq(fs.existsSync(d),true);','K':"await promisify(fs.writeFile)(f,'new');",'Z':"{const w=fs.createWriteStream(f);w.end('new');await once(w,'close');}",'H':'''execFileSync(process.execPath,['-e',"require('fs').writeFileSync(process.argv[1],'new')",f]);''','J':'''{let w=new Worker("require('fs').writeFileSync(require('worker_threads').workerData,'new')",{eval:true,workerData:f});await once(w,'exit')}''','I':"eq(fs.readFileSync(f+'sym','utf8'),'new');",'G':"eq(fs.readFileSync(f+'hard','utf8'),'new');",'P':"eq(fs.readFileSync(d+'/sub/../'+n,'utf8'),'new');",'Q':"fs.writeFileSync(f+'q','two');",'V':'fs.accessSync(f);'}
def make(r,i,case):
    label,seq,mut=case; d=f'out/p{i//2}'; n='plant' if which=='plant' else f'x{i}'; f=f'{d}/{n}'
    name=f't{i:03}.test.'+('mjs' if vt else 'js')
    if label=='mix':
        a=list('OESLV');r.shuffle(a); seq=' '.join(a[:r.randrange(1,5)]+['W','R']); mut=r.choice(['change','remove'])
    styles=[]; text=''
    for key in seq.split():
        part=ops[key]; style=r.randrange(3) if key in 'WROSMUTACDVYLBGIPQ' else 0
        if style and label not in ('normal','plant'):
            part=part.replace('fs.', 'await fs.promises.').replace('Sync(', '(')
            if style==2:
                import re
                part=re.sub(r'await fs.promises.(\w+)\(',r'await promisify(fs.\1)(',part)
            styles.append(key.lower() if style==1 else '*'+key)
        else: styles.append(key)
        if style and key in 'MSL':
            part=part.replace('eq(await ', 'eq((await ').replace(').size',')).size').replace(').mode',')).mode').replace(').includes',')).includes')
        if key=='D': part=part.split(';')[0]+';eq(fs.existsSync(d),true);'
        if key=='B': part=part.replace('eq(', 'eq((').replace(",'old!');", ").startsWith('old!'),true);")
        if key=='O' and label!='check': part=part.replace('eq(', 'eq((').replace(",'old');", ").length,3);")
        text+=part
    body=head+f'''\ntest('probe{i}',async()=>{{const d='{d}',n='{n}',f=d+'/'+n;const eq=(a,b)=>{{if(a!==b)throw Error(String(a)+' != '+String(b))}};let result='P';try{{{text}}}catch(e){{result='F:'+e.message;throw e}}finally{{fs.appendFileSync('../res{i}',result+'\\n')}}}},15000);'''
    return dict(i=i,kind=label,ops=''.join(styles),d=d,f=f,n=n,mut=mut,name=name,body=body)
def cases():
    r=random.Random(1324); out=[]
    for k in range(10):
        shuffled=scenarios.copy();r.shuffle(shuffled)
        for case in shuffled: out.append(make(r,len(out),case))
    if which=='plant': return [make(r,0,('plant','E W R','remove'))]
    return out

def change(root,c):
    f=root/c['f']; how=c['mut']
    if how=='remove': f.unlink(missing_ok=True)
    if how in ['change','add']: f.write_text('broken')
    if how=='seed': Path(str(f)+'src').write_text('broken')
    if how=='chmod': f.chmod(0o755)
    if how in ('link','sym'):
        q=Path(str(f)+'q');q.unlink(missing_ok=True)
        if how=='link': os.link(f,q)
        else: q.symlink_to(f.name)

def sample(who,cmd,cs):
    place=TMP/f'{who}-{runner}-{cs[0]["i"]}'; files={c['name']:c['body'] for c in cs}; files['package.json']='{"name":"sample","private":true}'
    links={}; config={}
    if vt:
        links['node_modules/vitest']=(Path.cwd()/'node_modules/vitest').resolve(); files['vitest.config.mjs']="export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:3}};"
    else:
        files['jest.config.js']="module.exports={testEnvironment:'node',transform:{},testMatch:['<rootDir>/*.test.js']};"; config={'jest':[{'name':'app','config':'jest.config.js'}]}
    side=Side(who,[str(cmd)],place,files,config,{'GIT_NO_REPLACE_OBJECTS':'1'},links,ignored='out/\nnode_modules/\n'); root=side.root
    if not vt: sp.run(['cp','-a',TMP/'jest/node_modules',root],check=True)
    for c in cs:
        f=root/c['f']; (f.parent/'sub').mkdir(parents=True,exist_ok=True)
        if c['kind'] not in ('new','absent','newmode'): f.write_text('old')
        if c['kind']=='copy': Path(str(f)+'src').write_text('new')
        if c['kind']=='hard': os.link(f,str(f)+'hard')
        if c['kind']=='link': Path(str(f)+'sym').symlink_to(f.name)
    def snap():
        res=sp.run([cmd,'status','--json',*[c['name'] for c in cs]],cwd=root,env=side.shell,capture_output=True,text=True,timeout=40)
        try:
            val=json.loads(res.stdout)['selection']; rows=val['testFiles']; print('STATUS',who,cs[0]['i'],res.returncode,val['result'],len(rows),str(rows[:1])[:450])
            return {x.get('testFile',x).get('path'):('P' if x.get('state')=='current' and x.get('verdict')=='pass' else x.get('state','?')[:1]) for x in rows}
        except Exception:
            print('ERR',res.stdout[-400:],res.stderr[-400:]);raise
    def marks(home,i):
        mark=home/f'res{i}';return mark.read_text().splitlines() if mark.exists() else ['?']
    def keys():
        return {r['path']:r['key'] for r in side.rows('SELECT path,key FROM test_file_keys')}
    try:
        side.cli('start');side.cli('run','tests','--wait','90000');print('START',who,*side.log[-2:]);time.sleep(1)
        initial=snap(); k0=keys(); observed={c['i']:marks(place,c['i']) for c in cs}
        fresh=place/'cold'/'repo';fresh.mkdir(parents=True)
        for file in files: shutil.copy2(root/file,fresh/file)
        (fresh/'node_modules').symlink_to(root/'node_modules');sp.run(['cp','-a',root/'out',fresh],check=True)
        for c in cs: change(fresh,c);change(root,c)
        time.sleep(2); final=snap(); k1=keys()
        for c in cs:
            if who!='stable' and initial.get(c['name'])=='P' and final.get(c['name'])=='P' and (c['i']>=450 or c['kind'] in ('failed','replace','move','empty','newmode','aliased','symlink','plant')):
                res=sp.run([cmd,'status','--json',c['name']],cwd=root,env=side.shell,capture_output=True,text=True,timeout=30)
                data=json.loads(res.stdout);sel=data['selection'];print('NAMED',who,c['i'],res.returncode,sel['result'],data.get('revision'),k0.get(c['name']),k1.get(c['name']))
    finally: side.stop()
    run=['node','node_modules/vitest/vitest.mjs','run','--no-cache'] if vt else ['node','node_modules/jest/bin/jest.js','--runInBand','--no-cache','--ci']
    actual=sp.run(run,cwd=fresh,env=side.shell,text=True,capture_output=True,timeout=150)
    print('FRESH',who,actual.returncode,actual.stdout[-300:],actual.stderr[-350:]); counts=Counter()
    for c in cs:
        i=c['i'];nm=c['name']; a=observed[i]; b=marks(fresh.parent,i); before=initial.get(nm,'?');after=final.get(nm,'?');key='=' if k0.get(nm) and k0[nm]==k1.get(nm) else '!';v=before+after+key+b[-1][:1];counts[v]+=1
        wrong=before==after=='P' and b[-1].startswith('F:') and a[-1]=='P'
        print('ROW',who,runner,i,c['kind'],c['ops'],c['mut'],''.join(x[0] for x in a),v,'OLD' if wrong else '-',b[-1][2:100]);
        if wrong: print('REPRO',who,i,c['body'])
    print('COUNT',who,runner,counts)
    if which=='plant': assert counts['PP=F']==1,counts
    if any('?' in v for v in counts):print('INCOMPLETE',side.log[-3:])
cs=cases()
ops.update({'F':'fs.rmSync(f,{force:true});','e':'eq(fs.existsSync(f),true);','l':'eq(fs.readdirSync(d).includes(n),true);','m':'eq(fs.statSync(d).isDirectory(),true);','u':'fs.rmSync(f);'})
for j,op in enumerate(['F W R','W R e','W R l','W R m','W R u','W R M','D W R e','W R L','D F W R','W R']):
    for k in range(4):
        c=make(random.Random(1324+j*4+k),800+j*4+k,('normal',op,'change'));c['kind']='ordinary'+str(j);cs.append(c)
for i in range(0,len(cs),60): sample(which,cli,cs[i:i+60])
