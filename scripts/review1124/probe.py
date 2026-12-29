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

HERE = Path(__file__).resolve().parents[2]
BINS = Path('/tmp/review1124-bins')
OUT = Path('/tmp/review1124-out')
SQL = (HERE / 'test/contracts/store/schema.sql').read_text()
SECTIONS = {name: SQL.split('-- database: ' + name + '\n')[1].split('-- database: ')[0]
            for name in ['store.sqlite', 'code.sqlite', 'lint.sqlite']}
COMMANDS = {'head': [str(BINS / 'head')], 'base': [str(BINS / 'base')],
            'stable': [shutil.which('node'), os.environ['PROBE_STABLE']]}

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

def run_a(part):
    damages=['cut','short','zero','random','swap','header','wrong-wal','foreign-wal','missing','header-fields']
    healthies=['clean','wal','missing-shm','stale-shm','hot-journal','vacuum-killed','busy','exclusive','idle-reader','unqueried-reader','future-schema','old-schema','future-read','future-write','readonly-file','readonly-dir','stale-mark','partial-mark','cow-copy','empty']
    for index in range(part,700,5):
        category='damage-input' if index<500 else 'healthy-input'
        rng=random.Random(11240000+index)
        source=Fixture();source.seed()
        mode=(damages[index%10] if index<500 else healthies[(index-500)%20])
        detail=change(source,mode,rng) if index<500 else healthy(source,mode,rng)
        # Capture before oracle. Locks are recreated per version below.
        snap=source.snapshot(); judge=oracle(source)
        source.store.chmod(0o700)
        for version in ['base','head','stable']:
            f=Fixture();f.restore(snap)
            if category=='healthy-input' and mode in ['busy','exclusive','idle-reader','unqueried-reader','readonly-file','readonly-dir','stale-mark','cow-copy']:
                # inode-based marks/copy and active access states are local.
                detail=healthy(f,mode,rng)
            before={p.name:(p.stat().st_ino,hashlib.sha256(p.read_bytes()).hexdigest()) for p in f.store.iterdir() if p.is_file()}
            result=f.run(version,'start',timeout=6 if mode=='exclusive' else 12)
            moved=f.archives()
            live=f.store/'store.sqlite'
            same_inode=live.exists() and 'store.sqlite' in before and live.stat().st_ino==before['store.sqlite'][0]
            # Restore writable storage so teardown cannot hang on permissions.
            f.store.chmod(0o700)
            if live.exists(): live.chmod(0o600)
            emit(part='A',i=index,category=category,detail=detail,oracle=judge,version=version,
                 result=result,moved=moved,same_inode=same_inode,
                 archive_sizes={p.name:p.stat().st_size for p in f.store.iterdir() if '.corrupt-' in p.name})
            f.close(version)
        source.close()

def hash_files(f):
    return {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in f.store.iterdir() if p.is_file() and '.sqlite' in p.name}

