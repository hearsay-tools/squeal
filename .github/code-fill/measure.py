import os,time,subprocess as sp,sys,json,sqlite3,signal,hashlib
from pathlib import Path as P
from summary import report
src=P.cwd();temp=P(os.environ['TMPDIR']); t=time.time

def fixture(root,n):
    root.mkdir();(root/'node_modules').mkdir();(root/'src').mkdir();(root/'tests').mkdir()
    (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['tests/*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':True}}))
    (root/'.gitignore').write_text('node_modules\n');(root/'package.json').write_text('{"type":"module"}')
    for i in range(n):
        for j in range(3):
            body=f'import {{f as dep}} from "./m{i}_{j-1}.mjs";\n' if j else ''
            body+=f'export function f(x) {{return x ? {"dep(x)" if j else i} : {i+1};}}\n'
            body+=''.join(f'export function g{k}(x) {{return x > {k} ? f(x) : {i};}}\n' for k in range(4))
            (root/f'src/m{i}_{j}.mjs').write_text(body)
        (root/f'tests/c{i}.test.mjs').write_text(f'import test from "node:test"; import {{f}} from "../src/m{i}_2.mjs"; test("ok{i}",()=>f(1));\n')
    for args in [['init','-q'],['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:sp.run(['git',*args],cwd=root,check=True)
def snap(g):
    def read(name,q):
        try:
            db=sqlite3.connect((g/name).as_uri()+'?mode=ro',uri=True,timeout=.05)
            try:return db.execute(q).fetchone()
            finally:db.close()
        except sqlite3.Error:return None
    a=read('code.sqlite',"select exists(select 1 from meta where key glob 'pass:*'),exists(select 1 from states where length(worktree_id)>16),exists(select 1 from files where length(worktree_id)>16),exists(select 1 from counts)")
    b=read('store.sqlite','select count(*) from test_file_keys')
    return a,b

def one(seq,kind,n,trace=True):
    print('ROUND',seq,kind,n,trace,flush=True)
    base=temp/f'p{seq}';base.mkdir();root=base/'r';fixture(root,n);g=root/'.git/squeal'
    (temp/'tx-files').write_text(''); (temp/'tx').write_text(''); log=base/'sys';output=base/'stdout'
    exe=['node','--disable-warning=ExperimentalWarning',str(src/'stable/plugins/claude-code/dist/cli/squeal.mjs')] if kind=='s' else [str(src/'rust/target/release/squeal')]
    env=dict(PATH=os.environ['PATH'],HOME=str(base),TMPDIR=str(base),XDG_RUNTIME_DIR=str(base),GIT_NO_REPLACE_OBJECTS='1');base.chmod(0o700)
    def run(*args):return sp.run([*exe,*args],cwd=root,env=env,capture_output=True,text=True,timeout=45)
    print('version',run('--version').stdout.strip())
    tracing=['strace','-I','1','-ff','--seccomp-bpf','-qq','-ttt','-yy','-s','0','-e','trace=pwrite64,fsync,fdatasync,ftruncate','-o',str(log)] if trace else []
    start=t(); handle=output.open('w');cmd=sp.Popen([*tracing,*exe,'start'],cwd=root,env=env,stdout=handle,stderr=handle)
    events={};last=None
    def mark(k):events.setdefault(k,round(t()-start,3))
    try:
        while t()<start+140:
            a,b=snap(g);last=a,b
            if a and a[3]:mark('first_count')
            if a and a[0]:mark('first_complexity')
            if b and b[0]>=n:mark('tests_listed')
            if a and a[0] and not a[1] and not a[2] and b and b[0]>=n:mark('ready');break
            if (t()>start+10 and not a) or (n<100 and t()>start+25):break
            time.sleep(.15)
        print('TIMES',events,'last',last,'output',output.read_text()[:400],flush=True)
        time.sleep(2.5);cut=t()
        if 'ready' not in events:
            print('DIAG',run('status').stdout[:700],run('status').stderr[:500]);raise Exception('not ready')
        prog='''import sqlite3,sys,json
c=sqlite3.connect(sys.argv[1],uri=True)
print('TABLES', {x[0]:c.execute('select count(*) from '+x[0]).fetchone()[0] for x in c.execute("select name from sqlite_master where type='table'")})
print('PAGES',dict(c.execute('select name,sum(pgsize) from dbstat group by name')))
print('COUNT_WIDTH',c.execute('select sum(length(functions)),sum(length(errors)) from counts').fetchone())'''
        sp.run(['python3','-c',prog,(g/'code.sqlite').as_uri()+'?mode=ro'],check=True)
        print('pre-edit direct SQL observer', (temp/'tx-files').read_text()[-240:]);edit=t();f=root/'tests/c0.test.mjs';f.write_text(f.read_text()+'// edited\n')
        while t()<edit+40:
            db=sqlite3.connect((g/'store.sqlite').as_uri()+'?mode=ro',uri=True)
            ok=db.execute('select exists(select 1 from results)').fetchone()[0];db.close()
            if ok:mark('first_test');break
            time.sleep(.1)
        print('TEST',events.get('first_test'),'edit_to_test',round(t()-edit,3),flush=True)
    finally:
        stop=run('stop','--until-start');print('stop',stop.returncode,stop.stderr[:200]);handle.close();time.sleep(.4)
        if trace and cmd.poll() is None:cmd.send_signal(signal.SIGINT)
        cmd.wait(timeout=12)
    print('stable direct file writes',sum(int(line.split()[0]) for line in (temp/'tx-files').read_text().splitlines()))
    if trace:
        with log.open('w') as stream:sp.run(['strace-log-merge',str(log)],stdout=stream,check=True)
        report(temp,cut,log)
    print('OK',seq,kind,n,flush=True)
for i,k in enumerate(sys.argv[2]):
    try:one(i,k,int(sys.argv[1]),len(sys.argv)==3)
    except Exception:
        import traceback
        traceback.print_exc()
        print('ERROR',i,k)
        for path in [temp/'tx',temp/f'p{i}'/'sys']:
            if path.exists():print(path.name,path.read_text()[:350])
