"""Supplement independent-oracle corrupt count, randomized healthy fixtures,
and measure the real background checker instead of its detached CLI parent.
"""
from probe import *
import threading

def random_healthy(f,mode,rng):
    if mode=='vacuum-killed':
        code="""import sqlite3,os,signal
d=sqlite3.connect(os.environ['DB'])
def step():
 os.kill(os.getpid(),signal.SIGKILL)
d.set_progress_handler(step,1000)
d.execute('VACUUM')
"""
        killed=sp.run([sys.executable,'-c',code],env={**f.env,'DB':str(f.store/'store.sqlite')})
        return {'mode':mode,'killed':killed.returncode}
    if mode=='migration-killed':
        code="""import sqlite3,os,signal
d=sqlite3.connect(os.environ['DB'])
d.execute('pragma journal_mode=delete')
d.execute('begin immediate')
d.execute('create table interrupted_migration(v)')
d.execute('insert into interrupted_migration values (1)')
os.kill(os.getpid(),signal.SIGKILL)
"""
        killed=sp.run([sys.executable,'-c',code],env={**f.env,'DB':str(f.store/'store.sqlite')})
        return {'mode':mode,'killed':killed.returncode}
    return healthy(f,mode,rng)

def extra_a(part):
    damage_modes=['cut','short','zero','random','swap','header','header-fields']
    health_modes=['clean','wal','missing-shm','stale-shm','hot-journal','vacuum-killed','migration-killed','busy','exclusive','idle-reader','unqueried-reader','future-schema','old-schema','future-read','future-write','readonly-file','readonly-dir','stale-mark','partial-mark','cow-copy']
    for i in range(part,400,5):
        rng=random.Random(11247000+i)
        category='oracle-damage' if i<200 else 'random-healthy'
        f=Fixture();f.seed(rng)
        if i<200:
            seed=f.snapshot()
            attempts=0
            while True:
                f.restore(seed)
                mode=rng.choice(damage_modes)
                detail=change(f,mode,rng)
                judge=oracle(f)
                attempts+=1
                if judge['state']=='damage':break
                if attempts>100:raise RuntimeError('no independent damage found')
        else:
            mode=health_modes[(i-200)%len(health_modes)]
            detail=random_healthy(f,mode,rng);judge=oracle(f);attempts=1
        snap=f.snapshot();f.store.chmod(0o700)
        for version in ['base','head','stable']:
            target=Fixture();target.restore(snap)
            if i>=200 and mode in ['busy','exclusive','idle-reader','unqueried-reader','readonly-file','readonly-dir','stale-mark','cow-copy']:
                detail=random_healthy(target,mode,rng)
            old=(target.store/'store.sqlite').stat().st_ino
            result=target.run(version,'start',timeout=6 if mode=='exclusive' else 12)
            live=target.store/'store.sqlite'
            target.store.chmod(0o700)
            if live.exists():live.chmod(0o600)
            emit(part='A-extra',i=700+i,category=category,detail=detail,attempts=attempts,
                 oracle=judge,version=version,result=result,moved=target.archives(),
                 same_inode=live.exists() and live.stat().st_ino==old)
            target.close(version)
        f.close()

def ticks(path):
    raw=Path(path).read_text().split(') ',1)[1].split()
    return (int(raw[11])+int(raw[12]))/os.sysconf('SC_CLK_TCK'),int(raw[16])

class Sampler:
    def __init__(self):
        self.stop=threading.Event();self.data={};self.pid=None;self.version=None
        self.thread=threading.Thread(target=self.sample,daemon=True);self.thread.start()
    def sample(self):
        while not self.stop.wait(.005):
            if not self.pid:continue
            try:
                if self.version=='head':
                    paths=[p/'stat' for p in (Path('/proc')/str(self.pid)/'task').iterdir() if (p/'comm').read_text().strip()=='full-check']
                else:
                    children=(Path('/proc')/str(self.pid)/'task'/str(self.pid)/'children').read_text().split()
                    paths=[Path('/proc')/p/'stat' for p in children if b'PRAGMA integrity_check' in (Path('/proc')/p/'cmdline').read_bytes()]
                for path in paths:
                    cpu,nice=ticks(path);key=str(path.parent.name)
                    self.data[key]={'cpu_s':cpu,'nice':nice,'last_at':time.monotonic()}
            except (OSError,ValueError,IndexError):pass
    def close(self):
        self.stop.set();self.thread.join();return self.data

def cpu():
    source=Fixture();source.seed()
    db=source.db();db.execute("DELETE FROM meta WHERE key LIKE 'store.full-check%'")
    chunk='p'*1024*1024
    for i in range(1040):db.execute('INSERT INTO meta VALUES (?,?)',(f'large.{i}',chunk))
    db.commit();db.close()
    emit(part='C-extra-fixture',size=(source.store/'store.sqlite').stat().st_size,oracle=oracle(source))
    for version in ['base','head','stable']:
        for mode in ['quiet','edit','write-lock','stop-restart']:
            f=Fixture()
            for path in source.store.iterdir():
                if path.is_file():sp.run(['cp','--reflink=auto',str(path),str(f.store/path.name)],check=True)
            (f.root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}], 'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}))
            (f.root/'x.test.mjs').write_text("import t from 'node:test';t('first',()=>{});")
            sampler=Sampler()
            with cf.ThreadPoolExecutor(max_workers=1) as pool:
                future=pool.submit(f.run,version,'start',timeout=20)
                holder=wait_for(lambda:full_claim(f).get('store.full-check.holder'),8)
                begin=time.monotonic();edit=None;write=None;stop=None;restart=None
                if holder:
                    sampler.pid=json.loads(holder)['process']['pid'];sampler.version=version
                    if mode=='edit':
                        (f.root/'x.test.mjs').write_text("import t from 'node:test';t('changed',()=>{throw Error('during check')});")
                        edit=f.run(version,'status','--wait','5000','x.test.mjs',timeout=10)
                    elif mode=='write-lock':
                        d=f.db();at=time.monotonic()
                        try:d.execute('BEGIN IMMEDIATE');write={'ms':(time.monotonic()-at)*1000};time.sleep(.1);d.rollback()
                        except Exception as e:write={'error':str(e)}
                        d.close()
                    elif mode=='stop-restart':
                        stop=f.run(version,'stop',timeout=12);restart=f.run(version,'start',timeout=20)
                def ended():
                    claim=full_claim(f)
                    return claim if not claim.get('store.full-check.holder') else None
                settled=wait_for(ended,5)
                started=future.result()
            measurements=sampler.close()
            emit(part='C-extra',version=version,mode=mode,holder=holder,started=started,
                 edit=edit,write_lock=write,stop=stop,restart=restart,settled=settled,
                 elapsed_ms=(time.monotonic()-begin)*1000,checker=measurements)
            # A second ordinary start must retain a completed day's claim.
            f.run(version,'stop',timeout=12)
            before=full_claim(f);again=f.run(version,'start',timeout=20);time.sleep(2.2);after=full_claim(f)
            emit(part='C-extra-second-start',version=version,mode=mode,before=before,after=after,started=again)
            f.close(version)
    source.close()

if __name__=='__main__':
    part=sys.argv[1]
    if part.startswith('extra'):extra_a(int(part[5:]))
    elif part=='cpu':cpu()
    elif part=='edges':
        from edges import edges
        edges()
