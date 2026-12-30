import sys,os,subprocess as sp,sqlite3,json,tempfile,pathlib,time,traceback
P=pathlib.Path
T=P(os.environ['TMPDIR']); mode=sys.argv[1]; jest=mode=='jest'
runner='jest' if jest else 'vitest'
lib=((P(os.environ['JEST']) if jest else P.cwd())/'node_modules'/runner).resolve(strict=True)
entry=lambda k:(P.cwd()/'stable/plugins/claude-code' if k=='stable' else T/'kits'/k)/'dist/cli/squeal.mjs'
pre="const fs=require('node:fs'),path=require('node:path'),{execFileSync}=require('node:child_process');" if jest else "import {test} from 'vitest';import fs from 'node:fs'; import path from 'node:path'; import {execFileSync} from 'node:child_process';"
suffix='.test.cjs' if jest else '.test.mjs'
KIND={'control':'true','exists':"fs.existsSync('.git')",'kind':"!!fs.statSync('.git')",'child':"!!execFileSync('git',['rev-parse','HEAD'])",'top':"fs.readdirSync('.').includes('.git')"}
WALK='''let d=path.resolve('a/b');while(d!==path.dirname(d)&&!fs.existsSync(path.join(d,'.git')))d=path.dirname(d);
let dir=path.join(d,'.git');if(fs.statSync(dir).isFile())dir=path.resolve(d,fs.readFileSync(dir,'utf8').trim().slice(8));
const head=fs.readFileSync(path.join(dir,'HEAD'),'utf8').trim();'''
class Suite:
 def __init__(self,ops,table=False):
    self.h=h=P(tempfile.mkdtemp(dir=T,prefix='rv-')); self.ops=ops
    self.env=dict(HOME=str(h),PATH=os.environ['PATH'],TMPDIR=str(h/'tmp'),GIT_NO_REPLACE_OBJECTS='1',**{f'GIT_{a}_{b}':c for a in('AUTHOR','COMMITTER') for b,c in(('NAME','T'),('EMAIL','t@example.org'))})
    for sub in ['tmp','main','runs','main/a/b']: (h/sub).mkdir(parents=True)
    self.r=self.main=h/'main'; self.db=self.main/'.git/squeal/store.sqlite'; self.git('init','-q','-b','main',*(['--ref-format=reftable'] if table else [])); self.git('config','test.allowed','yes')
    def W(n,t): (self.main/n).write_text(t)
    W('a/b/kept','abc'); W('.gitignore','node_modules\n');W('package.json','{"name":"w","version":"1.0.0","type":"module"}'); W('package-lock.json','{"name":"w","lockfileVersion":3,"requires":true,"packages":{"":{"name":"w","version":"1.0.0"}}}')
    config=dict(baseline=dict(onStart='lookup-then-run-missing'),coverage=dict(enabled=False),lint=dict(enabled=False))
    if jest:
        config['jest']=[dict(name='kit',config='jest.config.cjs')];W('jest.config.cjs',"module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.cjs']};")
    else: W('vitest.config.mjs',"export default {test:{cache:false,maxWorkers:2,include:['*.test.mjs']}};")
    W('squeal.config.json',json.dumps(config))
    for n,expr in ops.items():
        walk,expr=expr if isinstance(expr,tuple) else ('',expr)
        init="const init=fs.readFileSync("+json.dumps(str(h/'init'))+",'utf8').trim();" if 'init' in expr else ''
        W(n+suffix, pre+"\ntest('assertion',async()=>{fs.appendFileSync("+json.dumps(str(h/'runs'/n))+",'x');"+walk+init+"if(!("+expr+"))throw Error('wrong-"+n+"');});\n")
    self.git('add','-A'); self.git('commit','-qm','initial'); (h/'init').write_text(self.git('rev-parse','HEAD')); self.install(); self.baseline=self.count()
 def install(self):
    (self.r/'node_modules').mkdir(); (self.r/'node_modules'/runner).symlink_to(lib)
 def git(self,*a): return sp.check_output(['git',*a],env=self.env,cwd=self.r,text=True).strip()
 def tree(self,b):
    self.r=self.main; self.git('worktree','add','-q','-b',b,self.h/b);self.r=self.h/b;self.install()
 def call(self,*args):
    c=sp.run([*self.cmd,*args],cwd=self.r,env=self.env,capture_output=True,text=True,timeout=125,stdin=sp.DEVNULL)
    out=(c.stdout+c.stderr).strip(); print('CLI',self.k,self.r.name,*args,'exit',c.returncode,out[:900] if c.returncode else out[:185]);return c.returncode
 def start(self,k):
    self.k=k; self.env['SQUEAL_RUNNER_HOST']=str(entry(k)); self.cmd=['node',str(entry(k))] if k=='stable' else [str(T/'kits'/k/'squeal')]; self.call('start')
 def stop(self): self.call('stop');time.sleep(.4)
 def count(self): return {n:p.stat().st_size if (p:=self.h/'runs'/n).exists() else 0 for n in self.ops}
 def sample(self,label,force=False):
    rc=self.call('run','--all',*(['--force'] if force else []),'--wait','65000');time.sleep(.4)
    end=self.count();delta={n:end[n]-self.baseline[n] for n in end};self.baseline=end
    print('SAMPLE',self.k,label,'exit',rc,'total',sum(delta.values()),'histogram',{x:list(delta.values()).count(x) for x in set(delta.values())})
    with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
        keys={f.split('.')[0]:k for f,k in db.execute('select path,key from test_file_keys join worktrees on worktree_id=id where root=?',(str(self.r),))}
        rows=list(db.execute("select test_path,kind,outcome,validity from known_states s join checks c on s.check_id=c.id join worktrees w on w.id=s.worktree_id where root=? and kind='test'",(str(self.r),)))
        if len(end)<10: print('OBS',db.execute("select value from meta where key like 'observed.%'").fetchall())
    print('STATES',len(rows),[(p,o,v) for p,k,o,v in rows if len(end)<40 or o!='pass' or v!='current'][:50]);print('ROWS',[(n,delta[n],keys.get(n,'?')) for n in end]);self.states={p.split('.')[0]:o for p,k,o,v in rows if v=='current'};return keys,delta,rc


