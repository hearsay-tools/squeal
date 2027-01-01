import f
from f import *
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

def refuse(r,mark,w):
    wait(mark.exists,8)
    if r.db is None:r.db=sqlite3.connect(r.store,timeout=4,isolation_level=None)
    project=f.ci[0][name(38)]['project']; end=now()+.88;count=0
    while now()<end:
        r.db.execute('BEGIN IMMEDIATE')
        for k in ['observed','observedDirect','observedModules']:
            key=k+'.'+project; row=r.Q('select value from meta where key=?',key)
            data=json.loads(row[0][0]) if row else {}
            data[f'sibling{w.name}{count}.test.mjs']=[f'd{count%42}.mjs']
            r.db.execute('insert or replace into meta values(?,?)',(key,json.dumps(data,separators=(',',':'))))
        count+=1;sleep(.006);r.db.execute('COMMIT');sleep(.00018)
        if count%2==0 and (r.one("select count(*) from meta where key like 'notes.%' and value like '%will try again%' and key like ?",'%'+uid(w)+'%') or r.one('select count(*) from imports')): break
    return count

def trial(pair):
    v,mode=pair
    with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
        with contextlib.redirect_stdout(__import__('io').StringIO()):make(Path(d),True)
        two=mode in ['peer','two','peerstop'];r=Clone(v,mode,two); w=r.x
        if mode=='two':git(r.y,'switch','-q','--detach',f.b)
        bindir=r.dir/'bin';bindir.mkdir();cmd=bindir/'git';log=r.dir/'trace'; mark=r.dir/'mark'; fault=r.dir/'fault';f.env['PATH']=str(bindir)+':'+f.env['PATH'];
        if mode=='initialfetch':fault.write_text('fetch')
        cmd.write_text(f'''#!/bin/sh
cmd="$1"
case "$cmd" in
   rev-list) if test "$3" = --max-count=1000; then cmd=line; else cmd=walk; fi;;
   ls-tree) if [ -d {r.store.parent}/exports ]; then
       if [ ! -f {mark}"$5" ]; then touch {mark}"$5"; sleep 0.12; fi
   fi;;
esac
fail=0
if [ -f {fault} ]; then read bad < {fault}; if [ "$cmd" = "$bad" ]; then fail=1; fi; fi
echo "$(date +%s%3N) $cmd $fail" >> {log}
if [ "$fail" = 1 ]; then exit 1; fi
exec /usr/bin/git "$@"
''');cmd.chmod(0o755)
        try:
            r.start(w);ref='refs/squeal/'+f.a; trace=[];db=r.store.parent/'exports';size=[]
            if mode=='initialfetch':
                wait(lambda:log.exists() and 'fetch 1' in log.read_text());r.db=sqlite3.connect(r.store,timeout=4,isolation_level=None)
            else:
                size.append(refuse(r,Path(str(mark)+f.a),r.x))
                wait(lambda:r.one("select count(*) from meta where key like 'notes.%' and value like '%will try again%'") or r.one('select count(*) from imports'),3)
                file=next(p for p in db.iterdir() if len(p.name)==64)
            start=now();epoch0=round(time.time()*1000); before=r.one('select count(*) from imports');wanted=''
            cache=file.name[:10] if mode!="initialfetch" else None
            if mode in ['damage','missing','fetch','replace','delete','walk','ls-remote','badref']:
                if mode=='damage':file.write_bytes(b'damaged')
                else:file.rename(r.dir/'dropped')
            if mode in ['merge-base','line','ls-tree','fetch','walk','ls-remote']:fault.write_text(mode+'\n')
            if mode in ['delete','deletekeep']:git(f.up,'update-ref','-d',ref)
            if mode in ['replace','replacekeep','badref']:
                donor=Path(d)/'donor'; blob='squeal-results.json.gz';raw=gzip.decompress((Path(d)/'result0.gz').read_bytes());payload=gzip.compress(raw,compresslevel=1) if mode!='badref' else b'broken'
                wanted=hashlib.sha256(payload).hexdigest()[:10];(donor/blob).write_bytes(payload);git(donor,'add','-f',blob);git(donor,'commit','-qm','replace');git(donor,'push','-q','origin','+HEAD:'+ref)
            if two:
                r.start(r.y)
                if mode=='two':size.append(refuse(r,Path(str(mark)+f.b),r.y))
            if mode in ['restart','peerstop']:r.stop(w);r.start(w)
            first=None; firstboth=None
            while now()-start<60:
                if fault.exists() and now()-start>=6:fault.unlink()
                if first is None and r.one('select count(*) from imports'):first=round(now()-start,3)
                if two and firstboth is None and r.one('select count(distinct worktree_id) from import_rekeys')==2:firstboth=round(now()-start,3)
                sleep(.04 if now()-start<10 else .28)
            rows=[(int(at)-epoch0,k,int(err)) for at,k,err in (l.split() for l in log.read_text().splitlines())];rows=[row for row in rows if row[0]<60000];window=[i for i in rows if i[0]>=0];
            line=[at for at,k,fail in window if k=='line'];errors=[at for at,k,fail in rows if fail];
            print('MATRIX',json.dumps(dict(v=v,m=mode,before=before,writer=size,cache=cache,first=first,both=firstboth,imports=r.Q('select substr(file_hash,1,10) from imports'),want=wanted,states=[len(r.states(z)) for z in r.ws],runs=r.one('select count(*) from runs'),proofs=r.Q('select refused,count(*) from import_rekeys group by refused'),calls=len(window),cmd=Counter(k for _,k,_ in window),failed=len(errors),fail_ms=errors[:3]+errors[-2:],lines=line[:4]+line[-2:],notes=r.Q("select substr(value,-320) from meta where key like 'notes.%'"))),flush=True)
        finally:r.__exit__()

def one(p):
    try:trial(p)
    except Exception:print('FIXTURE',p,traceback.format_exc(),flush=True)
if __name__=='__main__':
    modes=['merge-base','line','ls-tree','missing','damage','fetch','walk','ls-remote','initialfetch','delete','replace','restart','peer','two','peerstop','deletekeep','replacekeep','badref']
    with ProcessPoolExecutor(5) as pool:list(pool.map(one,[(v,m) for m in modes for v in (['head','base'] if m in ['merge-base','line','ls-tree','fetch','initialfetch','two','peerstop','peer','restart','walk','ls-remote','delete'] else ['head'])]))
