import os,subprocess as sp,sys,signal,ctypes,json,time,re,threading,traceback,statistics
from pathlib import Path as P
from concurrent.futures import ThreadPoolExecutor
now=time.monotonic
sleep=time.sleep
src=P.cwd()
bin=src/'rust/target/debug/squeal'
side=sys.argv[1]
tmp=P(os.environ['TMPDIR'])/side
tmp.mkdir(mode=0o700)
print('PIN',side,sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),sp.check_output([bin,'--version'],text=True).strip())
cmds=['status','status --json','status a.test.mjs','why a','failures','why a --json','failures --json','status a.test.mjs --json']
others=['start','setup --check','setup --check --json','lint','lint --json','code','code --json','checks']
lead='the daemon has not stored its pass over the latest edits'
def deny():
    s=ctypes.CDLL('libseccomp.so.2');s.seccomp_init.restype=ctypes.c_void_p
    c=ctypes.c_void_p(s.seccomp_init(0x7fff0000))
    assert c and s.seccomp_rule_add(c,0x50018,s.seccomp_syscall_resolve_name(b'inotify_init1'),0)==0
    assert s.seccomp_load(c)==0
class Repo:
 def __init__(self,name,wrap=False,limited=False,lint=False):
    self.name=name; h=self.h=tmp/name;h.mkdir(mode=0o700);r=self.r=h/'r';r.mkdir(); self.log=h/'trace';self.mood('ok')
    paths=os.environ['PATH']
    if wrap:
        g=h/'git'
        g.write_text('''#!/bin/sh
case " $* " in
 *" status "*)
   p=${0%/*}; read -r m < "$p/mode"
   if [ "$m" != ok ]; then
     echo "$(date +%s.%N) $m $$ $*" >> "$p/trace"
     if [ "$m" = bad ]; then exit 128; fi
     sleep "$m"
   fi;;
esac
exec /usr/bin/git "$@"
''');g.chmod(0o755);paths=str(h)+':'+paths
    self.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=paths,GIT_NO_REPLACE_OBJECTS='1')
    self.git('init -qb main');self.git('config user.name Test');self.git('config user.email test@example.org')
    (r/'package.json').write_text('{}');(r/'.gitignore').write_text('node_modules/\n');config={'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':True}}
    if lint: config['lint']={'enabled':True,'tools':['eslint'],'include':['**/*.mjs']}
    (r/'squeal.config.json').write_text(json.dumps(config));self.write('');self.git('add .'); self.git('commit -qm init')
    c,o,d=self.run('start',pre=deny if limited else None);print('START',name,c,d,o[:360]);assert c==0
    self.write(' ');c,o,d=self.run('status --wait 20000 a.test.mjs');print('STORED',name,c,d,o[:310]);assert c==0,o
    sleep(.4)
 def git(self,s):sp.run(['/usr/bin/git',*s.split()],cwd=self.r,env=self.env,check=True)
 def mood(self,v):
    (self.h/'new').write_text(str(v)+'\n');(self.h/'new').replace(self.h/'mode')
 def write(self,body): (self.r/'a.test.mjs').write_text("import test from 'node:test';test('a',()=>{"+body+"});\n")
 def broken(self):self.write("throw Error('broken')")
 def run(self,s,payload='',pre=None):
    t=now()
    try:
        p=sp.run([bin,*s.split()],cwd=self.r,env=self.env,input=payload,text=True,capture_output=True,timeout=32,preexec_fn=pre)
        return p.returncode,p.stdout if p.stdout else p.stderr,round(1000*(now()-t))
    except sp.TimeoutExpired:return 124,'TIMEOUT',32000
 def stop(self):self.mood('ok');print('STOP',self.name,self.run('stop')[:1])
 def hook(self,k,s='demo',h='claude-code'):
    event={'session-start':'SessionStart','post-tool-use':'PostToolUse','post-tool-batch':'PostToolBatch','stop':'Stop'}[k]
    return self.run('hook '+h+' '+k,json.dumps(dict(cwd=str(self.r),session_id=s,hook_event_name=event,source='startup',tool_name='Read',tool_input={'file_path':str(self.r/'a.test.mjs')})))
 def pid(self):
    for path in P('/proc').glob('[0-9]*/cmdline'):
        try:args=path.read_bytes().split(b'\0')
        except OSError:continue
        if b'--serve-live-inherited' in args and bytes(self.r/'.git') in args:return int(path.parent.name)
    raise Exception('no pid')

def desc(cmd,r):
    c,o,d=r
    if '--json' in cmd:
        try:
            j=json.loads(o);z=j.get('selection',j);count=j.get('counts',{}).get('current');v=re.findall(r'"validity": "([^"]+)"',o);return f"{c}:{z.get('result','-')}/{z.get('reason','-')}/{count}/{'+'.join(sorted(set(v)))}"
        except Exception:return f'{c}:BADJSON'+o[:100]
    return str(c)+':'+('N' if lead in o else 'n' if 'no verdict' in o.lower() else '-')+('C' if re.search(r', current|file current|files current|: 1 pass',o) else '-')+('F' if 'broken' in o or 'FAIL, current' in o else '-')
def batch(p,commands=cmds):
    with ThreadPoolExecutor(12) as pool:return list(pool.map(p.run,commands))