SSH=r"""#!/bin/sh
set -eu
H="${0%/*}"
HOME="$H/there"; export HOME; cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*)
  R=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$R"
  { [ -e "$R/.git" ] || { git init -q -b main "$R"; git -C "$R" fetch -q --no-write-fetch-head "$H/main" refs/heads/main; git -C "$R" update-ref refs/heads/main "$(git -C "$H/main" rev-parse main)"; }
  git -C "$R" update-ref "refs/heads/$(cat "$H/at")" refs/heads/main; git -C "$R" symbolic-ref HEAD "refs/heads/$(cat "$H/at")"; } >&2
  if [ -e "$H/same" ]; then git -C "$R" config test.allowed yes; fi
  cat "$R/.git/config" > "$H/guest-config"
  printf '%s' "$R" > "$H/tree";;
esac
exec sh -c "$cmd"
"""
import random
COMMON=WALK+'''const common=fs.existsSync(path.join(dir,'commondir'))?path.resolve(dir,fs.readFileSync(path.join(dir,'commondir'),'utf8').trim()):dir;'''
STAT="fs.statSync('.git');"
READ="const read=n=>{try{return fs.readFileSync('.git/'+n,'utf8').trim()}catch{return ''}};"
REF="head.startsWith('ref: ')?read(head.slice(5)):head"
TRIO={'head':(WALK,"head==='ref: refs/heads/main'"),'config':(STAT,"fs.readFileSync('.git/config','utf8').includes('allowed = yes')"),'ref':(WALK+READ,'('+REF+')===init'),'loose':(WALK+READ,'!!('+REF+')')}

