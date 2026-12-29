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
    f=Native();f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];snap,_=f.seed_native();failed=[]
    try:
        for mode in ['busy','locked','code.sqlite','lint.sqlite']:
            f.reset(snap);ino=(f.store/'store.sqlite').stat().st_ino;held=None
            before_ping=None;after_ping=None;resumed=None;second=None
            try:
                if mode in ['busy','locked']:
                    began=f.run('head','start');assert began['rc']==0,began
                    f.hook();f.await_rows('original');before_ping=ping(f);assert before_ping,before_ping
                    held=f.db();held.execute('BEGIN IMMEDIATE' if mode=='busy' else 'BEGIN EXCLUSIVE')
                    f.edit('under-'+mode);time.sleep(.4)
                    result=f.run('head','status',timeout=6);after_ping=ping(f)
                elif mode=='readonly':
                    (f.store/'store.sqlite').chmod(0o400);result=f.run('head','start',timeout=10)
                elif mode=='future-version':
                    with f.db() as d:d.execute('PRAGMA user_version=2')
                    d.close();result=f.run('head','start',timeout=10)
                elif mode.startswith('future-'):
                    data=bytearray((f.store/'store.sqlite').read_bytes());data[19 if mode=='future-read' else 18]=3
                    (f.store/'store.sqlite').write_bytes(data);result=f.run('head','start',timeout=10)
                else:
                    (f.store/mode).write_bytes(b'X'*500);result=f.run('head','start',timeout=15)
                ok=not marked_main(f) and not archive_sets(f) and (f.store/'store.sqlite').stat().st_ino==ino
                if before_ping:
                    ok=ok and bool(after_ping) and before_ping.get('pid')==after_ping.get('pid')
                if held:held.rollback();held.close();held=None
                (f.store/'store.sqlite').chmod(0o600)
                if mode in ['busy','locked']:
                    resumed=f.await_rows('under-'+mode)
                elif mode in ['code.sqlite','lint.sqlite']:
                    if result['rc']!=0:
                        assert quiet(f),'first owner did not leave'
                        second=f.run('head','start',timeout=15)
                    assert result['rc']==0 or second and second['rc']==0,(result,second)
                    f.hook();f.edit('secondary-'+mode);resumed=f.await_rows('secondary-'+mode)
                emit(part='non-damage',mode=mode,result=result,second=second,main_mark=marked_main(f),main_archives=archive_sets(f),
                     same_main_inode=(f.store/'store.sqlite').stat().st_ino==ino,before_ping=before_ping,after_ping=after_ping,
                     resumed_rows=resumed,all_archives=f.archives(),ok=bool(ok))
                if not ok:failed.append(mode)
            finally:
                if held:held.close()
                (f.store/'store.sqlite').chmod(0o600)
                f.run('head','stop');quiet(f)
        return failed
    finally:f.close('head')

def full_disks():
    failed=[]
    for available_kib in [0,8,400]:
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
            filler.unlink();f.edit('space-restored-'+str(available_kib))
            try:resumed=f.await_rows('space-restored-'+str(available_kib),timeout=10)
            except Exception as e:resumed={'error':str(e)}
            emit(part='healthy-enospc',free_kib=available_kib,actual_free_bytes=actual,started=started,status=result,
                 main_mark=main_mark,archives=archives,same_main_inode=same,before_ping=before,after_ping=after,
                 same_daemon=bool(before and after and before.get('pid')==after.get('pid')),resumed=resumed,logs=logs,ok=ok)
            if not ok:failed.append('enospc-'+str(available_kib))
        finally:
            if f:f.close('head')
            sp.run(['sudo','umount',str(mount)],check=True);mount.rmdir()
    return failed

if __name__=='__main__':
    failed=ordinary()+full_disks()
    assert not failed,failed
