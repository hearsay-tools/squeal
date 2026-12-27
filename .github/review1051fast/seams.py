"""Stopped-install and inventory ownership seams on real shipping commands."""
import ctypes,select,struct,threading
from probe import *
from installs import setup,install


from seams_common import held_host


def wrong(r,total=30):
    d=parsed(r)
    return (d.get('testFileCounts',{}).get('current')==total and d.get('knownFailureCounts',{}).get('current')==0) or (r['code']==0 and '--wait' in r['args']) or bool(re.search(r'all '+str(total)+r' test files current',r['out']) and 'Known failures: 0;' in r['out'])


def row(f,case,shared,change,expect,hold=None,extra=None):
    began=len(f.calls);change();start=f.cli('start');at=time.monotonic()
    statuses=[f.cli('status'),f.cli('status','--json')]
    snap=f.snapshot();count=f.counts();plain=f.plain()
    if hold and hold.exists():hold.unlink()
    selected='sub/a.test.mjs' if case=='second-root' else 'tests/t00.test.mjs'
    named=f.cli('status','--wait','20000',selected,'--json',timeout=30)
    if case=='code-only':time.sleep(max(0,35-(time.monotonic()-at)))
    settled=f.cli('status','--json')
    extra_plain=call(['node','--test','sub/a.test.mjs'],f.root,dict(f.env,PROBE_PLAIN='1')) if case=='second-root' else None
    failed=bool(plain['failed']) or bool(extra_plain and extra_plain['code']==1)
    oracle=plain['valid'] and failed==expect
    before_wrong=expect and any(wrong(r,31 if case=='second-root' else 30) for r in [start]+statuses)
    settled_wrong=expect and (named['code']==0 or wrong(settled,31 if case=='second-root' else 30))
    save(dict(type='seam',side=f.side,case=case,start=start,statuses=statuses,snapshot=snap,executions_before_plain=count,plain=plain,extra_plain=extra_plain,oracle_ok=oracle,expect_fail=expect,wrong_current=before_wrong,settled_wrong=settled_wrong,named=named,settled=settled,seconds_since_start=time.monotonic()-at,extra=extra,calls=f.calls[began:]))


def database(f):return f.root/'.git/squeal/store.sqlite'
def install_rows(f):
    with sqlite3.connect(database(f)) as db:return db.execute("SELECT key,value FROM meta WHERE key LIKE 'dev.ledger.%.installs'").fetchall()
def set_rows(f,rows):
    with sqlite3.connect(database(f)) as db:
        db.execute("DELETE FROM meta WHERE key LIKE 'dev.ledger.%.installs'")
        db.executemany('INSERT INTO meta(key,value) VALUES(?,?)',rows)
def backup(f,dest):
    with sqlite3.connect(database(f)) as src,sqlite3.connect(dest) as out:src.backup(out)
def restore(f,src):
    # SQLite copies through its own journal; do not replace a live WAL inode.
    source=sqlite3.connect(src);dest=sqlite3.connect(database(f))
    try:source.backup(dest)
    finally:source.close();dest.close()


def switch(f,side):
    old=(f.bin,f.host,f.env['SQUEAL_RUNNER_HOST'])
    if side=='stable':
        host=W/'stable/plugins/claude-code/dist/cli/squeal.mjs';bin=f.dir/'stable-switch'
        bin.write_text('#!/bin/sh\nexec node '+shlex.quote(str(host))+' "$@"\n');bin.chmod(0o755)
    else:bin=W/'releases/base/squeal';host=W/'releases/base/host/cli/squeal.mjs'
    f.bin=bin;f.host=host;f.env['SQUEAL_RUNNER_HOST']=str(host)
    return old


def mid_read(f,shared,events):
    # Observe a real read, with no product hook. Padding keeps JSON valid.
    lock=shared/'.package-lock.json';lock.write_text(lock.read_text()+' '*8388608)
    libc=ctypes.CDLL(None,use_errno=True);fd=libc.inotify_init1(os.O_NONBLOCK)
    if fd<0:raise OSError(ctypes.get_errno())
    if libc.inotify_add_watch(fd,os.fsencode(lock),0x20)<0:raise OSError(ctypes.get_errno())
    def mutate():
        ready=select.select([fd],[],[],20)[0]
        if ready:
            data=os.read(fd,65536);events.append(dict(at=time.monotonic(),raw=data.hex()))
            install(shared,2)
        else:events.append(dict(error='no package fingerprint read observed'))
        os.close(fd)
    t=threading.Thread(target=mutate);t.start();return t


