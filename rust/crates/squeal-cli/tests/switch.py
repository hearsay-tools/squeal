import hashlib,json,os,pathlib,subprocess as sp,tempfile,platform,time,shutil,threading
from pathlib import Path
repo=Path.cwd()
version='0.2.0-beta.255'
key='darwin-arm64' if platform.system()=='Darwin' else 'linux-x64'
with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as d:
    h=Path(d).resolve()
    asset='squeal-'+key
    sp.run(['gh','release','download','squeal--v'+version,'-p',asset+'.*','-D',h],check=True)
    sha=hashlib.sha256((h/(asset+'.tar.gz')).read_bytes()).hexdigest()
    print('sha',sha)
    if key=='linux-x64': assert sha=='dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce'
    assert json.loads((h/(asset+'.sha256.json')).read_text())['commit']=='cd67d09146002c60db4092edb2645aa9b73f8d60'
    tag='squeal--v0.1.812'
    sp.run(['git','fetch','--depth=1','origin','tag',tag],check=True)
    assert sp.check_output(['git','rev-parse',tag+'^{commit}'],text=True).strip()=='ace84ed8f3eb094a23aca0bf28fb20aa36366dfe'
    plug=h/'.claude/plugins/cache/hearsay/squeal/0.1.812'
    plug.mkdir(parents=True)
    sp.run(['tar','-x','-C',plug],input=sp.check_output(['git','archive',tag+':plugins/claude-code']),check=True)
    (h/'.claude/plugins/installed_plugins.json').write_text(json.dumps({'plugins':{'squeal@hearsay':[dict(scope='user',version='0.1.812',installPath=str(plug))]}}))
    bin=h/'bin/squeal'; bin.parent.mkdir(); shutil.copy(plug/'bin/squeal-launcher',bin)
    env=dict(PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h),SQUEAL_BIN_DIR=str(bin.parent),SQUEAL_RELEASE_SOURCE=str(h),GIT_NO_REPLACE_OBJECTS='1')
    roots=[h/f'w{i}' for i in range(6)]
    r=roots[0]; r.mkdir()
    def run(*cmd,cwd=r,check=True,**kw):
        p=sp.run(cmd,cwd=cwd,env=env,capture_output=True,text=True,timeout=90,**kw)
        if p.returncode and check: raise AssertionError((cmd,p.returncode,p.stdout,p.stderr))
        return p
    run('git','init','-q')
    (r/'squeal.config.json').write_text('{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}')
    (r/'a.test.mjs').write_text("import test from 'node:test';test('a',()=>{});")
    run('git','add','.')
    run('git','-c','user.name=Test','-c','user.email=test@example.org','commit','-qm','init')
    for w in roots[1:]:run('git','worktree','add','-qd',w)
    for w in roots:(w/'node_modules').mkdir()
    install=['sh',repo/'install.sh','--version',version,'--yes','--claude']
    def hook(w):
        return run(plug/'hooks/run','node',plug/'dist/session-start.mjs',cwd=w,input=json.dumps({'session'+'_id':'busy'+w.name,'cwd':str(w),'hook_event_name':'SessionStart','source':'startup'}),check=False)
    def smoke():
        print('version',run(bin,'--version').stdout)
        for w in roots:
            p=hook(w); print('hook',w.name,p.returncode,p.stdout[:110],p.stderr[:120]); assert not p.returncode
        time.sleep(2)
        for w in roots:
            daemon=json.loads(run(bin,'status','--json',cwd=w).stdout)['daemon']; print('daemon',w.name,daemon); assert daemon['state']=='alive'
    def busy(cmd):
        results=[]
        done=threading.Event()
        def loop(w):
            while not done.is_set():
                start=time.monotonic(); results.append(hook(w)); done.wait(max(0,.2-(time.monotonic()-start)))
        threads=[threading.Thread(target=loop,args=(w,)) for w in roots]
        for t in threads:t.start()
        time.sleep(.25)
        try:p=run(*cmd,check=False)
        finally:
            done.set()
            for t in threads:t.join()
        errors=[x.stderr for x in results if x.returncode]
        print('switch',p.returncode,len(results),'hooks',len(errors),'errors',errors[:1],p.stdout[-500:],p.stderr[-500:]);return p.returncode==0 and not errors
    kind=os.environ['OLD']
    candidate=Path(os.environ['TMPDIR'])/'candidate'
    ver='0.2.0-beta.999'
    new=['sh',repo/'install.sh','--version',ver,'--yes','--claude','--release-source',candidate]
    rollback=['sh',repo/'install.sh','--rollback','--yes']
    rust=[candidate.parent/'squeal','update','--version',ver,'--source',candidate,'--yes']
    if kind=='native': print(run(*new).stdout)
    if kind=='beta': print(run(*install).stdout)
    smoke()
    if kind=='kill':
        js=h/'kill.cjs'
        js.write_text('''const fs=require('fs'); const rename=fs.renameSync; let step=-1;
fs.renameSync=(a,b)=>{ const x=rename(a,b); if(step<0 && b.endsWith('/pending.json')) step=0;
if(step>=0 && step++===Number(process.env.AT)) { console.error('stage',b); process.kill(process.pid,'SIGKILL') } return x; }''')
        for n in range(20):
            env.update(NODE_OPTIONS='--require='+str(js),AT=str(n%10))
            p=run(*new,check=False); print('killed',n,p.returncode,p.stderr[-200:]); assert p.returncode in [-9,137]
            del env['NODE_OPTIONS'];del env['AT']
            print('active',run(bin,'--version').stdout)
            q=hook(r);print('after kill',q.returncode,q.stdout[:100],q.stderr[:200]);assert q.returncode==0
            time.sleep(2)
            owner=json.loads(run(bin,'status','--json').stdout)['daemon'];print('owner',owner);assert owner['state']=='alive'
            run(*new);run(*rollback)
        print('20 kills OK')
        js.write_text('''const fs=require('fs'), rename=fs.renameSync;
fs.renameSync=(a,b)=>{let x=rename(a,b); if(b.endsWith('/native/current')) { fs.writeFileSync(process.env.HOME+'/here','');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,5000) } return x }''')
        first=sp.Popen(new,env={**env,'NODE_OPTIONS':'--require='+str(js)},cwd=r)
        for i in range(300):
            if (h/'here').exists():break
            time.sleep(.05)
        assert (h/'here').exists()
        before=time.monotonic();q=hook(r); print('exact',q.returncode,q.stdout[:100],q.stderr[:100],time.monotonic()-before);assert q.returncode==0
        p=run(*new,check=False);print('second',p.returncode,p.stderr[:200]);assert p.returncode!=0
        assert first.wait(timeout=15)==0;smoke();print('race OK');exit()
    count=0
    for n in range(10):
        cmd=[bin,'update','--version',version,'--source',h,'--yes'] if kind=='native' else rust if kind=='rust' else new
        if not busy(cmd): break
        count+=1
        smoke()
        if n<9:
            run(*(new if kind=='native' else install if kind=='beta' else rollback));smoke()
    print('first try successes',count)
    for w in roots:run(bin,'stop',cwd=w,check=False)
    assert count==10
