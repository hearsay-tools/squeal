import os,subprocess as sp,sys,time,json,shutil,traceback,statistics,sqlite3,re
from pathlib import Path as P
sleep=time.sleep; now=time.monotonic
src=P.cwd();bin=src/'rust/target/debug/squeal';side=sys.argv[1];t=P(os.environ['TMPDIR']);tmp=t/side;tmp.mkdir(mode=0o700)
print('PIN',side,sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),sp.check_output([bin,'--version'],text=True).strip())
errs=[]
def stats(times):
 return ' '.join(str(round(x,2)) for x in (statistics.median(times),sorted(times)[int(len(times)*.95-.001)],max(times)))
def check(kind):
 tag=side+' '+mode; h=tmp/mode;h.mkdir(mode=0o700);r=h/'r';r.mkdir();env=dict(PATH=str(t/'py/bin')+':'+os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',PYTHONDONTWRITEBYTECODE='1');m=r/'node_modules';m.mkdir();py=kind=='pytest';conf={'coverage':{'enabled':False},'complexity':{'enabled':False}};extra={};lib='mathlib.py' if py else 'lib.js';orphan='unused.py' if py else 'unused.js';body='export const x=1;';package={'type':'module'}
 def put(name,data):
    p=h/'write';p.write_text(data+'\n');p.replace(r/name)
 if kind=='vitest':
    for name in ('vitest','@vitest'):(m/name).symlink_to((src/'node_modules'/name).resolve(strict=True))
    extra={'vitest.config.mjs':"import {opts} from './config-part.mjs';export default {test:{cache:false,isolate:false,...opts,setupFiles:['./before.mjs'],globalSetup:['./global.mjs']}};",'config-part.mjs':"export const opts={include:['*.test.mjs']};",'before.mjs':"import './init.mjs';",'init.mjs':'export {};','global.mjs':'export default ()=>{};'};name='a.test.mjs';test="import {it} from 'vitest';import {x} from './lib.js';it('hint',()=>{if(x!==1)throw Error('wrong-value')});"
 elif kind=='node':
    extra={'preload.mjs':"import './init.mjs';",'init.mjs':'export {};'};name='a.spec.mjs';test="import it from 'node:test';import {x} from './lib.js';it('hint',()=>{if(x!==1)throw Error('wrong-value')});";conf['nodeTest']=[{'name':'app','include':['*.spec.mjs'],'argv':['--import','./preload.mjs']}]
 elif kind=='jest':
    (m/'jest').symlink_to((t/'jest/node_modules/jest').resolve(strict=True));conf['jest']=[{'name':'app','config':'jest.config.cjs'}];package={'type':'commonjs'};extra={'jest.config.cjs':"module.exports={...require('./shared.cjs'),setupFiles:['<rootDir>/before.js'],globalSetup:'<rootDir>/global.js'};",'shared.cjs':"module.exports={testEnvironment:'node'};",'global.js':'module.exports=async()=>{};','before.js':'module.exports={};','babel.config.js':'module.exports={};'};name='a.test.js';test="const {x}=require('./lib.js');test('hint',()=>{if(x!==1)throw Error('wrong-value')});";body='exports.x=1;'
 else:
    conf['pytest']=[{'name':'app','include':['test_*.py'],'python':str(t/'py/bin/python')}];extra={'conftest.py':"pytest_plugins=['fixtureplugin']",'fixtureplugin.py':'import pytest'};body='x=1';name='test_hint.py';test='from mathlib import x\ndef test_hint(): assert x==1, "wrong-value"'
 if mode=="gone":
    conf["nodeTest"]=[{"name":"xtra","include":["*.spec.mjs"],"argv":["--import","./preload.mjs"]}];extra["preload.mjs"]="export {};";extra["x.spec.mjs"]="import it from 'node:test';it('green',()=>{});"
 for f,d in {'.gitignore':'node_modules/\n__pycache__/\n.pytest_cache/','package.json':json.dumps(package),'squeal.config.json':json.dumps(conf),name:test,lib:body,orphan:body,**extra}.items():put(f,d)
 for n in range(1,size):put(f'z{n:03}.test.mjs',"import {it} from 'vitest';it('z',()=>{});")
 for cmd in ('init -qb main','config user.name Test','config user.email test@example.org','add .','commit -qm initial'):sp.run(['git',*cmd.split()],env=env,cwd=r,check=True)
 def run(cmd,data=''):
    start=now();a=sp.run([bin,*cmd.split()],env=env,cwd=r,text=True,input=data,capture_output=True,timeout=95);return a.returncode,a.stdout+a.stderr,round(1000*(now()-start),2)
 db=r/'.git/squeal/store.sqlite';cfg='vitest.config.mjs';part='config-part.mjs';sessions=['cc','cx']
 def hook(harness,paths=None,read=False):
    start=paths is None;cc=harness.startswith('cc');cmd,event=('session-start','SessionStart') if start else (('post-tool-batch','PostToolBatch') if cc else ('post-tool-use','PostToolUse'));obj=dict(cwd=str(r),session_id='test-'+harness,hook_event_name=event)
    if start:obj.update(source='startup')
    elif cc:obj.update(tool_calls=[dict(tool_name='Read' if read else 'Edit',tool_input={'file_path':str(r/f)}) for f in paths])
    elif read:obj.update(tool_name='Read',tool_input={'file_path':str(r/paths[0])})
    else:obj.update(tool_name='apply_patch',tool_input={'input':'*** Begin Patch\n'+''.join('*** Update File: '+f+'\n@@\n+// edited\n' for f in paths)+'*** End Patch\n'})
    return run('hook '+('claude-code' if cc else 'codex')+' '+cmd,json.dumps(obj))
 def view(ph):
    with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as d:
        print('LIST',tag,ph,d.execute('select e.project,substr(e.hash,1,7),w.files from worktree_environment_hashes e left join environment_walks w on w.project=e.project and w.environment=e.hash').fetchall())
        print('REV',tag,ph,[(n,tr,[x['path'] for x in json.loads(ch)]) for n,tr,ch in d.execute('select number,trigger,changes from revisions order by number desc limit 3')])
 def ready(ph):
    sleep(.65);c,o,d=run('status --wait 12000 '+name);print('WAIT',tag,ph,c,o[:230].replace('\n','|'));sleep(.5);view(ph)
 def restart(ph):
    for cmd in ['stop','start']:
        c,o,d=run(cmd);print('SERVICE',tag,ph,cmd,c,o[:125].replace('\n','|'))
    ready(ph)
 def change(f):put(f,(r/f).read_text()+'\n// edited\n')
 def ask(ph,paths,ss=sessions,reads=False):
    for k in ss:
        out=[hook(k,paths,read=i%2==int(not reads)) for i in range(3)]
        print('ASK',tag,ph,k,[p[0] for p in out],[p[1].count('No result for ') for p in out],str([(i,p[1][:490]) for i,p in enumerate(out) if p[1]]))
 try:
    c,o,d=run('warmup');print('WARM',tag,c,d,o[:350].replace('\n','|'));assert not c
    for k in sessions:
        c,o,d=hook(k);print('START',tag,k,c,o[:160]);hook(k,[name])
    ready('start')
    if mode=='mixed':
        change(cfg);change(orphan);ready('combined');ask('combined',[cfg,orphan]);ask('after',[name],reads=True)
    if mode in ['leaves','restart','overnight','gone']:
        f='preload.mjs' if mode=='gone' else part
        change(f);ready('covered');ask('covered',[f])
        if mode=='restart':restart('restart');ask('still',[name],reads=True)
        if mode=='gone':
            conf.pop('nodeTest');put('squeal.config.json',json.dumps(conf));restart('drop-project')
        else:
            put(cfg,extra[cfg].replace("import {opts} from './config-part.mjs';",'const opts={include:["*.test.mjs"]};'));ready('removed')
        if mode=='overnight':restart('after-removal')
        ask('left',[name],reads=True);change(f);ready('edited-again');ask('again',[f]);
        if mode=='leaves':
            c,o,d=hook('cc2');print('START',tag,'cc2',c,o[:160]);change(f);ready('fresh');ask('fresh',[f],['cc2',*sessions])
    if mode in ['late','late-restart','invalid']:
        change(cfg);change(orphan);ready('both');
        with sqlite3.connect(db) as d:
            row=d.execute('select w.* from environment_walks w join worktree_environment_hashes e on w.project=e.project and w.environment=e.hash').fetchone();assert row
            if mode=='invalid':d.execute('update environment_walks set files=? where project=? and environment=?',('not-json',*row[:2]))
            else:d.execute('delete from environment_walks where project=? and environment=?',row[:2])
        view('absent');ask('absent',[cfg,orphan]);ask('still-absent',[name],reads=True);view('held')
        if mode=='late-restart':restart('republish')
        else:
            with sqlite3.connect(db) as d:d.execute('insert or replace into environment_walks values (?,?,?,?,?,?)',row)
        view('restored');ask('restored',[name],reads=True);ask('after',[name]);view('end')
 finally:print('END',tag,run('stop')[0])
size=1
for mode in ['leaves','restart','overnight','gone','late','late-restart','invalid','mixed']:
 try:check('vitest')
 except Exception:errs.append(mode);traceback.print_exc()
print('ERRORS',side,errs)
