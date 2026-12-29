"""Corrected preservation assertion, and stable evaluated on the identical bytes.
This is a new bounded diagnostic trial, never a retry-until-pass loop.
"""
from native import *
import fcntl
import re

def quiet(f):
    lock=f.store/'daemon-lifetime.lock'
    end=time.monotonic()+5
    while time.monotonic()<end:
        try:
            with lock.open('rb') as held:fcntl.flock(held,fcntl.LOCK_EX|fcntl.LOCK_NB)
            return True
        except FileNotFoundError:return True
        except BlockingIOError:time.sleep(.05)
    return False

def attempt(f,version,old,i):
    capture=f.home/'captured-main'
    capture.unlink(missing_ok=True)
    def start():
        if version=='head':return command([os.environ['NATIVE_TRACE'],str(capture)]+COMMANDS['head']+['start'],f.root,f.env,35)
        return f.run('stable','start',timeout=35)
    first=start();mark=f.store/'store.sqlite.check-failed';deadline=time.monotonic()+3
    while not archive_sets(f) and not mark.exists() and time.monotonic()<deadline:time.sleep(.05)
    second=None
    if mark.exists() or first['rc']!=0:
        stopped=quiet(f) if mark.exists() else None
        second=start()
    archives=archive_sets(f)
    preservation=None;hash_at_exchange=None;hash_in_archive=None
    if version=='head' and capture.exists():
        match=re.findall(r'CAPTURE rc=0 archive=(.*)',(first['err']+'\n'+(second or {}).get('err','')))
        assert match,(first,second)
        target=Path(match[-1])
        hash_at_exchange=hashlib.sha256(capture.read_bytes()).hexdigest()
        hash_in_archive=hashlib.sha256(target.read_bytes()).hexdigest() if target.exists() else None
        preservation=hash_at_exchange==hash_in_archive
    ready=first['rc']==0 or second and second['rc']==0
    rows=[];edited=[];error=None;correct=False;old_served=None
    if ready:
        try:
            if version=='head':f.hook()
            rows=f.await_rows('original',timeout=8)
            old_served=bool(old.intersection(r[2] for r in rows)) if archives else None
            tag=f'compared-{i}';f.edit(tag);edited=f.await_rows(tag,timeout=10)
            status=f.run(version,'status')
            correct=all(any('pass-'+tag in r[0] and r[1]=='pass' for r in edited) for _ in [0]) and any('fail-'+tag in r[0] and r[1]=='fail' for r in edited)
            assert 'fail-'+tag in status['out'],status
            assert not archives or old_served==False,{'old_run_served':rows}
        except Exception as e:error=str(e);correct=False
    else:error='start refused or timed out'
    if preservation is False:outcome='lost-original'
    elif len(archives)>1:outcome='repeated-archive'
    elif ready and correct:outcome='recovered-next-start' if second else ('recovered' if archives else 'right-results-no-archive')
    elif ready:outcome='wrong-or-unavailable-results'
    else:outcome='stuck'
    diagnostics={}
    if not correct:
        for path in f.store.rglob('*.log'):
            if path.is_file():diagnostics[str(path.relative_to(f.store))]=path.read_text(errors='replace')[-6000:]
    result={'diagnostics':diagnostics,'version':version,'first':first,'second':second,'archives':archives,
            'preserved_at_exchange':preservation,'exchange_hash':hash_at_exchange,'archive_hash':hash_in_archive,
            'correct':correct,'old_result_served_after_archive':old_served,'edit_rows':edited,'error':error,'outcome':outcome}
    f.run(version,'stop',timeout=12);quiet(f)
    return result

def compare(shard):
    f=Native();snap,old=f.seed_native();blockers=[]
    try:
        start={0:32,1:9,2:14,3:200}[shard] if os.environ.get('UNFINISHED_ONLY') else shard
        for i in range(start,200,4):
            rng=random.Random(11249000+i);mode=['cut','short','zero','random','swap','header'][i%6]
            for attempts in range(100):
                f.reset(snap);detail=change(f,mode,rng);judge=oracle(f)
                if judge['state']=='damage':break
            else:raise AssertionError('no oracle-proven damage')
            damaged=f.snapshot();input_hashes=hash_files(f)
            results={}
            for version in ['stable','head']:
                f.reset(damaged)
                assert hash_files(f)==input_hashes
                results[version]=attempt(f,version,old,i)
            head=results['head'];stable=results['stable']
            blocker=head['outcome'] in ['lost-original','repeated-archive'] or (stable['correct'] and not head['correct'])
            # Refusing a result is distinct from serving an incorrect result.
            if head['old_result_served_after_archive']:blocker=True
            if blocker:blockers.append(i)
            emit(part='native-stable-comparison',i=i,detail=detail,attempts=attempts+1,oracle=judge,
                 input_hashes=input_hashes,head=head,stable=stable,blocker=blocker)
        modes=['clean','wal','missing-shm','stale-shm','wal','idle-reader','cow-copy','stable','stale-mark','partial-mark']
        for i in range(shard,100,4):
            f.reset(snap);mode=modes[i%10];stable=None
            if mode in ['wal','missing-shm','stale-shm']:detail=hot(f,mode)
            elif mode=='stable':
                stable=f.run('stable','start',timeout=20);assert stable['rc']==0,stable;detail={'mode':mode,'start':stable}
            else:detail=healthy(f,mode,random.Random(i))
            ino=(f.store/'store.sqlite').stat().st_ino
            started=f.run('head','start',timeout=20)
            same=(f.store/'store.sqlite').stat().st_ino==ino
            ok=started['rc']==0 and same and not f.archives()
            emit(part='supported-healthy',i=i,detail=detail,started=started,same_inode=same,archives=f.archives(),ok=ok)
            if not ok:blockers.append('healthy-'+str(i))
            if stable:f.run('stable','stop')
            for db in f.held:db.close()
            f.held=[]
        # Always finish both independently required loops before reporting corpus failures.
        if shard==0:loops(f,snap)
        assert not blockers,blockers
    finally:f.close('head')

if __name__=='__main__':compare(int(sys.argv[1]))
