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

import collections,shutil
print('trace availability',shutil.which('strace'))
# A second control: keep the normal CLI intact. Trace only each probe client's socket reads in the final diagnostic group.
def one(p,cmd,i,at,trace):
    start=now()-at
    if trace:
        f=p.h/('call'+str(i));s=sp.run(['strace','-qq','-s','4096','-e','trace=recvfrom,sendto,read,write','-o',str(f),bin,*cmd.split()],capture_output=True,env=p.env,cwd=p.r,text=True,timeout=12)
        c,o,d=s.returncode,s.stdout,round((now()-at-start)*1000)
        calls=[]
        for l in f.read_text().splitlines():
            if not l.startswith(('recvfrom(', 'read(')):continue
            if ',false,0]' in l:calls.append('busy')
            elif ',false,' in l and '[1,' in l:calls.append('refused')
            elif ',true,{' in l and '[1,' in l:
                if 'observation' in l:calls.append('stuck' if 'stuck' in l else 'failed' if 'lookFailed' in l else 'other')
                else:calls.append('ok')
        rpc=','.join(calls)
    else:
        c,o,d=p.run(cmd);rpc='-'
    kind=cmd.split()[0];js='--json' in cmd
    if js:
        j=json.loads(o);masked=j.get('result')=='none' and j.get('reason')=='unsynced'
        current=(kind=='why' and j['knownState']['validity']=='current' and j['knownState']['outcome']=='pass') or (kind=='status' and j['counts']['current']>0 and j['revision']==1)
        excerpt={k:j[k] for k in ('revision','result','reason','total','knownState','counts') if k in j}
    else:
        masked=lead in o;current='Known state: PASS, current' in o or ('all 1 test file current' in o and '2 passed' in o);excerpt=o[:285].replace('\n','|')
    return (cmd,'wrong' if current else 'missing' if not masked else 'ok',c,round(start,3),d,rpc,excerpt)
def burst(name,cmdset,trace=False):
    p=Repo(name,True)
    try:
        t=now();w=time.time();p.mood(20);p.broken();rows=[]
        with ThreadPoolExecutor(88) as pool:
            for k in range(16):
                sleep(max(0,t+1.35+.5*k-now()))
                rows.append([pool.submit(one,p,cmd,(k*len(cmdset)+i),t,trace) for i,cmd in enumerate(cmdset)])
            p.mood('ok')
        print('GIT',name,[(round(float(z.split()[0])-w,3),z.split()[1]) for z in p.log.read_text().splitlines()]);examples=collections.Counter()
        for phase in (0,1):
            sets=rows[phase*8:(phase+1)*8];group=[f.result() for s in sets for f in s];print('GROUP',side,name,phase,len(group),min(r[3] for r in group),max(r[3] for r in group),max(r[4] for r in group));
            for cmd in dict.fromkeys(cmdset):
                counts=collections.Counter((v,c) for a,v,c,*_ in group if a==cmd);print('COUNTS',side,name,phase,cmd,dict(counts))
            if trace:print('DIAG',side,name,phase,collections.Counter((r[1],r[5]) for r in group).most_common(10))
            for a,v,c,dt,d,rpc,o in group:
                if examples[phase,a,v]<(2 if v!='ok' else 1):print('EXAMPLE',side,name,phase,a,v,c,dt,d,rpc,str(o)[:420]);examples[phase,a,v]+=1
        print('RECOVERY',name,p.run('status --wait 20000 a.test.mjs'))
    finally:p.stop()
errors=[]
plain=[cmds[i] for i in [0,1,3,4,5,6]]
for n,l,tr in [('q6',plain,False),('q12',plain*2,False),('q24',plain*4,False),('w8',['why a']*8,False),('w24',['why a']*24,False),('wtr',['why a']*24,True)]:
    if tr and not shutil.which('strace'):continue
    try:burst(n,l,tr)
    except Exception:errors.append(n);traceback.print_exc()
print('ERRORS',errors);sys.exit(bool(errors))
