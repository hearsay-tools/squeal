"""Interleave real edits and install changes with observed SSH requests."""
from full import *

def quiet(f,min_revision=0,limit=240):
    end=time.monotonic()+limit
    while time.monotonic()<end:
        status,files,raw=f.snapshot(wait=True)
        if status.get('selection',{}).get('complete') and status.get('revision',-1)>=min_revision and len(files)==f.count and all(x['state']=='current' for x in files.values()):return status,files
        time.sleep(.2)
    raise RuntimeError(json.dumps(dict(reason='not quiet',status=status,files=files))[:5000])
def boundary(f,phase,mutate):
    old,_=quiet(f);arm(f,phase,'hold');f.edit(False,phase);hooks=[f.hook()];hit=await_hit(f);during=f.snapshot();f.edit(True,phase+'-moved');mutate();(f.wire/'release').touch()
    if phase=='save':
        invalidated=f.snapshot(wait=True)
        emit(type='lock-moved-view',tag=f.tag,status=invalidated,stored=f.db_rows())
        # A changed lock is not an installed environment. Make both installations
        # consistent before asking for current verdicts after this mutation.
        modules=f.root/'node_modules'
        if modules.is_symlink():modules.unlink()
        install=run(['npm','ci','--ignore-scripts','--no-audit','--no-fund'],f.root,f.env,timeout=120)
        emit(type='local-install-repair',tag=f.tag,command=install);assert install['code']==0,install
        f.cli('stop','--until-start',timeout=60);assert f.cli('start')['code']==0
        hooks.append(f.hook('session-start'))
    hooks.append(f.hook());status,files=quiet(f,old['revision']+1);hooks.extend([f.hook(),f.hook('stop'),f.hook()]);f.compare(phase+'-changed-inputs',status,files,hooks)
    emit(type='mutation-window',tag=f.tag,phase=phase,hit=hit,during=during,after=status,hooks=hooks)

def mutations(lab,tag):
    f=Mixed(lab,tag,'mutations',True,count=2)
    try:
        assert f.cli('start')['code']==0;f.hook('session-start');status,files=f.settle('pass',240);f.compare('baseline',status,files,[f.hook()])
        def listing_change():f.put('jest.config.cjs',(f.root/'jest.config.cjs').read_text()+'// changed beside Vitest listing\n')
        boundary(f,'listing',listing_change)
        boundary(f,'run',lambda:None)
        def save_change():
            f.put('vitest.config.mjs',(f.root/'vitest.config.mjs').read_text()+'// changed before save\n')
            lock=json.loads((f.root/'package-lock.json').read_text());lock['reviewNonce']=str(uuid.uuid4());f.put('package-lock.json',json.dumps(lock))
        boundary(f,'save',save_change)
        emit(type='executed-mutations',tag=tag,cells=4,file_comparisons=32,expected=32)
    finally:f.finish()

def shared(lab,tag):
    a=Mixed(lab,tag,'shared-a',True,count=2);b=Mixed(lab,tag,'shared-b',True,count=2)
    shutil.rmtree(b.root);a.git('worktree','add','-qb','peer',str(b.root))
    if not (b.root/'node_modules').exists():(b.root/'node_modules').symlink_to(W/'tools/node_modules',target_is_directory=True)
    b.put('identity.txt',str(uuid.uuid4()));b.git('add','identity.txt');b.git('commit','-qm','peer identity')
    b.cache=a.cache;poolfile=b.home/'.config/squeal/pools.json';pool=json.loads(poolfile.read_text());pool['pools']['sshfixture']['providerConfig']['cache']=b.cache;poolfile.write_text(json.dumps(pool))
    # One shared daemon reads one user's global pool file; both roots belong there.
    pool['repositories'][str(a.root)]={'stack':['sshfixture'],'start':'eager','whenFull':'not-run'}
    pool['pools']['sshfixture']['maxLeases']=2
    (a.home/'.config/squeal/pools.json').write_text(json.dumps(pool))
    for key in ['HOME','XDG_CONFIG_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_DATA_HOME']:b.env[key]=a.env[key]
    try:
        def one(f):
            assert f.cli('start')['code']==0;f.hook('session-start');f.cli('run','--all','--force');status,files=f.settle('pass',240);assert status.get('remote'),status;f.compare('shared-baseline',status,files,[f.hook()])
            for step in range(4):
                good=bool(step%2);f.edit(good,'shared'+str(step));hooks=[f.hook()];status,files=f.settle('pass' if good else 'fail',240);f.drain(hooks,good);f.compare('shared-edit'+str(step),status,files,hooks)
            emit(type='executed-shared',tag=tag,side=f.runner,cells=5,file_comparisons=40,expected=40)
        with futures.ThreadPoolExecutor(max_workers=2) as pool:
            done=[pool.submit(one,f) for f in [a,b]]
            for future in done:future.result()
    finally:
        a.finish();b.finish()

