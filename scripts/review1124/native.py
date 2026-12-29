"""R2: native-created pass/fail stores; no replacement schemas or product patches."""
from probe import *

COMMANDS['head']=[os.environ['NATIVE_BIN']]
BUNDLE=os.environ['NATIVE_BUNDLE']

class Native(Fixture):
    def __init__(self,path=None):
        super().__init__(path)
        self.env['SQUEAL_RUNNER_HOST']=BUNDLE
        (self.root/'squeal.config.json').write_text(json.dumps({
            'node':'session','vitest':{'enabled':False},'lint':{'enabled':False},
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
        snap=self.snapshot()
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


def hot(f,mode):
    # A real SIGKILL leaves a hot rollback journal, or a committed WAL.
    code="""import sqlite3,os,signal
d=sqlite3.connect(os.environ['DB'])
mode=os.environ['MODE']
d.execute('pragma journal_mode='+('delete' if mode=='hot-journal' else 'wal'))
d.execute('pragma cache_size=2')
if mode=='hot-journal':
 d.execute('begin immediate')
 d.execute("update meta set value=replace(hex(zeroblob(6000)),'0','x') where key like 'probe.%'")
else:
 d.execute("insert or replace into meta values ('killed-writer','committed')")
 d.commit()
os.kill(os.getpid(),signal.SIGKILL)
"""
    result=sp.run([sys.executable,'-c',code],env={**f.env,'DB':str(f.store/'store.sqlite'),'MODE':mode})
    assert result.returncode==-signal.SIGKILL,result.returncode
    if mode=='hot-journal':assert (f.store/'store.sqlite-journal').stat().st_size>512
    if mode=='missing-shm':(f.store/'store.sqlite-shm').unlink(missing_ok=True)
    if mode=='stale-shm':(f.store/'store.sqlite-shm').write_bytes(b'z'*32768)
    return {'mode':mode,'killed':result.returncode}

def control():
    f=Native()
    try:
        snap,old=f.seed_native();f.reset(snap)
        ino=(f.store/'store.sqlite').stat().st_ino
        started=f.run('head','start');assert started['rc']==0,started
        f.hook();f.await_rows('original')
        f.edit('control');rows=f.await_rows('control')
        assert not f.archives() and (f.store/'store.sqlite').stat().st_ino==ino
        emit(part='undamaged-control',started=started,edit_rows=rows,archives=f.archives(),ok=True)
    finally:f.close('head')

def damage(f,rng,mode):
    return change(f,mode,rng)

def matrix(shard):
    f=Native();snap,old=f.seed_native();failures=[]
    try:
        for i in range(shard,200,4):
            f.reset(snap);rng=random.Random(11249000+i)
            mode=['cut','short','zero','random','swap','header'][i%6]
            for attempts in range(100):
                f.reset(snap);detail=damage(f,rng,mode);judge=oracle(f)
                if judge['state']=='damage':break
            else:raise AssertionError('no oracle-proven damage')
            # Include a hot journal followed by proven damage in 1/10 cases.
            if i%10==0:
                f.reset(snap);hot(f,'hot-journal')
                # Force an unrecoverable non-SQLite header; keep the journal too.
                data=bytearray((f.store/'store.sqlite').read_bytes());data[:16]=rng.randbytes(16)
                (f.store/'store.sqlite').write_bytes(data);detail={'mode':'hot-journal+header'};judge=oracle(f)
                assert judge['state']=='damage',judge
            before=hash_files(f)
            started=f.run('head','start',timeout=20)
            # Deep page damage is found by the background check, then next start recovers.
            mark=f.store/'store.sqlite.check-failed';deadline=time.monotonic()+4
            while not f.archives() and not mark.exists() and time.monotonic()<deadline:time.sleep(.05)
            second=None
            if mark.exists() and not f.archives():
                time.sleep(.15);second=f.run('head','start',timeout=20)
            after=hash_files(f)
            # Journal may be rolled back by SQLite; main damaged bytes must survive exactly.
            main_saved=before['store.sqlite'] in after.values()
            try:
                assert started['rc']==0 or second and second['rc']==0,started
                assert main_saved and f.archives(),{'missing_main':before,'after':after}
                f.hook();rows=f.await_rows('original')
                assert not old.intersection(r[2] for r in rows),{'old_run_served':rows}
                tag=f'edited-{i}';f.edit(tag);edited=f.await_rows(tag)
                status=f.run('head','status')
                assert 'fail-'+tag in status['out'],status
                ok=True;error=None
            except Exception as e:
                ok=False;error=str(e);edited=[];failures.append(i)
            emit(part='native-damage',i=i,detail=detail,attempts=attempts+1,oracle=judge,
                 started=started,second=second,main_saved=main_saved,archives=f.archives(),edit_rows=edited,ok=ok,error=error)
        modes=['clean','wal','missing-shm','stale-shm','hot-journal','idle-reader','cow-copy','stable','stale-mark','partial-mark']
        for i in range(shard,100,4):
            f.reset(snap);mode=modes[i%10];held=None;stable=None
            if mode in ['wal','missing-shm','stale-shm','hot-journal']:detail=hot(f,mode)
            elif mode=='stable':
                stable=f.run('stable','start',timeout=20);assert stable['rc']==0,stable;detail={'mode':mode,'start':stable}
            else:detail=healthy(f,mode,random.Random(i))
            ino=(f.store/'store.sqlite').stat().st_ino
            started=f.run('head','start',timeout=20)
            same=(f.store/'store.sqlite').stat().st_ino==ino
            ok=started['rc']==0 and same and not f.archives()
            emit(part='native-healthy',i=i,detail=detail,started=started,same_inode=same,archives=f.archives(),ok=ok)
            if not ok:failures.append('healthy-'+str(i))
            if stable:f.run('stable','stop')
            for db in f.held:db.close()
            f.held=[]
        if shard==0:loops(f,snap)
        assert not failures,failures
    finally:f.close('head')

def loops(f,snap):
    f.reset(snap);(f.store/'store.sqlite').write_bytes(b'X'*500)
    archived=None
    for i in range(20):
        result=f.run('head','start',timeout=20)
        archives=f.archives()
        if archived is None:archived=archives
        assert result['rc']==0 and archives==archived and len(archives)==1,(i,result,archives)
        f.run('head','stop')
        emit(part='one-damage-20-starts',i=i,archives=archives,ok=True)
    mount=Path(tempfile.mkdtemp(prefix='r1124-full-'))
    sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],check=True)
    full=None
    try:
        full=Native(str(mount));full.restore(snap)
        (full.store/'store.sqlite').write_bytes(b'X'*500)
        filler=mount/'filler'
        with filler.open('wb',buffering=0) as out:
            try:
                while True:out.write(b'z'*4096)
            except OSError as e:
                assert e.errno==28,e
        free=os.statvfs(mount).f_bavail;assert free==0,free
        before=hash_files(full)
        for i in range(20):
            result=full.run('head','start',timeout=12)
            after=hash_files(full)
            assert result['rc']!=0 and not full.archives() and before==after,(i,result,after)
            emit(part='one-damage-full-disk',i=i,free_blocks=free,result=result,archives=full.archives(),bytes_unchanged=before==after,ok=True)
        filler.unlink()
        started=full.run('head','start',timeout=20);assert started['rc']==0,started
        assert len(full.archives())==1
        emit(part='full-disk-space-restored',started=started,archives=full.archives(),ok=True)
    finally:
        if full:full.close('head')
        sp.run(['sudo','umount',str(mount)],check=True);mount.rmdir()

if __name__=='__main__':
    if sys.argv[1]=='control':control()
    else:matrix(int(sys.argv[1]))
