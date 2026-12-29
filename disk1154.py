import contextlib
"""Independent, seeded recovery review. Product executables are unmodified.
All fixture paths and HOME directories belong to this short-lived CI job.
"""
import concurrent.futures as cf
import hashlib
import json
import os
from pathlib import Path
import random
import resource
import shutil
import signal
import sqlite3
import subprocess as sp
import sys
import tempfile
import time

HERE = Path.cwd()
BINS = Path('/tmp/review1124-bins')
OUT = Path('/tmp/review1124-out')
SQL = (HERE / 'test/contracts/store/schema.sql').read_text()
SECTIONS = {name: SQL.split('-- database: ' + name + '\n')[1].split('-- database: ')[0]
            for name in ['store.sqlite', 'code.sqlite', 'lint.sqlite']}
COMMANDS = {'head': [str(BINS / 'head')], 'base': [str(BINS / 'base')],
            'stable': [shutil.which('node'), str(HERE/'stable/plugins/claude-code/dist/cli/squeal.mjs')]}

def emit(**row):
    print(json.dumps(row, separators=(',', ':'), sort_keys=True), flush=True)

def command(args, cwd, env=None, timeout=12, stdin=None):
    t = time.monotonic()
    try:
        r = sp.run(args, cwd=cwd, env=env, input=stdin, text=True,
                   stdout=sp.PIPE, stderr=sp.PIPE, timeout=timeout)
        return {'rc': r.returncode, 'ms': round((time.monotonic()-t)*1000, 3),
                'out': r.stdout[-1600:], 'err': r.stderr[-1600:]}
    except sp.TimeoutExpired as e:
        return {'rc': 'timeout', 'ms': round((time.monotonic()-t)*1000, 3),
                'out': str(e.stdout)[-800:], 'err': str(e.stderr)[-800:]}

class Fixture:
    def __init__(self, path=None):
        self.home = Path(tempfile.mkdtemp(prefix='r1124-', dir=path))
        self.root = self.home / 'r'
        self.root.mkdir()
        self.env = {'PATH': os.environ['PATH'], 'HOME': str(self.home),
                    'TMPDIR': str(self.home), 'XDG_RUNTIME_DIR': str(self.home),
                    'XDG_CONFIG_HOME': str(self.home / 'config'),
                    'GIT_NO_REPLACE_OBJECTS': '1'}
        sp.run(['git', 'init', '-q', str(self.root)], check=True)
        (self.root / 'squeal.config.json').write_text('{}')
        self.store = self.root / '.git/squeal'
        self.store.mkdir(mode=0o700)
        self.held = []

    def db(self, name='store.sqlite'):
        return sqlite3.connect(self.store/name, timeout=0)

    def seed(self, rng=None):
        for name, sql in SECTIONS.items():
            db = self.db(name)
            db.executescript(sql)
            db.execute('PRAGMA journal_mode=WAL')
            count=64 if rng is None else rng.randrange(32,160)
            values=[(f'probe.{i}', f'{i:04d}:'+('x'*2048 if rng is None else rng.randbytes(rng.randrange(1,8192)).hex())) for i in range(count)]
            db.executemany('INSERT INTO meta VALUES (?,?)',values)
            db.execute("INSERT INTO meta VALUES ('store.full-check',?)", (str(int(time.time()*1000)),))
            db.commit()
            db.close()

    def run(self, version, *args, timeout=12):
        return command(COMMANDS[version]+list(args), self.root, self.env, timeout)

    def snapshot(self):
        return {p.name: p.read_bytes() for p in self.store.iterdir()
                if p.is_file() and ('.sqlite' in p.name)}

    def restore(self, snap):
        for p in self.store.iterdir():
            if p.is_file():
                p.unlink()
        for name, data in snap.items():
            (self.store/name).write_bytes(data)

    def archives(self):
        return sorted(p.name for p in self.store.iterdir() if '.corrupt-' in p.name)

    def close(self, version=None):
        for db in self.held:
            db.close()
        if version:
            self.run(version, 'stop', timeout=6)
        shutil.rmtree(self.home)