def install_change(lab,tag,stages=None):
    f=Mixed(lab,tag,'install',True,count=1)
    # A normal package-version read makes the plain result discriminate the two installations.
    source="import fs from 'node:fs';import{createRequire}from'node:module';import{setTimeout as sleep}from'node:timers/promises';const require=createRequire(import.meta.url);const version=JSON.parse(fs.readFileSync(require.resolve('vitest/package.json'),'utf8')).version;fs.writeFileSync('.started','started');for(let i=0;fs.existsSync('.hold')&&i<200;i++)await sleep(100);export const value=version==='5.0.3'?1:0;\n"
    f.put('source.mjs',source);f.put('.gitignore',(f.root/'.gitignore').read_text()+'.started\n');f.git('add','-A');f.git('commit','-qm','read actual runner package version')
    try:
        assert f.cli('start')['code']==0;f.hook('session-start');status,files=f.settle('pass',240);f.compare('baseline',status,files,[f.hook()]);root=f.remote_root()
        for stage in (stages or ['during-run','save']):
            assert lab.ssh('cd '+shlex.quote(root)+' && rm -f .started && touch .hold')['code']==0
            if stage=='save':arm(f,'save','hold')
            forced=f.cli('run','--all','--force');assert forced['code']==0,forced
            end=time.monotonic()+60
            while time.monotonic()<end:
                if lab.ssh('test -f '+shlex.quote(root+'/.started'))['code']==0:break
                time.sleep(.1)
            else:raise RuntimeError('real test did not reach package read')
            if stage=='save':
                assert lab.ssh('rm -f '+shlex.quote(root+'/.hold'))['code']==0
                hit=await_hit(f)
            else:hit={'started_at_us':time.time_ns()//1000}
            before=f.snapshot();changed_at=time.time_ns()//1000
            code="import json,pathlib;p=pathlib.Path('node_modules/vitest/package.json');v=json.loads(p.read_text());v['version']='5.0.3-review';p.write_text(json.dumps(v));p=pathlib.Path('node_modules/.package-lock.json');v=json.loads(p.read_text());v['packages']['node_modules/vitest']['version']='5.0.3-review';p.write_text(json.dumps(v))"
            change=lab.ssh('cd '+shlex.quote(root)+' && python3 -c '+shlex.quote(code));assert change['code']==0,change
            assert lab.ssh('rm -f '+shlex.quote(root+'/.hold'))['code']==0
            (f.wire/'release').touch();hooks=[f.hook()];status,files=quiet(f);hooks.extend([f.hook(),f.hook('stop'),f.hook()])
            emit(type='install-window',tag=tag,stage=stage,changed_at_us=changed_at,hit=hit,before=before,after=status,hooks=hooks)
            f.compare('install-'+stage,status,files,hooks)
            # Repair using the declared, unchanged install. This also checks reconnection.
            repair=lab.ssh('cd '+shlex.quote(root)+' && npm ci --ignore-scripts --no-audit --no-fund');assert repair['code']==0,repair
            f.cli('retry','v/t0.test.mjs','--reason','environment');f.cli('run','--all','--force');status,files=f.settle('pass',240);f.compare('install-'+stage+'-repaired',status,files,[f.hook()])
        emit(type='executed-install',tag=tag,cells=5,file_comparisons=20,expected=20)
    finally:f.finish()

if __name__=='__main__':
    lab=Lab();errors=[]
    try:
        mode=sys.argv[1]
        for tag in (['base','merge','stable'] if mode=='install' else ['base','merge']):
            try:dict(mutations=mutations,shared=shared,install=install_change)[mode](lab,tag)
            except Exception as e:errors.append(repr(e));emit(type='cell_error',tag=tag,error=repr(e),trace=traceback.format_exc())
        assert not errors,errors
    finally:lab.close()