def run_b():
    for i in range(200):
        f=Fixture();f.seed()
        for name in ['store.sqlite','code.sqlite','lint.sqlite']:
            (f.store/name).write_bytes(b'X'*500)
            for suffix in ['-wal','-shm']:
                (f.store/(name+suffix)).write_bytes((name+suffix).encode()*20)
        before=hash_files(f)
        step=i%4+1;phase=(i//4)%2
        killed=command([str(BINS/'trace'),str(step),str(phase),str(BINS/'head'),'start'],f.root,f.env,15)
        between=hash_files(f)
        count=2+i%3
        with cf.ThreadPoolExecutor(max_workers=count) as pool:
            results=list(pool.map(lambda _: f.run('head','start',timeout=15),range(count)))
        after=hash_files(f)
        missing=[name for name,digest in before.items() if digest not in after.values()]
        # The old WAL/SHM must remain next to the corresponding old database.
        split=[]
        for name,digest in before.items():
            if name.endswith(('-wal','-shm')):
                for saved,d in after.items():
                    if d==digest:
                        archive=saved[:-4]
                        original=name[:-4]
                        if after.get(archive)!=before[original]: split.append(saved)
        emit(part='B',i=i,step=step,phase=phase,concurrent=count,killed=killed,
             between=between,results=results,missing=missing,split=split,
             archives=f.archives(),integrity=oracle(f))
        f.close('head')
    # A connection which has opened its file but has no SQLite lock yet.
    for version in ['base','head','stable']:
        f=Fixture();f.seed()
        db=f.db();page=db.execute("SELECT rootpage FROM sqlite_schema WHERE name='test_file_keys_by_key'").fetchone()[0];db.close()
        with (f.store/'store.sqlite').open('r+b') as out:
            out.seek((page-1)*4096);out.write(bytes(4096))
        st=(f.store/'store.sqlite').stat()
        (f.store/'store.sqlite.check-failed').write_text(json.dumps({'at':1,'found':'full-check','problem':'shown index damage','file':{'dev':st.st_dev,'ino':st.st_ino}}))
        reader=f.db()
        result=f.run(version,'start')
        try: answer=reader.execute('SELECT value FROM meta WHERE key="probe.1"').fetchone()
        except Exception as e: answer=str(e)
        emit(part='B-open-no-query',version=version,result=result,moved=f.archives(),
             old_inode=st.st_ino,new_inode=(f.store/'store.sqlite').stat().st_ino,answer=str(answer))
        reader.close();f.close(version)
    # A repeated-corruption loop must have an explicit archival bound.
    for version in ['base','head','stable']:
        f=Fixture();f.seed()
        for i in range(12):
            (f.store/'store.sqlite').write_bytes(b'X'*500)
            result=f.run(version,'start');f.run(version,'stop')
            emit(part='B-loop',version=version,i=i,result=result,archives=f.archives(),bytes=sum(p.stat().st_size for p in f.store.iterdir() if '.corrupt-' in p.name))
        f.close(version)

def full_claim(f):
    try:
        db=f.db();r=dict(db.execute("SELECT key,value FROM meta WHERE key LIKE 'store.full-check%'").fetchall());db.close();return r
    except sqlite3.Error as e:return {'error':str(e)}

def wait_for(predicate, seconds=8):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        value=predicate()
        if value:return value
        time.sleep(0.01)
    return None

def run_c():
    # Build exactly one large real-content database, then copy/reflink for each observation.
    source=Fixture();source.seed()
    db=source.db();db.execute("DELETE FROM meta WHERE key LIKE 'store.full-check%'")
    chunk='p'*1024*1024
    for i in range(1040):
        db.execute('INSERT INTO meta VALUES (?,?)',(f'large.{i}',chunk))
    db.commit();db.close()
    emit(part='C-fixture',size=(source.store/'store.sqlite').stat().st_size,oracle=oracle(source))
    for version in ['base','head','stable']:
        for mode in ['quiet','edit','write-lock','stop-restart']:
            f=Fixture()
            (f.root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}], 'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
            (f.root/'x.test.mjs').write_text("import t from 'node:test';t('first',()=>{});")
            for p in source.store.iterdir():
                if p.is_file():sp.run(['cp','--reflink=auto',str(p),str(f.store/p.name)],check=True)
            start_usage=resource.getrusage(resource.RUSAGE_CHILDREN)
            started=f.run(version,'start',timeout=20)
            holder=wait_for(lambda:full_claim(f).get('store.full-check.holder'),5)
            at=time.monotonic();lock_ms=None;stopped=None;restarted=None
            if mode=='edit':
                (f.root/'x.test.mjs').write_text("import t from 'node:test';t('changed',()=>{throw Error('during integrity walk')});")
                edit=f.run(version,'status','--wait','5000','x.test.mjs',timeout=10)
            else:edit=None
            if mode=='write-lock':
                d=f.db();t=time.monotonic()
                try:d.execute('BEGIN IMMEDIATE');lock_ms=(time.monotonic()-t)*1000;time.sleep(.15);d.rollback()
                except Exception as e:lock_ms=str(e)
                d.close()
            if mode=='stop-restart':
                stopped=f.run(version,'stop',timeout=12);restarted=f.run(version,'start',timeout=20)
            def settlement():
                c=full_claim(f)
                return c if c.get('store.full-check') and not c.get('store.full-check.holder') else None
            settled=wait_for(settlement,6)
            elapsed=time.monotonic()-at
            f.run(version,'stop',timeout=12)
            usage=resource.getrusage(resource.RUSAGE_CHILDREN)
            emit(part='C',version=version,mode=mode,started=started,holder=holder,
                 elapsed_ms=elapsed*1000,edit=edit,write_lock_ms=lock_ms,stopped=stopped,restarted=restarted,
                 settled=settled,after=full_claim(f),cpu_children_s=(usage.ru_utime+usage.ru_stime-start_usage.ru_utime-start_usage.ru_stime),
                 caveat='child CPU excludes a detached daemon; inspect /proc in follow-up if unavailable')
            f.close(version)
    source.close()
    # Actual ENOSPC on a small, isolated tmpfs. Never the runner's root disk.
    mount=Path(tempfile.mkdtemp(prefix='r1124-fs-'))
    mounted=sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],capture_output=True,text=True)
    if mounted.returncode:
        emit(part='C-full-disk',not_tested=mounted.stderr)
    else:
        try:
            f=Fixture(str(mount));f.seed()
            before=hash_files(f)
            filler=mount/'filler'
            with filler.open('wb',buffering=0) as out:
                try:
                    while True:out.write(b'z'*4096)
                except OSError as e:emit(part='C-enospc-confirmed',error=str(e),free=os.statvfs(mount).f_bavail)
            for version in ['base','head','stable']:
                result=f.run(version,'start',timeout=8)
                emit(part='C-full-disk',version=version,result=result,moved=f.archives(),unchanged=hash_files(f)==before)
            filler.unlink();f.close('head')
        finally:
            sp.run(['sudo','umount',str(mount)],check=True)
            mount.rmdir()

if __name__=='__main__':
    part=sys.argv[1]
    emit(part='environment',component=part,sqlite=sqlite3.sqlite_version,node=command(['node','--version'],HERE),seed=11240000)
    if part.startswith('a'):run_a(int(part[1:]))
    elif part=='b':run_b()
    elif part=='c':run_c()
