import json, os, signal, subprocess as sub, time, sqlite3, traceback
from pathlib import Path as P
T=P(os.environ['TMPDIR']); N=[T/'bins/head']; S=['node',P.cwd()/'stable/plugins/claude-code/dist/cli/squeal.mjs']
def sample(kind):
    h=T/kind; r=h/'r'; r.mkdir(parents=True); (r/'node_modules').mkdir(); (h/'tmp').mkdir()
    env=dict(SQUEAL_RUNNER_HOST=str(P.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'),PATH=os.environ['PATH'],HOME=str(h),TMPDIR=str(h/'tmp'),XDG_RUNTIME_DIR=str(h),GIT_NO_REPLACE_OBJECTS='1')
    def call(bin,*args,quiet=False):
        c=sub.run([*bin,*args],text=True,capture_output=True,env=env,cwd=r,timeout=45)
        if not quiet or c.returncode: print(kind,bin[0],args,c.returncode,c.stdout[:650],c.stderr[:400])
        if c.returncode: raise Exception(c.stdout[-1500:])
        return c.stdout
    def edit(f,t):
        (h/'new').write_text(t); (h/'new').replace(r/f)
    def snap(label,want):
        v=json.loads(call(N,'status','--json',quiet=True)); text=call(N,'status')
        now='"runningNow"' in json.dumps(v); line='runs now' in text
        print('SNAP',label,now,line,v.get('daemon'),v.get('testFilesByPhase'),v.get('outstanding'))
        assert now==line==want
    def until(f):
        end=time.monotonic()+15
        while not f():
            if time.monotonic()>end: raise ValueError(call(N,'status'))
            time.sleep(.05)
    call(['git'],'init','-q')
    edit('squeal.config.json',json.dumps({'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'nodeTest':[{'name':'app','include':['**/*.test.mjs']}]}))
    fast="import test from 'node:test';test('fast',()=>{});"
    edit('a.test.mjs',fast); edit('own.test.mjs',fast)
    call(['git'],'add','.'); call(['git'],'-c','user.name=x','-c','user.email=x@example.org','commit','-qm','test')
    cmd=N
    try:
        call(N,'start'); call(N,'status','--wait=20000','own.test.mjs','a.test.mjs')
        if kind=='stable':
            call(N,'stop'); cmd=S; call(S,'start'); call(S,'status','--wait','20000','own.test.mjs','a.test.mjs')
        edit('a.test.mjs',"import test from 'node:test';import fs from 'node:fs';test('slow',async()=>{fs.writeFileSync('../began','');for(let i=0;i<1400&&!fs.existsSync('../end');i++)await new Promise(r=>setTimeout(r,25));});")
        until(lambda:(h/'began').exists()); edit('own.test.mjs',fast+'//2')
        until(lambda:json.loads(call(N,'status','--json',quiet=True)).get('testFilesByPhase',{}).get('queued')==1)
        snap(kind+'-live',cmd==N)
        if kind=='kill':
            ids=[]
            for path in P('/proc').glob('[0-9]*/cmdline'):
                try: argv=path.read_bytes().split(b'\0')
                except OSError: continue
                if b'--serve-live-inherited' in argv and bytes(r/'.git') in argv: ids.append(int(path.parent.name))
            pid,=ids; os.kill(pid,signal.SIGKILL); time.sleep(.1); snap('after-kill',False)
        elif kind=='stop':
            call(N,'stop'); snap('after-stop',False)
        else:
            (h/'end').touch(); call(S,'status','--wait','20000','own.test.mjs','a.test.mjs'); call(S,'stop'); snap('after-stable',False)
        with sqlite3.connect(f'file:{r}/.git/squeal/store.sqlite?mode=ro',uri=True) as db: print('STORE',kind,db.execute('pragma integrity_check').fetchall(),db.execute('select path,pending from test_file_keys').fetchall())
    finally:
        (h/'end').touch(); sub.run([*cmd,'stop'],env=env,cwd=r,timeout=30)
red=0
for k in ['stop','kill','stable']:
    try: sample(k)
    except Exception: traceback.print_exc(); red+=1
raise SystemExit(red)