def oracle(f):
    """Python's separately packaged SQLite on a copied set, never the source."""
    with tempfile.TemporaryDirectory(prefix='r1124-oracle-') as tmp:
        for p in f.store.iterdir():
            if p.is_file() and p.name.startswith('store.sqlite'):
                shutil.copyfile(p, Path(tmp)/p.name)
        path = Path(tmp)/'store.sqlite'
        if not path.exists():
            return {'state': 'missing'}
        db = None
        try:
            db = sqlite3.connect(path)
            result = [r[0] for r in db.execute('PRAGMA integrity_check')]
            return {'state': 'ok' if result == ['ok'] else 'damage', 'rows': result[:10],
                    'sqlite': sqlite3.sqlite_version}
        except sqlite3.Error as e:
            return {'state': 'damage', 'error': str(e),
                    'code': getattr(e, 'sqlite_errorcode', None), 'sqlite': sqlite3.sqlite_version}
        finally:
            if db is not None:
                db.close()

def change(f, mode, rng):
    path = f.store/'store.sqlite'
    data = bytearray(path.read_bytes())
    page = rng.randrange(1, max(2, len(data)//4096))
    detail = {'mode': mode, 'page': page, 'before_size': len(data)}
    if mode == 'cut':
        size = rng.randrange(1, len(data))
        path.write_bytes(data[:size]); detail['cut'] = size
    elif mode == 'short':
        size = rng.randrange(1, 512)
        path.write_bytes(data[:size]); detail['cut'] = size
    elif mode in ['zero', 'random']:
        data[page*4096:(page+1)*4096] = bytes(4096) if mode=='zero' else rng.randbytes(4096)
        path.write_bytes(data)
    elif mode == 'swap':
        other = rng.randrange(1, len(data)//4096)
        data[page*4096:(page+1)*4096], data[other*4096:(other+1)*4096] = \
            data[other*4096:(other+1)*4096], data[page*4096:(page+1)*4096]
        path.write_bytes(data); detail['other'] = other
    elif mode == 'header':
        offset = rng.randrange(16)
        data[offset] ^= rng.randrange(1,256)
        path.write_bytes(data); detail['offset'] = offset
    elif mode == 'wrong-wal':
        (f.store/'store.sqlite-wal').write_bytes(rng.randbytes(rng.randrange(32,16384)))
    elif mode == 'foreign-wal':
        donor = f.home/'donor.sqlite'
        code = "import sqlite3,os;d=sqlite3.connect(os.environ['DONOR']);d.execute('pragma journal_mode=wal');d.execute('create table alien(v)');d.execute('insert into alien values (42)');d.commit();os._exit(0)"
        sp.run([sys.executable,'-c',code],env={**f.env,'DONOR':str(donor)},check=True)
        shutil.copyfile(str(donor)+'-wal',f.store/'store.sqlite-wal')
    elif mode == 'missing':
        path.unlink()
    elif mode == 'header-fields':
        for offset in rng.sample(list(range(16,100)),5):
            data[offset] ^= rng.randrange(1,256)
        path.write_bytes(data)
    return detail

def healthy(f, mode, rng):
    path=f.store/'store.sqlite'
    db=None
    if mode in ['wal', 'missing-shm', 'stale-shm', 'hot-journal', 'vacuum-killed']:
        if mode=='hot-journal':
            code="import sqlite3,os;d=sqlite3.connect(os.environ['DB']);d.execute('pragma journal_mode=delete');d.execute('pragma cache_size=2');d.execute('begin immediate');d.execute(\"update meta set value=zeroblob(6000) where key like 'probe.%'\");os._exit(0)"
        elif mode=='vacuum-killed':
            # A consistent copy is checked after an interrupted VACUUM below.
            code="import sqlite3,os;d=sqlite3.connect(os.environ['DB']);d.execute('pragma journal_mode=wal');d.execute('vacuum');os._exit(0)"
        else:
            code="import sqlite3,os;d=sqlite3.connect(os.environ['DB']);d.execute('pragma journal_mode=wal');d.execute(\"insert into meta values ('killed-writer','committed')\");d.commit();os._exit(0)"
        sp.run([sys.executable,'-c',code],env={**f.env,'DB':str(path)},check=True)
        if mode=='missing-shm' and (f.store/'store.sqlite-shm').exists():
            (f.store/'store.sqlite-shm').unlink()
        if mode=='stale-shm':
            (f.store/'store.sqlite-shm').write_bytes(rng.randbytes(32768))
    elif mode in ['busy', 'exclusive', 'idle-reader', 'unqueried-reader']:
        db=f.db()
        if mode=='busy': db.execute('BEGIN IMMEDIATE')
        if mode=='exclusive': db.execute('PRAGMA journal_mode=DELETE');db.execute('BEGIN EXCLUSIVE')
        if mode=='idle-reader': db.execute('SELECT value FROM meta').fetchall()
        f.held.append(db)
    elif mode in ['future-schema','old-schema','future-read','future-write']:
        if mode.endswith('schema'):
            db=f.db(); db.execute('PRAGMA user_version='+('2' if mode=='future-schema' else '0'));db.close()
        else:
            data=bytearray(path.read_bytes());data[19 if mode=='future-read' else 18]=3;path.write_bytes(data)
    elif mode=='readonly-file': path.chmod(0o400)
    elif mode=='readonly-dir': f.store.chmod(0o500)
    elif mode=='stale-mark':
        st=path.stat();(f.store/'store.sqlite.check-failed').write_text(json.dumps({'at':1,'found':'full-check','problem':'stale','file':{'dev':st.st_dev,'ino':st.st_ino+1}}))
    elif mode=='partial-mark': (f.store/'store.sqlite.check-failed').write_text('{"file":')
    elif mode=='cow-copy':
        sp.run(['cp','--reflink=auto',str(path),str(f.home/'copy')],check=True)
        os.replace(f.home/'copy',path)
    elif mode=='empty': path.write_bytes(b'')
    elif mode=='small-version-zero':
        path.unlink();db=f.db();db.execute('PRAGMA user_version=0');db.close()
    return {'mode': mode}


COMMANDS['head']=[str(HERE/'squeal')]
BUNDLE=str(HERE/'plugins/claude-code/dist/cli/squeal.mjs')

class Native(Fixture):
    def __init__(self,path=None):
        super().__init__(path)
        self.env['SQUEAL_RUNNER_HOST']=BUNDLE
        (self.root/'squeal.config.json').write_text(json.dumps({
            'node':'session',
            'nodeTest':[{'name':'app','include':['*.test.mjs']}],
            'coverage':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'}}))
        self.edit('original')
    def edit(self,tag):
        (self.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-%s',()=>{});t('fail-%s',()=>{throw Error('real failure %s')});"%(tag,tag,tag))
    def rows(self):
        try:
            with self.db() as d:
                return d.execute('SELECT c.full_name,r.outcome,r.run_id,r.recorded_at FROM results r JOIN checks c ON c.id=r.check_id').fetchall()
        except sqlite3.Error:return []
    def await_rows(self,tag,timeout=12):
        end=time.monotonic()+timeout
        while time.monotonic()<end:
            rows=self.rows()
            if any('pass-'+tag in r[0] and r[1]=='pass' for r in rows) and any('fail-'+tag in r[0] and r[1]=='fail' for r in rows):return rows
            time.sleep(.05)
        raise AssertionError({'no_real_results':tag,'rows':self.rows(),'status':self.run('head','status')})
    def hook(self):
        payload=json.dumps({'hook_event_name':'SessionStart','source':'startup','session_id':'r2','cwd':str(self.root)})
        return command(COMMANDS['head']+['hook','claude-code','session-start'],self.root,self.env,15,payload)
    def seed_native(self):
        started=self.run('head','start',timeout=20)
        assert started['rc']==0,started
        hook=self.hook()
        rows=self.await_rows('original')
        stopped=self.run('head','stop')
        assert stopped['rc']==0,stopped
        # More real TEXT pages make meaningful zero/random/swap mutations possible.
        with self.db() as d:
            d.executemany('INSERT INTO meta VALUES (?,?)',[(f'probe.{i}','x'*4096) for i in range(24)])
            d.execute("DELETE FROM meta WHERE key LIKE 'store.full-check%'")
        d.execute('PRAGMA wal_checkpoint(TRUNCATE)')
        d.close()
        snap=self.snapshot()
        assert len(snap['store.sqlite'])>100000 and not snap.get('store.sqlite-wal'),{k:len(v) for k,v in snap.items()}
        assert oracle(self)['state']=='ok'
        emit(part='native-seed',started=started,hook=hook,rows=rows,size=len(snap['store.sqlite']))
        return snap,{r[2] for r in rows}
    def reset(self,snap):
        self.run('head','stop')
        for p in self.store.iterdir():
            if p.is_dir():shutil.rmtree(p)
            else:p.unlink()
        for name,data in snap.items():(self.store/name).write_bytes(data)
        self.edit('original')


import fcntl,re
f=Native();snap,old=f.seed_native();failed=[]
def quiet():
 try:
  with (f.store/'daemon-lifetime.lock').open('rb') as guard:fcntl.flock(guard,fcntl.LOCK_EX|fcntl.LOCK_NB)
 except FileNotFoundError:pass
 except BlockingIOError:return False
 return True
def wait(fn,sec):
 until=time.monotonic()+sec
 while time.monotonic()<until:
  if fn():return True
  time.sleep(.04)
 return False
def archives():return [a for a in f.archives() if re.fullmatch(r'store\.sqlite\.corrupt-\d+-[0-9a-f]+',a)]
def out(row):
 print(row['i'],row['detail'],row['ok'],row.get('err',''),flush=True)
 with open('evidence.jsonl','a') as h:print(json.dumps(row),file=h)
try:
 assert len(snap['store.sqlite'])==405504
 with contextlib.closing(f.db()) as db:
  print('DBSTAT',db.execute('select pageno, name, path, pagetype,ncell from dbstat where pageno in (10,26,30,40,47,50,76,93)').fetchall())
 for i in [3,9,14,22,26,57,100,124,148,32]:
  f.reset(snap);rng=random.Random(11249000+i);mode=['cut','short','zero','random','swap','header'][i%6];detail=change(f,mode,rng);judge=oracle(f);assert judge['state']=='damage',(detail,judge)
  row=dict(i=i,detail=detail,oracle=judge,ok=False);before=(f.store/'store.sqlite').read_bytes();mark=f.store/'store.sqlite.check-failed'
  try:
   row['first']=f.run('head','start',timeout=35);wait(lambda:mark.exists() or archives(),3)
   if mark.exists() or row['first']['rc']!=0:
    if mark.exists():row['mark']=mark.read_text();assert wait(quiet,7)
    row['second']=f.run('head','start',timeout=35)
   row['archives']=archives();assert len(row['archives'])==1
   archived=(f.store/row['archives'][0]).read_bytes();row['exact']=archived==before;page=detail['page']*4096;row['damage_kept']=archived[page:page+4096]==before[page:page+4096];assert row['damage_kept']
   assert row.get('second',row['first'])['rc']==0;f.hook();rows=f.await_rows('original');assert not old.intersection(r[2] for r in rows)
   name='compared-'+str(i);f.edit(name);row['edited']=f.await_rows(name);row['status']=f.run('head','status');assert 'fail-'+name in row['status']['out'];row['ok']=True
  except Exception as e:
   row['err']=str(e)
   if i!=32:failed.append(i)
  out(row);f.run('head','stop');assert wait(quiet,7)
 assert not failed,failed
finally:f.close('head')
