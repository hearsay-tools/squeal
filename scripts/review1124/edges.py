from probe import *

def hook(f,version,event='session-start'):
    text=json.dumps({'hook_event_name':'SessionStart','source':'startup','session_id':'probe','cwd':str(f.root)})
    return command(COMMANDS[version]+['hook','claude-code',event],f.root,f.env,15,text)

def edges():
    for version in ['base','head','stable']:
        for name in ['code.sqlite','lint.sqlite']:
            f=Fixture();f.seed();(f.store/name).write_bytes(b'X'*500)
            first=hook(f,version);second=hook(f,version);status=f.run(version,'status','--notes')
            emit(part='secondary-only',version=version,name=name,first=first,second=second,status=status,archives=f.archives())
            f.close(version)
    for step in range(1,13):
        for phase in [0,1]:
            f=Fixture();f.seed()
            for name in ['store.sqlite','code.sqlite','lint.sqlite']:
                (f.store/name).write_bytes(b'X'*500)
                for suffix in ['-wal','-shm']:(f.store/(name+suffix)).write_bytes((name+suffix).encode()*20)
            before=hash_files(f)
            killed=command([str(BINS/'trace'),str(step),str(phase),str(BINS/'head'),'start'],f.root,f.env,15)
            count=2+step%3
            with cf.ThreadPoolExecutor(max_workers=count) as pool:
                results=list(pool.map(lambda _: f.run('head','start',timeout=15),range(count)))
            after=hash_files(f)
            emit(part='B-all-stores',step=step,phase=phase,killed=killed,results=results,
                 missing=[name for name,digest in before.items() if digest not in after.values()],
                 before=before,after=after,integrity=oracle(f))
            f.close('head')
    mount=Path(tempfile.mkdtemp(prefix='r1124-fs-'))
    mounted=sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],capture_output=True,text=True)
    if mounted.returncode:
        emit(part='damaged-enospc',not_tested=mounted.stderr);return
    try:
        for version in ['base','head','stable']:
            f=Fixture(str(mount));f.seed()
            f.run(version,'start');f.run(version,'stop')
            (f.store/'store.sqlite').write_bytes(b'X'*500)
            filler=mount/'filler'
            with filler.open('wb',buffering=0) as out:
                try:
                    while True:out.write(b'z'*4096)
                except OSError as e:emit(part='damaged-enospc-confirmed',version=version,error=str(e),free=os.statvfs(mount).f_bavail)
            before=hash_files(f)
            for i in range(12):
                result=f.run(version,'start',timeout=8)
                emit(part='damaged-enospc',version=version,i=i,result=result,archives=f.archives(),
                     missing=[name for name,digest in before.items() if digest not in hash_files(f).values()])
            filler.unlink();f.close(version)
    finally:
        sp.run(['sudo','umount',str(mount)],check=True);mount.rmdir()

if __name__=='__main__':edges()
