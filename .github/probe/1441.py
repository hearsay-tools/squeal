import os, sys, json, fcntl, signal, subprocess as sp, socket, sqlite3, threading, time, tempfile, select, struct, traceback
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
cli=Path('rust/target/debug/squeal').resolve()
home=Path(tempfile.mkdtemp(dir=os.environ['TMPDIR']))
root=home/'repo'; root.mkdir(); (root/'node_modules').mkdir()
env={'HOME':str(home),'TMPDIR':str(home),'XDG_RUNTIME_DIR':str(home),'PATH':os.environ['PATH']}
def cmd(*args,at=root):
    p=sp.run(args,cwd=at,env=env,capture_output=True,timeout=12)
    if p.returncode: raise RuntimeError((args,p.returncode,p.stdout[-300:],p.stderr[-300:]))
    return p.stdout
cmd('git','init','-q')
(root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False},'env':{'allowlist':['NODE_ENV']}}))
(root/'x.test.mjs').write_text("import test from 'node:test'; test('pass',()=>{});")
cmd('git','add','.')
cmd('git','-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
start='session-start'; prompt='user-prompt-submit'; tool='post-tool-use'; end='session-end'
changed={'NODE_ENV':'production'}
longenv=dict(changed,PLUGIN_ROOT='/'+'menu/'*230)
def hook(s,event=start,out=sp.PIPE,extra=changed,at=root):
    data={'cwd':'.','hook_event_name':{start:'SessionStart',prompt:'UserPromptSubmit',tool:'PostToolUse',end:'SessionEnd'}[event],'session_id':s,'source':'startup','prompt':'hello'}
    t=time.monotonic()
    p=sp.Popen([cli,'hook','codex',event],cwd=at,env=env|extra,stdin=sp.PIPE,stdout=out,stderr=sp.PIPE)
    p.stdin.write(json.dumps(data).encode());p.stdin.close();p.stdin=None
    p.tag=(s,event);p.when=t;return p
def done(p,show=True):
    out,err=p.communicate(timeout=6); out=out or b''
    if show: print('HOOK',*p.tag,'exit',p.returncode,'ms',round(1000*(time.monotonic()-p.when)),'bytes',len(out),'output',out.decode()[:310],'err',err[:100])
    return out
def call(*a,**kw): return done(hook(*a,**kw))
def closed(*a,**kw):
    r,w=os.pipe();os.close(r)
    p=hook(*a,out=w,**kw);os.close(w);done(p)
def block(*a,**kw):
    r,w=os.pipe();size=fcntl.fcntl(w,fcntl.F_SETPIPE_SZ,4096);assert os.write(w,b'x'*size)==size
    p=hook(*a,out=w,**kw);os.close(w);return r,p
def marks(kind):return {p:p.read_bytes().hex() for p in (home/'squeal').glob('*.'+kind)}
def marked(p,kind,old):
    by=time.monotonic()+2
    while time.monotonic()<by and p.poll() is None:
        m=marks(kind)
        for path,val in m.items():
            if len(val)==32 and old.get(path)!=val:
                time.sleep(.025); print('PENDING',*p.tag,kind,val,'alive',p.poll() is None,'ms',round(1000*(time.monotonic()-p.when)))
                return path
        time.sleep(.002)
    raise RuntimeError(('no new mark',kind,old,marks(kind),done(p)))
def pair(s,e1,e2,**kw):
    bar=threading.Barrier(2)
    def one(e): bar.wait(); return call(s,e,**kw)
    with ThreadPoolExecutor(2) as pool: a,b=pool.map(one,[e1,e2])
    print('PAIR',s,'nonempty',int(bool(a))+int(bool(b)))

def differs():
    closed('before'); call('before');call('before')
    # First 512-byte chunk fills a page slot; the next poll waits for the reader.
    r,w=os.pipe();fcntl.fcntl(w,fcntl.F_SETPIPE_SZ,4096)
    p=hook('partial',out=w,extra=longenv);os.close(w)
    if select.select([r],[],[],1)[0]:
        part=os.read(r,16);print('PREFIX',part,'alive',p.poll() is None)
    os.close(r);done(p);call('partial',extra=longenv);call('partial',extra=longenv)
    pair('both',start,start);call('both')
    pair('prompt',start,prompt);call('prompt')
    old=marks('differs'); r,p=block('blocked');marked(p,'differs',old)
    call('blocked',prompt);call('blocked');os.close(r);done(p);call('blocked');call('blocked')
    old=marks('differs'); r,p=block('killed');marked(p,'differs',old)
    p.kill();done(p);os.close(r);call('killed')
    old=marks('differs');r,p=block('reopen');m=marked(p,'differs',old)
    call('reopen',end,extra={});print('END mark',m.exists());call('reopen');print('NEW mark',m.exists());os.close(r);done(p);print('LATE mark',m.exists());call('reopen')
    db=sqlite3.connect(root/'.git/squeal/store.sqlite',timeout=5);db.execute('BEGIN IMMEDIATE')
    try:
        closed('busy');call('readbusy');call('readbusy',prompt)
    finally: db.rollback();db.close()
    call('busy');call('busy')

def other(sock):
    # Like lifecycle/other_version.rs: only the version greeting. No writes to waiter marks.
    lifetime=(root/'.git/squeal/daemon-lifetime.lock').open('rb');fcntl.flock(lifetime,fcntl.LOCK_EX|fcntl.LOCK_NB)
    for mark in (root/'.git/squeal/locks').glob('*.stopped'): mark.rename(mark.with_suffix('.paused'))
    version=['a']; clone=sock.stem[len('squeal-'):]
    listener=socket.socket(socket.AF_UNIX);listener.bind(str(sock));sock.chmod(0o600);listener.listen()
    def greet():
        while True:
            c,_=listener.accept()
            with c:
                b=json.dumps([1,'0.2.0-beta.1',clone,version[0]*32,'ready'],separators=(',',':')).encode()
                try:c.sendall(struct.pack('>I',len(b))+b)
                except BrokenPipeError:pass
    threading.Thread(target=greet,daemon=True).start()
    kw={'extra':{}}
    old=marks('other'); r,p=block('change',**kw);m=marked(p,'other',old)
    version[0]='b'
    b=call('change',tool,**kw);print('B MARK',m.read_bytes().hex(),'A alive',p.poll() is None)
    os.close(r);done(p);print('AFTER FAILED A',m.read_bytes().hex() if m.exists() else 'absent')
    c=call('change',tool,**kw);print('REPEATED B',bool(b and b==c));call('change',tool,**kw)
    closed('unread',**kw);call('unread',tool,**kw);call('unread',**kw)
    pair('first',start,prompt,**kw);call('first',tool,**kw)
    pair('same',start,tool,**kw);call('same',tool,**kw)
    old=marks('other'); r,p=block('overlap',**kw);marked(p,'other',old)
    call('overlap',tool,**kw);os.close(r);done(p);call('overlap',tool,**kw);call('overlap',tool,**kw)

    def drain(fd):
        data=b''
        while more:=os.read(fd,4096):data+=more
        os.close(fd); assert data.startswith(b'x'*4096)
        return data[4096:]
    for first,second in [(start,tool),(tool,start)]:
        for mode in ('closed','full','slow','timeout','closedSecond','fullSecond','slowSecond','replace','empty','remove','emptyClaim','replaceClaim','removeClaim','killed','switch'):
            s=first+mode
            print('CASE',s)
            if mode=='closed':
                closed(s,first,**kw);call(s,second,**kw);call(s,second,**kw);continue
            if mode.endswith('Second'):
                call(s,first,**kw)
                if mode=='closedSecond':closed(s,second,**kw)
                else:
                    r,p=block(s,second,**kw);time.sleep(.07)
                    if mode=='slowSecond':print('SECOND bytes',len(drain(r)))
                    else:os.close(r)
                    done(p)
                call(s,second,**kw);continue
            old=marks('other');r,p=block(s,first,**kw);m=marked(p,'other',old);a=m.stat().st_ino
            if mode.startswith('replace'):
                q=m.with_suffix('.new');q.write_bytes(m.read_bytes() if mode=='replace' else b'');q.chmod(0o600);q.replace(m)
            elif mode.startswith('empty'):m.write_bytes(b'')
            elif mode.startswith('remove'):m.unlink()
            elif mode=='switch':version[0]='c' if version[0]=='b' else 'b'
            if mode not in ('killed','empty','remove'):
                b=call(s,second,**kw);print('SECOND',len(b),'live',p.poll() is None,'same-inode',m.stat().st_ino==a,'mark',m.read_bytes().hex())
            if mode=='slow':
                time.sleep(.12);print('SLOW bytes',len(drain(r)))
            elif mode=='timeout':p.wait(timeout=4);os.close(r)
            else:
                if mode=='killed':p.kill()
                os.close(r)
            done(p);print('FINAL mark',m.read_bytes().hex() if m.exists() else 'absent')
            print('NEXT',len(call(s,second,**kw)),len(call(s,first,**kw)))

def hangs():
    pids=[]
    for f in Path('/proc').glob('[0-9]*/cmdline'):
        try:args=f.read_bytes().split(b'\0')
        except OSError:continue
        if b'--serve-live-inherited' in args and bytes(root/'.git') in args:pids.append(int(f.parent.name))
    pid,=pids
    for s in ('againbad','hungbad','normal','onlybad','late'):
        call(s,extra={})
    os.kill(pid,signal.SIGSTOP)
    try:
        for s in ('hungbad','onlybad'):closed(s,tool,extra={})
        for s in ('hungbad','againbad','normal'):
            call(s,tool,extra={});call(s,tool,extra={})
        old=marks('hung');r,p=block('late',tool,extra={});marked(p,'hung',old)
    finally:os.kill(pid,signal.SIGCONT)
    call('late',tool,extra={});os.close(r);done(p)
    closed('againbad',tool,extra={})
    for s in ('againbad','hungbad','normal','onlybad','late'):
        call(s,tool,extra={});call(s,tool,extra={})
failed=[]
def attempt(f,*args):
    print('SCENE',f.__name__)
    try:f(*args)
    except Exception: traceback.print_exc();failed.append(f.__name__)
cmd(cli,'start');time.sleep(.5)
sock,=list((home/'squeal').glob('squeal-*.sock'))
try:attempt(differs);attempt(hangs)
finally:cmd(cli,'stop')
time.sleep(.5)
attempt(other,sock)
print('INCOMPLETE',failed)
if failed: sys.exit(1)
