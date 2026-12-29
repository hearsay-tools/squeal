"""R3 public-command checks: error states do not condemn a healthy main store."""
from compare import *
import socket

def ping(f):
    # Native liveness is the unsolicited length-prefixed greeting, not TS JSON.
    import struct
    clone=hashlib.sha256(str(f.root/'.git').encode()).hexdigest()[:16]
    path=Path(f.env['XDG_RUNTIME_DIR'])/'squeal'/('squeal-'+clone+'.sock')
    assert len(str(path))<104,path
    try:
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(1);s.connect(str(path))
            def read(n):
                out=b''
                while len(out)<n:
                    piece=s.recv(n-len(out))
                    if not piece:raise OSError('EOF')
                    out+=piece
                return out
            size=struct.unpack('!I',read(4))[0];assert 0<size<=512,size
            hello=json.loads(read(size));assert hello[0]==1 and hello[2]==clone,hello
            pid,uid,gid=struct.unpack('3i',s.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))
            return {'pid':pid,'incarnation':hello[3],'lifecycle':hello[4]}
    except (OSError,ValueError):return None

def marked_main(f):return (f.store/'store.sqlite.check-failed').exists()

def ordinary():
    failed=[]
    for mode in ['code.sqlite','lint.sqlite']:
        f=Native();f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];snap,_=f.seed_native()
        try:
            f.reset(snap);ino=(f.store/'store.sqlite').stat().st_ino
            (f.store/mode).write_bytes(b'X'*500)
            result=f.run('head','start',timeout=15)
            # A bounded second command is the secondary-store contract. The
            # contract does not promise that its lifetime lock has left first.
            quiet_first=quiet(f);second=f.run('head','start',timeout=15)
            resumed=None;error=None
            try:
                f.hook();f.edit('secondary-'+mode);resumed=f.await_rows('secondary-'+mode,timeout=8)
            except Exception as e:error=str(e)
            ok=not marked_main(f) and not archive_sets(f) and (f.store/'store.sqlite').stat().st_ino==ino
            logs={str(p.relative_to(f.store)):p.read_text(errors='replace')[-6000:] for p in (f.store/'logs').rglob('*.log')}
            emit(part='non-damage',mode=mode,result=result,second=second,owner_left_after_first=quiet_first,
                 main_mark=marked_main(f),main_archives=archive_sets(f),same_main_inode=(f.store/'store.sqlite').stat().st_ino==ino,
                 resumed_rows=resumed,error=error,logs=logs,all_archives=f.archives(),ok=bool(ok))
            if not ok:failed.append(mode)
        finally:f.close('head')
    return failed

def retire_owned(f):
    # The zero-space case can leave a stopping daemon. Teardown owns only
    # processes whose cwd is inside this unique fixture, on this CI machine.
    f.run('head','stop',timeout=6)
    ours=[]
    for proc in Path('/proc').iterdir():
        if not proc.name.isdigit():continue
        try:
            cwd=Path(os.readlink(proc/'cwd'))
            if cwd.is_relative_to(f.home):ours.append(int(proc.name))
        except (OSError,ValueError):pass
    for pid in ours:
        try:os.kill(pid,signal.SIGTERM)
        except ProcessLookupError:pass
    time.sleep(.2)
    for pid in ours:
        try:
            if Path(os.readlink(Path('/proc')/str(pid)/'cwd')).is_relative_to(f.home):os.kill(pid,signal.SIGKILL)
        except (OSError,ValueError):pass
    time.sleep(.2)
    emit(part='private-cleanup',candidate=os.environ['PROBE_CANDIDATE'],owned_processes=len(ours))

def full_disks():
    failed=[]
    for available_kib in map(int,os.environ['PROBE_FREE_KIB'].split(',')):
        mount=Path(tempfile.mkdtemp(prefix='r1124-healthy-full-'))
        sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],check=True)
        f=None
        try:
            f=Native(str(mount));f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];f.seed_native()
            started=f.run('head','start');assert started['rc']==0,started
            f.hook();f.await_rows('original');before=ping(f);assert before,before
            ino=(f.store/'store.sqlite').stat().st_ino
            with f.db() as d:d.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchall()
            d.close()
            filler=mount/'filler'
            with filler.open('wb',buffering=0) as out:
                try:
                    while True:out.write(b'z'*4096)
                except OSError as e:assert e.errno==28,e
                out.truncate(out.tell()-available_kib*1024)
            blocks=os.statvfs(mount);actual=blocks.f_bavail*blocks.f_frsize
            assert actual==available_kib*1024,(actual,available_kib)
            # Revision writes and a substantial result exercise the local writer path.
            (f.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-under-full',()=>{});t('fail-under-full',()=>{throw Error('E'.repeat(800000))});")
            time.sleep(2)
            result=f.run('head','status',timeout=6);after=ping(f)
            main_mark=marked_main(f);archives=archive_sets(f);same=(f.store/'store.sqlite').stat().st_ino==ino
            logs={str(p.relative_to(f.store)):p.read_text(errors='replace')[-3500:] for p in (f.store/'logs').glob('*.log')}
            ok=not main_mark and not archives and same
            # Free space before teardown or final writes. A direct daemon ping
            # records whether service survived; never infer that from no mark.
            filler.unlink()
            recovery_start=f.run('head','start',timeout=20)
            f.edit('space-restored-'+str(available_kib))
            try:resumed=f.await_rows('space-restored-'+str(available_kib),timeout=10)
            except Exception as e:resumed={'error':str(e)}
            emit(part='healthy-enospc',candidate=os.environ['PROBE_CANDIDATE'],free_kib=available_kib,actual_free_bytes=actual,started=started,status=result,
                 main_mark=main_mark,archives=archives,same_main_inode=same,before_ping=before,after_ping=after,
                 same_daemon=bool(before and after and before.get('pid')==after.get('pid')),recovery_start=recovery_start,resumed=resumed,logs=logs,ok=ok)
            if not ok:failed.append('enospc-'+str(available_kib))
        finally:
            if f:
                retire_owned(f);f.close('head')
            sp.run(['sudo','umount',str(mount)],check=True);mount.rmdir()
    return failed

if __name__=='__main__':
    failed=full_disks()
    assert not failed,failed