def check(s,label,force=False):
 print('REF',label,(s.r/'.git/HEAD').read_text().strip() if (s.r/'.git').is_dir() else 'linked',s.git('rev-parse','HEAD'))
 keys,d,rc=s.sample(label);stored=s.states
 # Run the identical test functions directly in a fresh node with no Squeal caching. Omit only the counter.
 program=pre.replace("import {test} from 'vitest';",'')+'\nconst result={};\n'
 for n in s.ops:
    body=(s.r/(n+suffix)).read_text().split(",'x');",1)[1].rsplit('});',1)[0]
    program+="try{(()=>{"+body+"})();result['"+n+"']='pass'}catch(e){result['"+n+"']='fail'}\n"
 program+="console.log(JSON.stringify(result))"
 expected=json.loads(sp.check_output(['node','--input-type=module','-e',program],env=s.env,cwd=s.r,text=True))
 def diff(st):return {n:(st[n],v) for n,v in expected.items() if st.get(n) in ('pass','fail') and st[n]!=v}
 print('COMPARE',s.k,label,stored,expected,'wrong',diff(stored),'unknown',sorted(set(expected)-set(stored)))
 if label=='seed-392-bad':
    planted={**expected,'head':'pass'};print('INJECTED',expected,planted,'FOUND',diff(planted));assert diff(planted)=={'head':('pass','fail')}
 if force:
    s.sample(label+'-forced',True);print('FORCE-COMPARE',s.k,label,stored,s.states,'wrong',diff(s.states))
 return keys,d,rc

def machine(k,variant):
 ops={'remote-config':(STAT,"!fs.readFileSync('.git/config','utf8').includes('allowed = yes')"),'guest-kind':(WALK,"fs.statSync('.git').isDirectory()"),'guest-branch':(WALK,"head!=='ref: refs/heads/bad'"),'guest-loose':(WALK+READ,'!!('+REF+')'),'control':'true'}
 if variant.startswith('issue'):
    setup=WALK+READ+"read('config');fs.existsSync('.git/commondir');"
    ops={'find':(setup,"!!head"),'walk':(setup,"head.startsWith('ref: ')") ,'plugin':(setup+"fs.existsSync('.git/config.worktree');fs.existsSync('.git/reftable/tables.list');",'!!('+REF+')')}
 if variant=='rotate':ops={'matching':(STAT,"fs.readFileSync('.git/config','utf8').includes('allowed = yes')"),'control':'true'}
 s=Suite(ops);h=s.h;main=s.main;linked=variant in ('linked','issue-linked')
 if linked:s.tree('side')
 if variant=='packed':s.git('pack-refs','--all')
 if variant in ['same','rotate']:(h/'same').touch()
 for d in ('.config/squeal','there/node_modules'):(h/d).mkdir(parents=True)
 (h/'there/node_modules/vitest').symlink_to(lib);(h/'ssh').write_text(SSH);(h/'ssh').chmod(0o755);s.env['PATH']=str(h)+':'+s.env['PATH'];(h/'at').write_text('side' if linked else 'other' if variant=='branch' else 'main')
 pools=h/'.config/squeal/pools.json'; remote=variant=='remote-key' or variant.startswith('issue')
 pools.write_text(json.dumps(dict(repositories={str(main):dict(provider='command',providerConfig=dict(acquire=['/bin/sh','-c','echo \'{"v":1,"id":"box","destination":"fake"}\'']),runners=['vitest'],lanes='all',start='eager',planning='remote' if remote else 'local',environmentMode='remote-key' if remote else 'match-local',whenLost='not-run',diskCheck=dict(enabled=False))})))
 s.start(k)
 try:
    if variant.startswith('issue'):
        s.sample('guest-'+variant);s.sample('guest-quiet');
        if k=='base':return
        dest=h/'there'/(h/'tree').read_text();branch='side' if linked else 'main'
        s.git('commit','--allow-empty','-qm','next')
        sp.check_call(['git','-C',dest,'fetch','-q','--no-write-fetch-head',s.r,'refs/heads/'+branch],env=s.env)
        sp.check_call(['git','-C',dest,'update-ref','refs/heads/'+branch,s.git('rev-parse','HEAD')],env=s.env)
        print('SYNC',s.git('rev-parse','HEAD'),(dest/'.git/HEAD').read_text(),(dest/'.git/refs/heads'/branch).read_text());s.sample('guest-commit');s.sample('guest-quiet2');s.sample('guest-force',True);return
    if variant=='rotate':
        s.sample('matched-custom');print('CUSTOM',(h/'guest-config').read_text());s.stop();(h/'same').rename(h/'off');dest=h/'there'/(h/'tree').read_text();sp.check_call(['git','-C',dest,'config','--remove-section','test'],env=s.env);print('PLAIN',(dest/'.git/config').read_text());s.start(k);s.sample('fresh-plain');s.sample('fresh-plain-forced',True);return
    s.sample('guest-'+variant);s.call('why','remote-config'+suffix);s.call('why','guest-loose'+suffix);print('MACHINE',variant,(h/'guest-config').read_text() if (h/'guest-config').exists() else 'none');s.stop();pools.rename(h/'off');s.start(k);check(s,'back-'+variant,True)
 finally:s.stop()

