import resource,statistics,json, os, sys, shutil, tempfile, time, subprocess as sp, traceback, sqlite3
from pathlib import Path
side=sys.argv[1]; base=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR'])).resolve()
project=Path(sys.argv[2]).resolve(); plugin=project/'plugins/claude-code'; stable=side=='stable'
cmd=['node',str(plugin/'dist/cli/squeal.mjs')] if stable else [str(project/'rust/target/debug/squeal')]
fail=[]
def log(*xs): print('OBS',side,tag,*(str(x).replace(str(base),'FIX').replace(str(project),'SRC') for x in xs),flush=True)
def call(*a, hook=False):
    start=time.monotonic()
    entry=(['node',str(plugin/'dist/session-start.mjs')] if stable else cmd+['hook','claude-code','session-start']) if hook else cmd
    data=json.dumps(dict(session_id='probe',source='startup',cwd=str(root),hook_event_name='SessionStart')) if hook else ''
    p=sp.run(entry+list(a),cwd=root,env=env,capture_output=True,text=True,timeout=22,input=data)
    log(a,p.returncode,round(time.monotonic()-start,3),(p.stdout+p.stderr).strip().replace('\n',' ')[:2100]); return p

def write(f,s):
    p=root/f;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
def runs():return events.read_text().splitlines() if events.exists() else []
def row():
    db=sqlite3.connect('file:'+str(root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True)
    def val(sql):return db.execute(sql).fetchall()
    m=val("select key,value from meta where key like 'awaiting-install.%' or key like 'install-command.%'")
    c=val('select end_state from checkpoints');res=val('select outcome,count(*) from results group by outcome');k=val('select count(*) from test_file_keys')
    db.close();log('META',m,'CHECK',c,'RESULT',res,'KEYS',k,'RUNS',runs());return c,res,k[0][0]
def do():
    cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}
    pkg={'name':'demo','private':True,'dependencies':{'example':'^2'}}
    def node(comment=''):
        write('a.test.cjs',"require('node:test')('probe',()=>{require('fs').appendFileSync('../events','run\\n');"+("require('example');" if tag not in ('pnp','bun','partial','pnpm','workspace','members','literals','no-deps') else '')+"});\n"+comment)
    def installed():
        write('node_modules/example/index.js','module.exports=2;');write('node_modules/.package-lock.json','{}')
    if tag in ('vitest','jest','pytest'):
        if tag=='pytest':
            cfg['pytest']=[dict(name='py',include=['test_*.py'],python='.venv/bin/python')]
            write('.venv/bin/python',"#!/bin/sh\necho python >> ../events\nexit 1\n");(root/'.venv/bin/python').chmod(0o755);write('test_sample.py','def test_example(): pass\n')
        else:
            if tag=='jest':cfg['jest']=[dict(name='app',config='jest.config.js')]
            pkg['devDependencies']={tag:'*'}
            write(tag+'.config.js',"require('fs').appendFileSync('../events','config\\n');module.exports={};")
            write('a.test.js',"throw Error('must not run');")
    else:
        cfg['nodeTest']=[{'name':'unit','include':['*.test.cjs']}];node()
    if tag in ('ancestor','manual','workspace','undeclared'):
        write('../node_modules/example/index.js',"require('fs').appendFileSync('../events','ancestor 1\\n');module.exports=1;");write('../node_modules/.package-lock.json','{}')
    if tag in ('no-deps','undeclared'):pkg.pop('dependencies')
    if tag in ('manual','manual-install'):cfg['checks']=[dict(name='suite',runner='nodeTest',at='manual')]
    if tag in ('workspace','partial'):
        pkg.pop('dependencies');pkg['workspaces']={'packages':['pkgs/*']}
        for p in ['a','b']:write('pkgs/'+p+'/package.json','{"devDependencies":{"example":"2"}}')
        if tag=='partial':write('pkgs/a/node_modules/.package-lock.json','{}');write('pnpm-lock.yaml','')
    if tag in ('members','literals'):
        pkg.pop('dependencies');pkg['workspaces']=['pkgs/*' if tag=='members' else 'pkgs/!{a,b}[x]*']
        for p in (['a','b'] if tag=='members' else ['!{a,b}[x]y']):
            write('pkgs/'+p+'/package.json','{"devDependencies":{"example":"2"}}')
            write('pkgs/'+p+'/node_modules/.package-lock.json','{}')
    if tag=='eager':
        pools=home/'.config/squeal/pools.json';pools.parent.mkdir(parents=True,exist_ok=True)
        pools.write_text(json.dumps({'repositories':{str(root):dict(target='fake',start='eager',runners='all',lanes='all',planning='remote',environmentMode='remote-key',coverage='remote',whenLost='not-run',diskCheck=dict(enabled=False))}}))
        ssh=home/'ssh';ssh.write_text('#!/bin/sh\necho connected >> "$HOME/contact"\nexit 255\n');ssh.chmod(0o755);env['PATH']=str(home)+':'+env['PATH']
    if tag=='pnpm':write('node_modules/.pnpm/lock.yaml',"lockfileVersion: '9.0'\n")
    if tag in ('pnp','loader'):
        write('.pnp.cjs','');write('yarn.lock','')
        if tag=='pnp':write('.yarn/install-state.gz','')
    if tag=='bun':write('bun.lock','');(root/'node_modules').mkdir()
    if tag in ('removed','empty','control'):installed()
    if tag=='linked':
        installed();(root/'node_modules').rename(folder/'linked');(root/'node_modules').symlink_to(folder/'linked',target_is_directory=True)
    if tag=='catchup':cfg['baseline']['onStart']='lookup-then-run-missing'
    write('package.json',json.dumps(pkg));write('squeal.config.json',json.dumps(cfg));write('.gitignore','node_modules\n.venv\n')
    for args in [['init','-qb','main'],['add','.'],['-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','demo']]:sp.run(['git',*args],cwd=root,env=env,check=True)
    assert call('start').returncode==0
    time.sleep(1)
    if tag in ('empty','removed'):
        assert call('run','--all','--wait','9000').returncode==0
        src=root/('node_modules/example' if tag=='empty' else 'node_modules');src.rename(folder/'gone');node('// edit');time.sleep(2)
    if tag in ('ancestor','partial','missing','manual','vitest','control'):
        h=call(hook=True);log('HOOK', 'No dependencies are installed' in h.stdout)
    if tag=='manual-install':
        import threading
        timer=threading.Timer(1.0, installed); timer.start()
        q=call('run','suite','--wait','9000');timer.join();row()
        if side=='fix':assert q.returncode==0 and runs()==['run']
        if stable:assert (q.returncode==3 and not runs()) or (q.returncode==0 and runs()==['run'])
        return
    if tag=='eager':log('EAGER connection before run:',(home/'contact').exists())
    q=call('run','suite' if tag=='manual' else '--all','--wait','6000');time.sleep(.4);s=call('status','--full');c,res,n=row()
    if tag in ('empty','removed'):
        (folder/'gone').rename(src);time.sleep(4);call('status','--full');row()
        if side=='fix':assert 'no dependencies are installed in this worktree' in s.stdout and 'a runner call failed' not in s.stdout
        if side=='fix':assert q.returncode==3 and runs()==['run','run'] and not any(x=='fail' for x,_ in res)
    elif tag in ('no-deps','undeclared','linked','pnp','bun','pnpm','members','literals','control'):
        assert q.returncode==0 and 'run' in runs()
        if tag=='linked':
            target=folder/'linked';pkg=target/'example';gone=folder/'away';mark=(target/'.package-lock.json').stat();link=(root/'node_modules').lstat()
            pkg.rename(gone);time.sleep(35)
            log('After 35s at rest; same link and lock:',(root/'node_modules').lstat()==link,(target/'.package-lock.json').stat()==mark);row();call('status','--full');row()
            gone.rename(pkg);time.sleep(3);call('status','--full');row()
        if tag=='control':
            def timeit(f):
                start=time.monotonic(); b=resource.getrusage(resource.RUSAGE_CHILDREN); v=f(); u=resource.getrusage(resource.RUSAGE_CHILDREN)
                assert v.returncode==0
                return (round((time.monotonic()-start)*1000,1),round((u.ru_utime+u.ru_stime-b.ru_utime-b.ru_stime)*1000,1))
            edits=[];hooks=[]
            for i in range(9):
                node('// '+str(i));edits.append(timeit(lambda:call('status','--wait','6000','a.test.cjs')))
                hooks.append(timeit(lambda:call(hook=True)))
            for name,times in [('edit',edits),('hook',hooks)]:
                log('COST',name,'median wall and client CPU in ms:',*[statistics.median(c) for c in zip(*times)],'samples',times)
            row()
    else:
        if tag=='catchup':
            assert side=='base' or not runs()
            installed();time.sleep(5);call('status','--full');row()
            if side=='fix':assert runs()==['run']
        if side!='base':
            assert q.returncode==3 and n==0 and not res and (not runs() or tag=='catchup')
            if tag!='manual':assert c==[('abandoned',)]
            else:assert 'deadline passed' in q.stdout and '`npm install` installs them' in q.stdout
            assert 'no dependencies are installed' in s.stdout
            if tag in ('ancestor','partial','missing','manual','vitest'):assert 'No dependencies are installed' in h.stdout
        elif tag in ('ancestor','manual'):assert 'ancestor 1' in runs()
try:
    for tag in sys.argv[3:]:
        folder=base/tag;root=folder/'r';home=folder/'h';tmp=folder/'t';events=folder/'events'
        for path in (root,home,tmp,home/'runtime'):path.mkdir(mode=0o700,parents=True)
        env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),'XDG_DATA_HOME':str(home/'.local/share'),'XDG_RUNTIME_DIR':str(home/'runtime'),'GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','LANG':'C.UTF-8','CLAUDE_PLUGIN_ROOT':str(plugin),'CLAUDE_PLUGIN_DATA':str(home/'plugin-data'),'SQUEAL_RUNNER_HOST':str(plugin/'dist/cli/squeal.mjs')}
        try:do()
        except Exception:traceback.print_exc();fail.append(tag)
        finally:call('stop')
finally:shutil.rmtree(base)
print('FAILED',side,fail);assert not fail
