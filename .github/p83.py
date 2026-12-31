import os,subprocess as sp,sys,time,json,shutil,traceback,statistics,sqlite3,re
from pathlib import Path as P
sleep=time.sleep; now=time.monotonic
src=P.cwd();bin=src/'rust/target/debug/squeal';side=sys.argv[1];t=P(os.environ['TMPDIR']);tmp=t/side;tmp.mkdir(mode=0o700)
print('PIN',side,sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),sp.check_output([bin,'--version'],text=True).strip())
errs=[]
def stats(times):
 return ' '.join(str(round(x,2)) for x in (statistics.median(times),sorted(times)[int(len(times)*.95-.001)],max(times)))
def check(kind):
 tag=side+' '+str(size); h=tmp/str(size);h.mkdir(mode=0o700);r=h/'r';r.mkdir();env=dict(PATH=str(t/'py/bin')+':'+os.environ['PATH'],HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1',PYTHONDONTWRITEBYTECODE='1');m=r/'node_modules';m.mkdir();py=kind=='pytest';conf={'coverage':{'enabled':False},'complexity':{'enabled':False}};extra={};lib='mathlib.py' if py else 'lib.js';orphan='unused.py' if py else 'unused.js';body='export const x=1;';package={'type':'module'}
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
 for f,d in {'.gitignore':'node_modules/\n__pycache__/\n.pytest_cache/','package.json':json.dumps(package),'squeal.config.json':json.dumps(conf),name:test,lib:body,orphan:body,**extra}.items():put(f,d)
 for n in range(1,size):put(f'z{n:03}.test.mjs',"import {it} from 'vitest';it('z',()=>{});")
 for cmd in ('init -qb main','config user.name Test','config user.email test@example.org','add .','commit -qm initial'):sp.run(['git',*cmd.split()],env=env,cwd=r,check=True)
 def run(cmd,data=''):
    start=now();a=sp.run([bin,*cmd.split()],env=env,cwd=r,text=True,input=data,capture_output=True,timeout=95);return a.returncode,a.stdout+a.stderr,round(1000*(now()-start),2)
 def hook(harness,s='tool',path=lib,quiet=False):
    cc=harness=='claude-code';cmd,event=('session-start','SessionStart') if s=='start' else (('post-tool-batch','PostToolBatch') if cc else ('post-tool-use','PostToolUse'));obj=dict(cwd=str(r),session_id='test-'+harness,hook_event_name=event);payload=dict(tool_name='Read' if quiet else 'Edit',tool_input={'file_path':str(r/path)})
    if s=='start':obj.update(source='startup')
    elif cc:obj.update(tool_calls=[payload])
    else:obj.update(payload)
    return run('hook '+harness+' '+cmd,json.dumps(obj))
 def settle(phase,want=0):
    c,o,d=run('status --wait 12000 '+name);print('WAIT',tag,phase,c,d,o[:150 if c==want else 650].replace('\n','|'));return c==want
 def lists():
    with sqlite3.connect('file:'+str(r/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:
        print('LIST',tag,db.execute('select w.files from worktree_environment_hashes e left join environment_walks w on w.project=e.project and w.environment=e.hash').fetchall().__str__()[:510]);return db.execute('select count(*) from runs').fetchone()[0]
 hs=['claude-code','codex'];tim={k:[] for k in hs}
 def cycle(phase,path,want=0):
    sleep(.4);ok=settle(phase,want);sleep(.3)
    for k in hs:
        out='';codes=[]
        for i in range(3):
            c,o,d=hook(k,path=path);out+=o;codes.append(c);tim[k].append(d)
        print('HINT',tag,phase,k,ok,codes,out.count('No result for '),out.count('PASS -> FAIL'),out.count('FAIL -> PASS'),out[:710].replace('\n','|'))
 try:
    c,o,d=run('warmup');print('WARM',tag,c,d,o[:510].replace('\n','|'))
    if c!=0:return
    for k in hs:
        c,o,d=hook(k,'start');print('START',tag,k,c,o[:165]);hook(k)
    settle('start');before=lists();log=t/'q83';lines=lambda:log.read_text().splitlines() if log.exists() else []
    def calls(ph,k,path,n,quiet=False):
        data=[];ms=[];out=[]
        for i in range(n):
            prev=len(lines());c,o,d=hook(k,path=path,quiet=quiet);data.append(','.join(lines()[prev:]));ms.append(d)
            if c or o:out.append((c,o[:188]))
        print('PROOF',tag,ph,k,n,stats(ms),dict((v,data.count(v)) for v in set(data)),len(out),str(out[:1]))
    def edit(f,count):
        put(f,(r/f).read_text()+'// change '+str(count));sleep(.3);settle(f);sleep(.3)
    for k in hs:calls('before',k,name,6)
    f='vitest.config.mjs';edit(f,1);sleep(1.0);print('READY',tag,run('status')[1][:330].replace('\n','|'));before=lists()
    for k in hs:
        calls('first',k,f,1);calls('edit',k,name,16);calls('read',k,name,10,True)
    print('RUNS',tag,before,lists())
    for j in range(3):
        edit(name,j)
        for k in hs:calls('after'+str(j),k,name,3)
 finally:print('END',tag,run('stop')[0])
for size in [1,128]:
 try:check('vitest')
 except Exception:errs.append(size);traceback.print_exc()
print('ERRORS',side,errs)
