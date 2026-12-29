"""Parent-requested frequency of recovery after 400 KiB resource pressure."""
from disk_snapshot import *

def saved_oracle(f,name):
    with tempfile.TemporaryDirectory(prefix='r1124-archive-oracle-') as tmp:
        for suffix in ['', '-wal', '-shm']:
            source=f.store/(name+suffix)
            if source.exists():shutil.copyfile(source,Path(tmp)/('store.sqlite'+suffix))
        d=None
        try:
            d=sqlite3.connect(Path(tmp)/'store.sqlite');rows=[r[0] for r in d.execute('PRAGMA integrity_check')]
            return {'state':'ok' if rows==['ok'] else 'damage','rows':rows[:10],'sqlite':sqlite3.sqlite_version}
        except sqlite3.Error as e:return {'state':'damage','code':getattr(e,'sqlite_errorcode',None),'error':str(e)}
        finally:
            if d:d.close()

def main():
    shard=int(sys.argv[1])
    for trial in range(shard,10,2):
        mount=Path(tempfile.mkdtemp(prefix='r1124-frequency400-'))
        sp.run(['sudo','mount','-t','tmpfs','-o','size=12m,mode=1777','tmpfs',str(mount)],check=True)
        f=Native(str(mount));f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];COMMANDS['head']=HEAD[:]
        try:
            snap,old=f.seed_native();want=hash_files(f)
            for version in ['r3','stable']:
                # R3's first trial deliberately keeps the warm seed layout,
                # as the earlier mark-producing fixture did. Stable receives
                # the exact same SQLite bytes at the same workspace path.
                if version=='stable':f.reset(snap)
                input_hashes=hash_files(f);assert input_hashes==want,(input_hashes,want)
                cmd='head' if version=='r3' else 'stable'
                started=f.run(cmd,'start',timeout=20);assert started['rc']==0,started
                if version=='r3':f.hook()
                f.await_rows('original');owned=owner(f);assert owned,('missing owner',version)
                d=f.db();d.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchall();d.close()
                before=header(f);filler=mount/'filler'
                with filler.open('wb',buffering=0) as out:
                    try:
                        while True:out.write(b'z'*4096)
                    except OSError as e:assert e.errno==28,e
                    out.truncate(out.tell()-400*1024)
                stat=os.statvfs(mount);available=stat.f_bavail*stat.f_frsize;assert available==409600
                (f.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-under-full',()=>{});t('fail-under-full',()=>{throw Error('E'.repeat(800000))});")
                time.sleep(2);status=f.run(cmd,'status',timeout=6);live=header(f)
                mark=f.store/'store.sqlite.check-failed'
                mark_value=json.loads(mark.read_text()) if mark.exists() else None
                filler.unlink();remaining=end_owner(f,owned)
                stopped=header(f);judge=oracle(f)
                restarted=f.run(cmd,'start',timeout=20);tag=f'freq-{version}-{trial}';f.edit(tag)
                try:edited=f.await_rows(tag,timeout=8);error=None
                except Exception as e:edited=[];error=str(e)
                next_owner=owner(f);f.run(cmd,'stop',timeout=6);end_owner(f,next_owner)
                saves=archive_sets(f);saved={name:saved_oracle(f,name) for name in saves}
                emit(part='frequency-400',trial=trial,version=version,input_hashes=input_hashes,started=started,
                     free_bytes=available,before=before,live=live,mark=mark_value,status=status,quiescent=not remaining,
                     remaining_holders=remaining,stopped=stopped,oracle=judge,restarted=restarted,edit_error=error,
                     edited=edited,archives=saves,archive_oracles=saved)
        finally:
            end_owner(f,owner(f));f.close();gc.collect()
            unmount=sp.run(['sudo','umount',str(mount)])
            if unmount.returncode:sp.run(['sudo','umount','--lazy',str(mount)],check=True)
            mount.rmdir()
if __name__=='__main__':main()
