"""400 KiB diagnostic: equal input, quiescent complete SQLite set, stable x3."""
from compare import *
import gc,socket,struct
HEAD=COMMANDS['head'][:]

def stat_process(pid):
    try:
        fields=(Path('/proc')/str(pid)/'stat').read_text().rsplit(')',1)[1].split()
        return int(fields[1]),fields[19]
    except (OSError,ValueError,IndexError):return None

def holders(f):
    result=[]
    prefix=str(f.store)+'/'
    for proc in Path('/proc').iterdir():
        if not proc.name.isdigit():continue
        try:
            for fd in (proc/'fd').iterdir():
                try:
                    if os.readlink(fd).startswith(prefix):
                        result.append(int(proc.name));break
                except OSError:pass
        except OSError:pass
    return result

def owner(f):
    runtime=Path(f.env['XDG_RUNTIME_DIR'])
    for path in list((runtime/'squeal').glob('*.sock'))+list(runtime.glob('*.sock')):
        try:
            with socket.socket(socket.AF_UNIX) as s:
                s.settimeout(.3);s.connect(str(path))
                pid,_,_=struct.unpack('3i',s.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))
                if pid in holders(f):return pid,stat_process(pid)
                # Stable's front desk delegates SQLite to a store process.
                s.sendall(b'{"type":"ping"}\n');answer=s.recv(65536)
                value=json.loads(answer)
                if value.get('root')==str(f.root) and value.get('pid')==pid:return pid,stat_process(pid)
        except (OSError,ValueError):pass
    return None

def end_owner(f,owned):
    gc.collect()
    root=owned[0] if owned else None
    table={int(p.name):stat_process(int(p.name)) for p in Path('/proc').iterdir() if p.name.isdigit()}
    chosen=set(holders(f))-{os.getpid()}
    if root and table.get(root)==owned[1]:chosen.add(root)
    for _ in range(8):
        children={p for p,st in table.items() if st and st[0] in chosen}
        if children<=chosen:break
        chosen|=children
    for pid in chosen:
        if stat_process(pid)==table.get(pid):
            try:os.kill(pid,signal.SIGKILL)
            except ProcessLookupError:pass
    end=time.monotonic()+3
    while time.monotonic()<end:
        gc.collect()
        if not holders(f):break
        time.sleep(.05)
    return holders(f)

def header(f):
    path=f.store/'store.sqlite';data=path.read_bytes()[:100];size=path.stat().st_size
    page=int.from_bytes(data[16:18],'big') if len(data)>=18 else None
    if page==1:page=65536
    count=int.from_bytes(data[28:32],'big') if len(data)>=32 else None
    return {'size':size,'first100_hex':data.hex(),'magic':data[:16].decode('ascii',errors='replace'),
            'page_size':page,'header_page_count':count,'page_count_times_page_size':page*count if page is not None and count is not None else None,
            'files':{p.name:p.stat().st_size for p in f.store.iterdir() if p.is_file() and p.name in ['store.sqlite','store.sqlite-wal','store.sqlite-shm']}}

def main():
    for trial in range(3):
        mount=Path(tempfile.mkdtemp(prefix='r1124-final400-'))
        sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],check=True)
        f=Native(str(mount));f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];f.env['SQUEAL_RUNNER_HOST']=os.environ['NATIVE_BUNDLE']
        try:
            COMMANDS['head']=HEAD[:];snap,old=f.seed_native();gc.collect()
            for version in (['r3','r2','stable'] if trial==0 else ['stable']):
                COMMANDS['head']=HEAD[:] if version!='r2' else [os.environ['R2_BIN']]
                f.env['SQUEAL_RUNNER_HOST']=os.environ['R2_BUNDLE'] if version=='r2' else os.environ['NATIVE_BUNDLE']
                f.reset(snap);gc.collect();input_hashes=hash_files(f)
                cmd='stable' if version=='stable' else 'head'
                started=f.run(cmd,'start',timeout=20);assert started['rc']==0,started
                if version!='stable':f.hook()
                f.await_rows('original');gc.collect();owned=owner(f);assert owned,('missing owner',version)
                d=f.db();d.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchall();d.close();gc.collect()
                before=header(f)
                filler=mount/'filler'
                with filler.open('wb',buffering=0) as out:
                    try:
                        while True:out.write(b'z'*4096)
                    except OSError as e:assert e.errno==28,e
                    out.truncate(out.tell()-400*1024)
                st=os.statvfs(mount);available=st.f_bavail*st.f_frsize;assert available==409600,available
                (f.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-under-full',()=>{});t('fail-under-full',()=>{throw Error('E'.repeat(800000))});")
                time.sleep(2);status=f.run(cmd,'status',timeout=6);live=header(f)
                mark=(f.store/'store.sqlite.check-failed').exists();filler.unlink()
                # No graceful checkpoint changes the evidence before the copy.
                remaining=end_owner(f,owned);quiescent=not remaining
                stopped_header=header(f);judge=oracle(f)
                after_copy=header(f);assert stopped_header==after_copy,'oracle changed source'
                emit(part='quiescent-400',trial=trial,version=version,input_hashes=input_hashes,
                     started=started,free_bytes=available,before=before,live=live,main_mark=mark,status=status,
                     quiescent=quiescent,remaining_holders=remaining,stopped=stopped_header,oracle=judge,
                     archive_sets=archive_sets(f))
                restarted=f.run(cmd,'start',timeout=20)
                tag=f'quiescent-{version}-{trial}';f.edit(tag)
                try:edited=f.await_rows(tag,timeout=10);error=None
                except Exception as e:edited=[];error=str(e)
                emit(part='post-quiescent-restart',trial=trial,version=version,restarted=restarted,
                     edits=edited,error=error,archives=archive_sets(f),main_mark=(f.store/'store.sqlite.check-failed').exists())
                next_owner=owner(f);f.run(cmd,'stop',timeout=6);end_owner(f,next_owner);gc.collect()
        finally:
            end_owner(f,owner(f));f.close();gc.collect()
            unmount=sp.run(['sudo','umount',str(mount)])
            if unmount.returncode:sp.run(['sudo','umount','--lazy',str(mount)],check=True)
            mount.rmdir()
if __name__=='__main__':main()