CASES=['code-only','lock-only','equal-relink','unequal-relink','second-root','stable-between','beta237-between','older-row','newer-row','during-read']
for case in CASES:
    for side in ['base','head','stable']:
        f=None;hold=None;worker=None
        try:
            f,shared=setup(side)
            if case=='second-root':
                sub=f.root/'sub';sub.mkdir();other=f.dir/'second-install';other.mkdir();install(other,1)
                (sub/'node_modules').symlink_to(other,target_is_directory=True)
                (sub/'package.json').write_text('{"type":"module","dependencies":{"review-dep":"1.0.0"}}')
                (sub/'a.test.mjs').write_text("import test from'node:test';import dep from'review-dep';test('sub',()=>{if(dep!==1)throw Error('wrong package')});")
                config=json.loads((f.root/'squeal.config.json').read_text());config.setdefault('nodeTest',[]).append(dict(name='sub',cwd='sub',include=['*.test.mjs']))
                (f.root/'squeal.config.json').write_text(json.dumps(config))
                f.git('add','sub','squeal.config.json');f.git('commit','-qm','independent second install root')
            hold=held_host(f) if side!='stable' else None
            f.seed();time.sleep(1);f.stop();extra={}
            if case in ['stable-between','beta237-between']:
                saved=switch(f,'stable' if case=='stable-between' else 'base')
                install(shared,2);between=[f.cli('start'),f.cli('status','--wait','20000','tests/t00.test.mjs')];time.sleep(1);f.stop()
                f.bin,f.host,f.env['SQUEAL_RUNNER_HOST']=saved;extra['between']=between
                change=lambda:None;expect=True
            elif case in ['older-row','newer-row']:
                old=install_rows(f);copy=f.dir/'before.sqlite';backup(f,copy)
                install(shared,2);f.cli('start');f.cli('run','--all','--force','--wait','120000',timeout=150);f.cli('status','--wait','20000','tests/t00.test.mjs');time.sleep(1);f.stop();new=install_rows(f)
                if case=='newer-row':restore(f,copy);set_rows(f,new)
                else:set_rows(f,old)
                extra.update(old_rows=old,new_rows=new,rows_after=install_rows(f))
                change=lambda:None;expect=True
            elif case=='during-read':
                events=[];worker=mid_read(f,shared,events);extra['read_events']=events;change=lambda:None;expect=True
            elif case=='code-only':change=lambda:(shared/'review-dep/index.js').write_text('export default 2;\n');expect=True
            elif case=='lock-only':change=lambda:(shared/'.package-lock.json').write_text('{"packages":{"node_modules/review-dep":{"version":"2.0.0"}}}');expect=False
            elif case=='second-root':change=lambda:install(other,2);expect=True
            else:
                target=f.dir/'relinked';shutil.copytree(shared,target,symlinks=True)
                if case=='unequal-relink':install(target,2)
                def change():
                    (f.root/'node_modules').unlink();(f.root/'node_modules').symlink_to(target,target_is_directory=True)
                expect=case=='unequal-relink'
            if hold:hold.touch()
            row(f,case,shared,change,expect,hold,extra)
        except Exception as e:save(dict(type='error',case=case,side=side,error=str(e),error_trace=traceback.format_exc(),calls=f.calls if f else []))
        finally:
            if hold and hold.exists():hold.unlink()
            if worker:worker.join(21)
            if f:f.close()
rows=[r for r in ROWS if r['type']=='seam'];errors=[r for r in ROWS if r['type']=='error']
head_only=[]
for r in rows:
    if r['side']=='head' and (r['wrong_current'] or r['settled_wrong']):
        peers=[p for p in rows if p['case']==r['case'] and p['side'] in ['base','stable']]
        if not any(p['wrong_current'] or p['settled_wrong'] for p in peers):head_only.append(r['case'])
summary=dict(type='summary',n=len(rows),expected=3*len(CASES),errors=len(errors),head_only=head_only,oracle_errors=[dict(case=r['case'],side=r['side']) for r in rows if not r['oracle_ok']],figures=[dict(case=r['case'],side=r['side'],wrong=r['wrong_current'],settled_wrong=r['settled_wrong'],named_exit=r['named']['code'],start_seconds=r['start']['seconds']) for r in rows])
summary['match']=summary['n']==summary['expected'] and not errors and not head_only and not summary['oracle_errors'];save(summary);raise SystemExit(0 if summary['match'] else 1)
