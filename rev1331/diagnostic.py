import f
from f import *
with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
    make(Path(d));
    for i in [0,1,2]:
        r=Clone('base','d'+str(i),False);w=r.x
        try:
            if i==0:r.start(w)
            elif i==1:r.__enter__()
            else:
                child=sp.Popen([r.cli,'daemon','.'],cwd=w,env=f.env);r.live.append(w)
            sleep(1.7)
            if r.db is None:r.db=sqlite3.connect(r.store,timeout=4,isolation_level=None)
            print('DIAG',i,r.status(w));(w/name(i)).write_text(test(i,True,True));sleep(1.5)
            print(r.s(w,'status','--wait','2200',name(i),ok=(0,1,3)))
            print('RUN',r.s(w,'run',name(i),'--wait','3000',ok=(0,1,2,3)));print('AFTER',r.status(w))
        finally:
            for log in (r.store.parent/'logs').glob('daemon-*.log'):print(log.name,log.read_text()[-2100:]);
            r.__exit__()