def readers(k,linked):
 b='side' if linked else 'main';ops={'control':'true'}
 for name,p,test in [('head','HEAD',f"v.trim()==='ref: refs/heads/{b}'"),('config','config',"v.includes('allowed = yes')"),('ref','refs/heads/'+b,'v.trim()===init')]:
    fp="'.git/"+p+"'"
    for what,body in [('sync',"v=fs.readFileSync(p,'utf8')"),('prom',"v=await fs.promises.readFile(p,'utf8')"),('stream',"for await(const c of fs.createReadStream(p,'utf8'))v+=c"),('real',"v=fs.realpathSync(p)"),('stat',"v=fs.statSync(p).size"),('exists',"v=fs.existsSync(p)")]:
        init="const p="+fp+";let v='',err=false;try{"+body+"}catch{err=true};"
        cond={'stat':'v===21' if name=='head' else 'v>0','exists':'v','real':'v.endsWith(p)'}.get(what,test)
        ops[name+'-'+what]=(init,('!v' if what=='exists' else 'err') if linked else '!err&&'+cond)
    if linked:
        admin=('../main/.git/worktrees/side/' if name=='head' else '../main/.git/')+p
        ops['outside-'+name]=("const v=fs.readFileSync('"+admin+"','utf8');",test)
 ops['list']=("let v;try{v=fs.readdirSync('.git/refs')}catch{};",'!v' if linked else "!v.includes('custom')")
 s=Suite(ops);g=s.git
 if linked:s.tree(b)
 def compare(tag,force=False):
    print('GROUND',k,b,tag,g('rev-parse','HEAD'),g('branch','--show-current'),g('config','test.allowed'))
    keys,d,rc=s.sample(tag,force)
    program="import fs from 'node:fs';const result={};\n"
    for n in s.ops:
        body=(s.r/(n+suffix)).read_text().split(",'x');",1)[1].rsplit('});',1)[0]
        program+="try{await(async()=>{"+body+"})();result['"+n+"']='pass'}catch(e){result['"+n+"']='fail'}\n"
    expected=json.loads(sp.check_output(['node','--input-type=module','-e',program+'console.log(JSON.stringify(result))'],env=s.env,cwd=s.r,text=True))
    def diff(st):return {n:(st[n],v) for n,v in expected.items() if st.get(n) in ('pass','fail') and st[n]!=v}
    print('OBSERVED',k,b,tag,[(n,d[n],str(keys.get(n))[:8],s.states.get(n),expected[n]) for n in expected]);print('COMPARE',k,b,tag,'wrong',diff(s.states),'unknown',sorted(set(expected)-set(s.states)))
    if tag=='switch' and not linked:
        planted={**expected,'head-sync':'pass'};print('INJECTED',diff(planted));assert diff(planted)=={'head-sync':('pass','fail')}
 s.start(k)
 try:
    compare('seed');g('switch','-qc','otherbranch');compare('switch');g('switch','-q','--detach');compare('detach');g('switch','-q',b);compare('back');g('config','test.allowed','no');compare('setting');g('commit','--allow-empty','-qm','next');compare('commit');g('update-ref','refs/custom/item','HEAD');g('pack-refs','--all');g('update-ref','refs/custom/item2','HEAD');compare('pack');compare('forced',True)
 finally:s.stop()