def show(tag,commands,data):
    for a,r in zip(commands,data):
        c,o,d=r;print('DETAIL',tag,a,desc(a,r),d,(o[:420] if '--json' not in a else ' '.join(x.strip() for x in o.splitlines() if re.search('"(current|unknown|validity|result|reason|available|found|code|revision|outcome)":',x))[:520]).replace('\n','|'))
def series(ticks,seconds):
    for i in range(ticks):
        sleep(max(0,start+i*seconds-now()));yield i

def slow(length):
    p=Repo('s'+str(length),True)
    try:
        wall=time.time();t=now();p.mood(length);p.broken();samples=[]
        with ThreadPoolExecutor(80) as pool:
            for i in range(length*2+16):
                sleep(max(0,t+i*.5+.15-now()))
                if i==length*2+1:p.mood('ok')
                samples.append((round(now()-t,3),[pool.submit(p.run,a) for a in cmds]))
                if i>length*2 and samples[-2][1][2].done() and samples[-2][1][2].result()[0]==1:break
        print('TRACE',length,[(round(float(z.split()[0])-wall,3),z.split()[1],z.split()[3:6]) for z in p.log.read_text().splitlines()][:35] if p.log.exists() else 'MISSING')
        for dt,fs in samples:
            rows=[f.result() for f in fs];print('TICK',length,dt,*[desc(a,r) for a,r in zip(cmds,rows)],'ms',*[r[2] for r in rows])
            if dt<.4 or 1<dt<1.5 or 5.5<dt<6 or dt==samples[-1][0]:show(str(length)+'@'+str(dt),cmds,rows)
        show('restored',cmds,batch(p))
    finally:p.stop()

def normal():
    p=Repo('real')
    try:
        def measure(title,n,step,action=lambda i:None):
            start=now();rows=[]
            for i in range(n):
                sleep(max(0,start+i*step-now()));action(i);at=now()-start;c,o,d=p.run('status');rows.append((round(at,3),c,d,'No verdict' in o,o[:200]))
            print('NORMAL',title,n,'sec',round(now()-start,3),'alerts/errors',[r for r in rows if r[3] or r[1]],'ms',min(r[2] for r in rows),statistics.median(r[2] for r in rows),max(r[2] for r in rows),'last',rows[-1][-1].replace('\n','|'))
        p.git('branch other');measure('edits',40,.07,lambda i:p.write('/*'+str(i)+'*/'))
        for name,action in [('commit',['/usr/bin/git','commit','-qam','next']),('switch',['/usr/bin/git','switch','other']),('install',['pnpm','install','--ignore-scripts'])]:
            sub=sp.Popen(action,cwd=p.r,env=dict(os.environ, HOME=str(p.h),TMPDIR=str(p.h)),stdout=sp.PIPE,stderr=sp.STDOUT,text=True)
            measure(name,24,.10);output=sub.communicate(timeout=35)[0];print('ACTION',name,sub.returncode,output[:260])
        sleep(3);measure('idle',41,.25);show('idle',cmds,batch(p))
    finally:p.stop()

def hooks():
    p=Repo('hooks',True,lint=True)
    try:
        for mode in ['quiet','slow','back']:
            if mode=='slow':p.mood(20);p.broken();sleep(1.35)
            if mode=='back':p.mood('ok');print('RESUME',p.run('status --wait 20000 a.test.mjs'));sleep(.65)
            t=now()
            with ThreadPoolExecutor(12) as pool:
                reads=others+['status','status --json','status --wait 1400 --json']
                fs=[pool.submit(p.run,a) for a in reads]
                for h,k in [('claude-code','post-tool-batch'),('codex','post-tool-use')]:
                    if mode!='back':
                        c,o,d=p.hook('session-start',mode,h);print('SESSION',mode,h,c,d,o[:825]);
                    for i in range(5):
                        c,o,d=p.hook(k,'slow' if mode=='back' else mode,h);print('HOOK',mode,h,i,c,d,len(o),'noVerdict',lead in o,'broken','broken' in o,o[:350]);sleep(.045)
                show(mode,reads,[f.result() for f in fs]);print('window',mode,now()-t)
    finally:p.stop()

def neighbor(what):
    p=Repo(what,what=='bad',what=='limited');pid=None
    try:
        if what=='gone':p.stop()
        if what=='hang':pid=p.pid();os.kill(pid,signal.SIGSTOP)
        if what=='bad':p.mood('bad')
        p.broken();sleep(1.3 if what!='limited' else .05);show(what,cmds,batch(p))
        if what=='bad':print('BADTRACE',p.log.read_text()[:350]);p.mood('ok')
        if pid:os.kill(pid,signal.SIGCONT);pid=None
        if what!='gone':print('FINAL',what,p.run('status --wait 20000 a.test.mjs'))
    finally:
        if pid:os.kill(pid,signal.SIGCONT)
        p.stop()
errors=[]
for f,args in [(slow,[5]),(slow,[20]),(normal,[]),(hooks,[])]+[(neighbor,[n]) for n in ('gone','hang','bad','limited')]:
    try:f(*args)
    except Exception:errors.append((f.__name__,args));traceback.print_exc()
print('ERRORS',errors);sys.exit(bool(errors))
