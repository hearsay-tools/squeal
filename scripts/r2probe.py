import runpy,time,sys,os
s=runpy.run_path('scripts/review-1120.py',run_name='fixture'); globals().update(s)
for fallback in (False,True):
    d,remote,export=donor();
    if fallback:
        d.git('commit','--allow-empty','-qm','next');d.git('push','-q','origin','HEAD')
    r=Repo(clone=remote);r.trace();r.start()
    wait(lambda:'observations changed' in refusals(r)[0]); begin=time.monotonic()
    assert r.scalar('SELECT count(*) FROM imports')==0
    remote.rename(remote.with_suffix('.offline'))
    wait(lambda:r.scalar('SELECT count(*) FROM imports')==1,10)
    t=time.monotonic()-begin
    assert t>.7,t
    r.settled();assert r.calls().count('fetch')==1,r.calls();assert r.scalar('SELECT count(*) FROM runs')==0
    row(probe='retry',ancestor=fallback,seconds=round(t,3),imports=1,fetches=1,runs=0)
    r.stop()
