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
        W(n+suffix, pre+"\ntest('assertion',()=>{fs.appendFileSync("+json.dumps(str(h/'runs'/n))+",'x');"+walk+init+"if(!("+expr+"))throw Error('wrong-"+n+"');});\n")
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
        if len(end)<40: print('OBS',db.execute("select value from meta where key like 'observed.%'").fetchall())
    print('STATES',len(rows),[(p,o,v) for p,k,o,v in rows if len(end)<40 or o!='pass' or v!='current'][:18]);print('ROWS',[(n,delta[n],keys.get(n,'?')) for n in end]);self.states={p.split('.')[0]:o for p,k,o,v in rows if v=='current'};return keys,delta,rc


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

def facts(k,linked):
 a={'only-list':"!fs.readdirSync('.git').includes('packed-refs')",'listed':(STAT,"!fs.readdirSync('.git').includes('packed-refs')"),'packed':(STAT,"!fs.existsSync('.git/packed-refs')"),'logs':(STAT,"!fs.readFileSync('.git/logs/HEAD','utf8').includes('second')"),'index':(STAT,"fs.readFileSync('.git/index').readUInt32BE(4)===2"),'direct':"fs.readFileSync('.git/index').readUInt32BE(4)===2",'control':'true'}
 if linked:
    a={'listed':(COMMON,"!fs.readdirSync(common).includes('packed-refs')"),'packed':(COMMON,"!fs.existsSync(path.join(common,'packed-refs'))"),'logs':(COMMON,"!fs.readFileSync(path.join(dir,'logs/HEAD'),'utf8').includes('second')"),'index':(COMMON,"fs.readFileSync(path.join(dir,'index')).readUInt32BE(4)===2"),'file':(WALK,"!!head"),'control':'true'}
 s=Suite(a)
 if linked:s.tree('side')
 s.start(k)
 try:
    check(s,'initial');s.git('commit','--allow-empty','-qm','second');s.git('config','test.allowed','no');s.git('update-index','--index-version=4');check(s,'commit-config-index');s.git('pack-refs','--all');print('PACKED',(s.main/'.git/packed-refs').exists());check(s,'packed');s.stop();s.start(k);check(s,'restart-'+s.r.name,True)
 finally:s.stop()

def accepted(k,table=False):
 s=Suite(TRIO if not table else {**TRIO,'table':(STAT,"!fs.existsSync('.git/reftable/tables.list')")},table);g=s.git;s.start(k)
 try:
    check(s,'new');g('commit','--allow-empty','-qm','second');check(s,'commit');g('commit','--amend','--allow-empty','-qm','amended');check(s,'amend');g('switch','-qc','other');check(s,'same-tip');g('switch','-q','--detach');check(s,'detached');g('switch','-q','other');g('branch','-m','renamed');check(s,'renamed');g('pack-refs','--all');check(s,'packed',True);g('config','test.allowed','no');check(s,'config',table)
    if table:return
    g('switch','-q','main');(s.r/'a/b/kept').write_text('main change\n');g('commit','-qam','left');g('switch','-q','renamed');(s.r/'a/b/kept').write_text('right change\n');g('commit','-qam','right');r=sp.run(['git','rebase','main'],cwd=s.r,env=s.env);print('REBASE',r.returncode);assert r.returncode==1;check(s,'rebasing',True);g('rebase','--abort');check(s,'aborted');
 finally:s.stop()

def extra(k):
 inc="execFileSync('git',['config','--get','extra.allowed'],{encoding:'utf8'}).trim()==='yes'"
 s=Suite({**TRIO,'include':(STAT+READ+"read('config');",inc),'nested':(STAT+READ+"read('config');","read('local.ini').includes('yes')"),'worktree':(STAT+READ+"read('config');","!fs.existsSync('.git/config.worktree')"),'wt-text':(STAT+READ+"read('config');","!read('config.worktree').includes('no')")});g=s.git
 g('config','include.path','local.ini');g('config','-f','.git/local.ini','extra.allowed','yes');s.start(k)
 try:
    check(s,'include-start');g('config','-f','.git/local.ini','extra.allowed','no');s.stop();s.start(k);check(s,'include-moved',True);g('config','extensions.worktreeConfig','true');g('config','--worktree','extra.allowed','yes');check(s,'worktree');g('config','--worktree','extra.allowed','no');check(s,'worktree-change',True)
 finally:s.stop()

def both(k):
 s=Suite({'main-kind':(WALK,"fs.statSync('.git').isDirectory()"),'specific':(WALK,"!fs.statSync('.git').isFile()||fs.readFileSync('.git','utf8').trim().endsWith('/one')"),'branch':(WALK,"head==='ref: refs/heads/main'")});s.start(k)
 try:
    before=check(s,'main')[0];s.tree('one');s.start(k);first=check(s,'one')[0];s.tree('two');s.start(k);second=check(s,'two')[0];s.git('checkout','-q','--ignore-other-worktrees','one');other=check(s,'same-branch',True)[0];print('SAME-KEY',[(n,first[n]==other[n]) for n in first])
 finally:
    for r in (s.h/'two',s.h/'one',s.main):
        if r.exists():s.r=r;s.stop()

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


def paused(k):
 s=Suite(TRIO);g=s.git;g('commit','--allow-empty','-qm','before');s.start(k)
 try:
    check(s,'initial');r=sp.run(['git','rebase','--exec','false','HEAD~1'],cwd=s.r,env=s.env);print('REBASE',r.returncode,(s.r/'.git/rebase-merge').is_dir());check(s,'rebase-exec',True);g('rebase','--abort');check(s,'returned')
 finally:s.stop()
errors=[]
for fn,args in {'controls':[(machine,(k,'remote-key')) for k in ['base','stable']], 'settings':[(machine,(k,'rotate')) for k in ['head','base','stable']], 'issued':[(machine,(k,v)) for v in ['issue-linked','issue-main'] for k in ['head','base']], 'rebase':[(paused,('head',))]}[mode]:
 try:print('BEGIN',fn.__name__,args);fn(*args)
 except Exception as e:traceback.print_exc();errors.append(str(e))
if errors:raise Exception(errors)