if mode in ('vitest','jest'):
 for linked in (False,True):
    for k in ('base','head'):readers(k,linked)
if mode=='guest':
 for variant in ('packed','linked','remote-key','rotate'):
    for k in ('base','head'):machine(k,variant)

def take(s,label):
 c=s.count(); p=sp.run([*s.cmd,'status','--full'],cwd=s.r,env=s.env,text=True,capture_output=True,timeout=10)
 with sqlite3.connect(f'file:{s.db}?mode=ro',uri=True) as db:
    rows=db.execute("select k.path,substr(k.key,1,10),k.pending,k.revision,c.kind,s.validity,s.outcome,substr(s.summary,1,200) from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path left join known_states s on s.check_id=c.id and s.worktree_id=w.id where w.root=?",[str(s.r)]).fetchall()
    saved=db.execute("select c.test_path,c.kind,substr(r.key,1,10),r.outcome from results r join checks c on r.check_id=c.id").fetchall()
 print('TAKE',s.k,label,c,rows,'SAVED',saved);print('STATUS',p.returncode,(p.stdout+p.stderr)[:900]);return c

def until(pred,n=12):
 t=time.monotonic()
 while not pred():
    if time.monotonic()-t>n:return False
    time.sleep(.1)
 return True

def rests(k):
 s=Suite({'idx':'true','packed':'true','writer':'true','ctrl':'true'});root=s.r
 src=root/'dep.mjs';src.write_text('export const value=1;')
 p=root/('idx'+suffix)
 initial=p.read_text();later=initial.replace("if(!(true))", "if(!(false))")
 body="if(value>0)fs.readFileSync('.git/index');"
 p.write_text("import {value} from './dep.mjs';"+initial.replace('if(!(true))',body+'if(!(true))'))
 for name,stmt in [('packed',"fs.existsSync('.git/packed-refs');"),('writer',"fs.writeFileSync('.git/check-review','note');")]:
    f=root/(name+suffix);f.write_text(f.read_text().replace('if(!(true))',stmt+'if(!(true))'))
 s.git('add','-A');s.git('commit','-qm','rest');s.start(k)
 try:
    until(lambda:s.count()['idx']>=3,7);time.sleep(2);take(s,'at-rest');s.git('update-index','--index-version=4');time.sleep(32);take(s,'after-timer');src.write_text('export const value=2;');time.sleep(6);take(s,'source2');s.stop();s.start(k);time.sleep(6);take(s,'restart');src.write_text('export const value=3;');time.sleep(5);take(s,'source3');p.write_text(later);time.sleep(5);take(s,'new-test');s.call('status','--wait','5000',p.name)
    s.tree('linked');s.start(k);time.sleep(5);take(s,'link');(s.r/p.name).write_text(later+'//linked');time.sleep(5);take(s,'link-edit');s.stop();s.r=root;take(s,'main-again');s.stop();src.write_text('export const value=4;');p.write_text(initial+'//downtime');s.start(k);time.sleep(6);take(s,'restart-after-edit')
 finally:s.stop()

