import json, os, subprocess as sp, sys, tempfile, time, sqlite3
from pathlib import Path
entry=sys.argv[1]
cmd=['node',entry] if entry.endswith('mjs') else [entry]
for mode in ('venv','uv'):
 with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as work:
   base=Path(work)
   home,root,tmp=[base/x for x in ('home','repo','tmp')]
   for d in (root,home,tmp,home/'runtime'): d.mkdir(mode=0o700,parents=True)
   env={'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),
        'XDG_CONFIG_HOME':str(home/'.config'),'XDG_CACHE_HOME':str(home/'.cache'),
        'XDG_DATA_HOME':str(home/'.local/share'),'XDG_RUNTIME_DIR':str(home/'runtime'),
        'GIT_CONFIG_NOSYSTEM':'1','GIT_NO_REPLACE_OBJECTS':'1','LANG':'C.UTF-8',
        'CLAUDE_PLUGIN_ROOT':str(Path(entry).parents[2 if len(cmd)==2 else 1]),
        'CLAUDE_PLUGIN_DATA':str(home/'plugin-data')}
   def run(*args,check=True):
    p=sp.run(args,cwd=root,env=env,text=True,capture_output=True,timeout=60)
    if check and p.returncode: print(p.stderr); p.check_returncode()
    return p
   def call(*args):
    p=run(*cmd,*args,check=False)
    print(mode,args,p.returncode,(p.stdout+p.stderr).replace(work,'<tmp>')[:1800])
    return p
   def write(path,text):
    f=root/path; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(text)
   def stores(step):
    with sqlite3.connect('file:'+str(root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:
     for sql in ['select path,closure_paths,complete,method from test_files','select path,substr(key,1,16),revision,pending from test_file_keys','select test_path,kind,full_name,outcome,substr(key,1,16),revision from results join checks on check_id=id order by recorded_at desc limit 4']:
      try: print('STORE',mode,step,db.execute(sql).fetchall())
      except Exception as e: print(e)
    db.close()
   run('git','init','-qb','main')
   write('package.json','{"name":"probe","private":true}')
   write('.gitignore','node_modules/\n.venv/\n.pytest_cache/\n__pycache__/\n')
   cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'},'pytest':[{'name':'small','include':['**/test_*.py'],'python':'.venv'}]}
   if mode=='uv':
    run('uv','venv','--python',sys.executable);run('uv','pip','install','pytest==8.4.2')
   else:
    run('python3','-m','venv','.venv');run('.venv/bin/python','-m','pip','install','pytest==8.4.2')
   site=next((root/'.venv/lib').glob('python*/site-packages'))
   conf='tests/conftest.py' if mode=='venv' else 'conftest.py'
   plugin= root/'plug.py' if mode=='venv' else site/'plug.py'
   good='import pytest\n@pytest.fixture\ndef number(): return 42\n'
   bad=good.replace('42','100')
   write(conf,"def make(): return ['plug']\npytest_plugins=make()\n");write(plugin,good);write('tests/test_a.py','def test_one(number): assert number==42\n')
   if mode=='uv': write('tests/conftest.py','# Child replaces parent in sys.modules\n')
   write('squeal.config.json',json.dumps(cfg));run('git','add','.');run('git','-c','user.name=Probe','-c','user.email=probe@example.invalid','commit','-qm','fixture')
   try:
    call('--version');call('start');call('run','--all','--wait','27000');call('status','--notes');stores('first')
    for step,where,src in [('edit',plugin,bad),('restore',plugin,good),('remove',plugin,None),('appear',plugin,good),('shadow',root/'plug.py',bad),('raise',conf,"def make(): raise ValueError('bad-plugin')\npytest_plugins=make()\n")]:
     print('STEP',mode,step)
     if src is None: where.unlink()
     else: write(where,src)
     time.sleep(1.4);call('status','--wait','12000','tests/test_a.py');call('run','--all','--wait','12000');stores(step)
     if step in ('edit','raise'): call('status','--notes')
   finally: call('stop')
