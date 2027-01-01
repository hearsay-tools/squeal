import os,sys,subprocess as sp,sqlite3,signal,time,struct,fcntl,json,contextlib
from pathlib import Path
exe=Path(sys.argv[1]).resolve(strict=True)
bundle=Path('plugins/claude-code/dist/cli/squeal.mjs').resolve(strict=True)
base=Path(os.environ['TMPDIR'])
env=dict(PATH=os.environ['PATH'],HOME=str(base/'h'),XDG_RUNTIME_DIR=str(base/'r'),TMPDIR=str(base/'t'),
         SQUEAL_RUNNER_HOST=str(bundle),GIT_CONFIG_NOSYSTEM='1',GIT_NO_REPLACE_OBJECTS='1')
for k in ('HOME','XDG_RUNTIME_DIR','TMPDIR'): Path(env[k]).mkdir(mode=0o700)
def fixture(name):
    p=base/name; p.mkdir(mode=0o700);os.chdir(p)
    def git(*args): sp.run(['git',*args],env=env,check=True)
    git('init','-q');Path('node_modules').mkdir(); Path('package.json').write_text('{"name":"fixture","type":"module","private":true}')
    Path('squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
    Path('a.test.mjs').write_text("import test from 'node:test'; test('proof',()=>{});")
    git('add','a.test.mjs','squeal.config.json','package.json');git('-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','seed')
    return p

def sq(*args,body=''):
    r=sp.run([exe,*args],env=env,input=body,text=True,capture_output=True,timeout=45)
    print(*args, 'rc',r.returncode,r.stdout[:400],r.stderr[:400])
    assert 'it was in use before' not in r.stdout+r.stderr
    r.check_returncode()
    return r.stdout
store=Path('.git/squeal/store.sqlite')
def proof():
    with contextlib.closing(sqlite3.connect(f'file:{store}?mode=ro',uri=True)) as db:
        assert db.execute("SELECT 1 FROM results r JOIN checks c ON c.id=r.check_id WHERE c.test_path='a.test.mjs' AND c.kind='test' AND c.full_name='proof' AND r.outcome='pass'").fetchone()
    print('node:test named pass stored')
root=fixture('smoke')
sq('--version');sq('start');sq('status','--wait','20000','a.test.mjs');proof()
children=[]
for p in Path('/proc').glob('[0-9]*/cmdline'):
    try: args=p.read_bytes().split(b'\0')
    except OSError:continue
    if b'--serve-live-inherited' in args and bytes(root/'.git') in args:children.append(p.parent.name)
print('inherited daemon',children);assert len(children)==1
sq('hook','claude-code','session-start',body=json.dumps({'cwd':str(root),'session_id':'probe','hook_event_name':'SessionStart','source':'startup'}))
sq('run','--fast','--force','--wait');sq('stop');sq('update','--help')
root=fixture('manual')
child=sp.Popen([exe,'--serve-live',root/'.git'],env=env)
time.sleep(0.6);assert child.poll() is None
sq('start');sq('status','--wait','20000','a.test.mjs');proof();sq('stop');assert child.wait(timeout=15)==0
print('plain daemon entry OK')
root=fixture('crash')
sq('start');sq('status','--wait','20000','a.test.mjs');sq('stop');proof()
ident=store.stat().st_ino
shm=Path(str(store)+'-shm');wal=Path(str(store)+'-wal')
# F_GETLK on the WAL writer byte, UNIX_SHM_BASE + WAL_WRITE_LOCK.
def writer():
    try:
        with shm.open('rb') as f:
            record=fcntl.fcntl(f,fcntl.F_GETLK,struct.pack('hhqqi',fcntl.F_RDLCK,0,120,1,0))
            mode,_,_,_,pid=struct.unpack('hhqqi',record)
            if mode==fcntl.F_WRLCK:return pid
    except FileNotFoundError:pass
    return None
for i in range(20):
    for n in range(180): Path(f'f{n}.js').write_text(f'export const data="{i}-{n}";\n')
    child=sp.Popen([exe,'daemon',root],env=env)
    deadline=time.monotonic()+15
    while True:
        assert child.poll() is None,child.returncode
        assert time.monotonic()<deadline,('no write seen',i)
        if writer()!=child.pid:
            time.sleep(0.00015);continue
        child.send_signal(signal.SIGSTOP)
        pid,state=os.waitpid(child.pid,os.WUNTRACED)
        assert os.WIFSTOPPED(state)
        if writer()==child.pid and wal.is_file():break
        child.send_signal(signal.SIGCONT)
    size=wal.stat().st_size
    child.kill(); assert child.wait(timeout=5)==-signal.SIGKILL
    assert store.stat().st_ino==ident
    checked=[]
    for f in store.parent.glob('*.sqlite'):
        with contextlib.closing(sqlite3.connect(f'file:{f}?mode=rw',uri=True)) as db:
            assert db.execute('pragma integrity_check').fetchall()==[('ok',)],f
            assert not db.execute('pragma foreign_key_check').fetchall(),f
            checked.append(f.name)
    assert 'store.sqlite' in checked;proof();print(i+1,'SIGKILL with WAL writer lock, bytes',size,'ok',checked)
sq('start');sq('status','--wait','20000','a.test.mjs');sq('stop');proof();assert store.stat().st_ino==ident
print('20/20 recovery, same main inode')