def middle(k):
 s=Suite({'idx':'true'});root=s.r;p=root/('idx'+suffix);src=root/'dep.mjs';src.write_text('export default 1;');counter=str(s.h/'runs/idx');lock=s.h/'go'
 block="if(x){fs.readFileSync('.git/index');if(fs.statSync("+json.dumps(counter)+").size===3){for(let t=0;t<500&&!fs.existsSync("+json.dumps(str(lock))+");t++)await new Promise(r=>setTimeout(r,20));}}"
 p.write_text("import x from './dep.mjs';"+p.read_text().replace('if(!(true))',block+'if(!x)'))
 s.git('add','-A');s.git('commit','-qm','busy');s.start(k)
 try:
    ok=until(lambda:s.count()['idx']==3,8);print('AT-THIRD',ok);take(s,'inside-third');src.write_text('export default 0;');time.sleep(.4);lock.touch();time.sleep(6);take(s,'post-third');time.sleep(31);take(s,'after-rest');s.call('status','--wait','5000',p.name)
 finally:s.stop()

def transient(k):
 s=Suite({'flip':'true'});p=s.r/('flip'+suffix);h=s.h
 body="""const dir=process.env.HOME;const gate=async name=>{fs.writeFileSync(dir+'/'+name,'go');for(let i=0;i<350&&!fs.existsSync(dir+'/'+name+'-ack');i++)await new Promise(r=>setTimeout(r,10));};await gate('before');const value=fs.readFileSync('.git/config','utf8').includes('allowed = no');await gate('after');"""
 p.write_text(p.read_text().replace('if(!(true))',body+'if(!value)'));s.git('add','-A');s.git('commit','-qm','flip');s.start(k)
 try:
    assert until(lambda:(h/'before').exists());s.git('config','test.allowed','no');(h/'before-ack').touch();assert until(lambda:(h/'after').exists());s.git('config','test.allowed','yes');(h/'after-ack').touch();time.sleep(6);take(s,'transient');s.call('status','--wait','5000',p.name);s.sample('forced',True)
 finally:s.stop()

def stores(first):
 s=Suite({f't{i:03}':'true' for i in range(200)});seen={}
 for i,k in enumerate([first,'head','stable','head','base','head']):
    s.start(k)
    try:
        keys,d,rc=s.sample('plain-'+str(i));counts={o:list(s.states.values()).count(o) for o in set(s.states.values())};diff=lambda x,y:sorted(n for n in set(y)|set(x) if x.get(n)!=y.get(n));print('STORES',first,i,k,rc,len(keys),counts,sum(d.values()),{j:len(diff(then,keys)) for j,then in seen.items()});seen[k]=keys
        if i==1:
            planted=diff(keys,{**keys,'t012':'bad'});print('KEY-FAULT',planted);assert planted==['t012']
            forced,d,rc=s.sample('plain-forced',True);print('COMPUTED',k,len(forced),sum(d.values()),len(diff(keys,forced)),len(diff(seen[first],forced)))
    finally:s.stop()

if mode=='rests':rests('head')
if mode=='middle':
 for k in ('base','head'):transient(k);middle(k)
if mode=='stores':stores('base')
if mode=='stable':stores('stable')
if mode=='stale':
 for k in ['base','head']:
    s=Suite({'stale':'true'});root=s.r;p=root/('stale'+suffix);src=root/'dep.mjs';src.write_text('export default 0;');body="if(x)fs.readFileSync('.git/index');"
    p.write_text("import x from './dep.mjs';"+p.read_text().replace('if(!(true))',body+'if(x===1)'))
    s.git('add','-A');s.git('commit','-qm','state');s.start(k)
    try:
        until(lambda:s.count()['stale']>0);time.sleep(2);take(s,'prior-pass');src.write_text('export default 1;');time.sleep(6);take(s,'during-rest');s.call('status',p.name);s.call('why',p.name);src.write_text('export default 2;');time.sleep(5);take(s,'rest-edit');src.write_text('export default 0;');time.sleep(4);take(s,'rest-return');s.call('status',p.name)
    finally:s.stop()
