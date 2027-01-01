import f
from f import *
def race(v,seq):
    r=Clone(v,v+'race'+str(seq),False);bindir=r.dir/'bin';bindir.mkdir();cmd=bindir/'git';log=r.dir/'trace'; mark=r.dir/'mark'
    old=f.env['PATH'];f.env['PATH']=str(bindir)+':'+old
    cmd.write_text(f'''#!/bin/sh
case "$1" in
   rev-list|fetch|ls-tree|ls-remote) echo "$(date +%s%3N) $1" >> {log};;
esac
if [ "$1" = ls-tree ] && [ -d {r.store.parent}/exports ] && [ ! -f {mark} ]; then
    touch {mark}
    sleep 0.12
fi
exec /usr/bin/git "$@"
''');cmd.chmod(0o755)
    try:
        w=r.x;r.start(w);wait(mark.exists);r.db=sqlite3.connect(r.store,timeout=4,isolation_level=None)
        project=f.ci[0][name(38)]['project'];print('f38',f.ci[0][name(38)])
        # Sibling write simulation: each commit adds a file that has learned
        # one name. Do not write to any result, import or comparison table.
        t=now(); start=time.time();count=0
        while now()-t<.53:
            r.db.execute('BEGIN IMMEDIATE')
            for k in ['observed','observedDirect','observedModules']:
                key=k+'.'+project; row=r.Q('select value from meta where key=?',key)
                data=json.loads(row[0][0]) if row else {}
                data[f'sibling{count}.test.mjs']=[f'd{count}.mjs']
                r.db.execute('insert or replace into meta values(?,?)',(key,json.dumps(data,separators=(',',':'))))
            count+=1;sleep(.032);r.db.execute('COMMIT');sleep(.003)
        def evidence():
            return [r.one('select count(*) from imports'),r.one('select count(*) from runs'),len(r.states(w)),r.Q("select substr(value,-330) from meta where key like 'notes.%'")]
        sleep(2);print('RACE2',v,seq,count,evidence());sleep(13)
        print('RACE15',v,seq,evidence(),[(int(at)-round(start*1000),k) for at,k in (l.split() for l in log.read_text().splitlines())]);print('STATUS',v,r.status(w).get('testFileCounts'))
    finally:
        r.__exit__();f.env['PATH']=old
if __name__=='__main__':
    with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
        make(Path(d),True)
        for n in range(2):
            for v in ('base','head'):
                try:race(v,n)
                except Exception: traceback.print_exc()
        try:
            with Clone('base','smoke') as r: print('BASESMOKE',len(r.states(r.x)),len(r.states(r.y)))
        except Exception: traceback.print_exc()
