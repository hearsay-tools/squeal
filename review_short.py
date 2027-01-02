import os, json, sqlite3, time, subprocess as sp, re, ctypes, traceback, uuid, contextlib
from pathlib import Path
T=Path(os.environ['TMPDIR']); HOST=Path.cwd()/'plugins/claude-code/dist/cli/squeal.mjs'
now=time.monotonic
# Include detached daemons, reaped children and all threads, but not other jobs or this script.
assert ctypes.CDLL(None).prctl(36,1,0,0,0)==0

def cpu():
    pids={}
    for path in Path('/proc').glob('[0-9]*/stat'):
        try: s=path.read_text().rsplit(')',1)[1].split()
        except OSError: continue
        pids[int(path.parent.name)]=(int(s[1]),sum(map(int,s[11:15])))
    def ours(p):
        while p in pids:
            if p==os.getpid():return True
            p=pids[p][0]
        return False
    return (sum(ns for p,(parent,ns) in pids.items() if ours(parent)) + sum(map(int,Path('/proc/self/stat').read_text().rsplit(')',1)[1].split()[13:15])))/os.sysconf('SC_CLK_TCK')

def pause(until):time.sleep(max(0,until-now()))

def case(name,source,delay,probe=False):
    code=f"import v from './{source}.mjs';" if source else 'const v=2;'
    return f"""import test from 'node:test';import fs from 'node:fs';{code}
test('review_{name}',async()=>{{if(!process.env.PLAIN){{fs.appendFileSync('../began',`${{Date.now()}} {name} ${{v}}\\n`);await new Promise(r=>setTimeout(r,{delay}))}}if(v<0 && {str(probe).lower()})throw Error('wrong sign')}});"""

class Scene:
    def __init__(self,label,num):
        self.label=label;self.top=T/f's{num}'; self.pkg=T/label; self.cmd=str(self.pkg/'bin/squeal'); self.a=self.top/'a'; self.a.mkdir(parents=True)
        self.roots=[self.a];self.sid={};self.alerts=[]
        for name in ['home','tmp','run']:(self.top/name).mkdir(mode=0o700)
        self.env=dict(HOME=str(self.top/'home'),TMPDIR=str(self.top/'tmp'),XDG_RUNTIME_DIR=str(self.top/'run'),PATH=os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1')
        if label!='stable':self.env.update(SQUEAL_RUNNER_HOST=str(HOST))
        self.db=self.a/'.git/squeal/store.sqlite';self.log=self.top/'began';self.log.touch()
        self.make()
    def run(self,t,*cmd,extra={},body=None,ok=True):
        out=sp.run(cmd,input=body,text=True,cwd=t,env=self.env|extra,capture_output=True,timeout=140)
        if ok and out.returncode:raise ValueError((cmd[:4],out.returncode,out.stdout[-600:],out.stderr[-600:]))
        return out.stdout+'\n'+out.stderr
    def make(self):
        t=self.a
        (t/'package.json').write_text('{"name":"scenes","type":"module"}')
        (t/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],runner=dict(tierSize=4),coverage=dict(enabled=False),lint=dict(enabled=False),baseline=dict(onStart='lookup-then-run-missing'))))
        for p in ['red','blue']:(t/(p+'.mjs')).write_text('export default 1;')
        for i in range(1008):
            tag='red' if i==0 else 'blue' if i==20 else f'p{i:04}'
            src='red' if i<20 else 'blue' if i<40 else None
            delay=40 if i%20<4 else 1200 if i%20<15 else 2600
            (t/(tag+'.test.mjs')).write_text(case(tag,src,delay if src else 0,i in [0,20]))
        self.run(t,'git','init','-qb','main');self.run(t,'git','add','.')
        self.run(t,'git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','seed')
    def sql(self,q,*args):
        with contextlib.closing(sqlite3.connect(self.db.as_uri()+'?mode=ro',uri=True,timeout=5)) as db:return db.execute(q,args).fetchall()
    def status(self,t):
        return self.sql("select count(*),count(k.key),sum(k.pending is not null),sum(s.validity='current'),sum(s.outcome='fail') from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.project=k.project and c.test_path=k.path and c.kind='test' left join known_states s on s.worktree_id=w.id and s.check_id=c.id where w.root=?",str(t))[0]
    def hook(self,t,begin=False):
        event='SessionStart' if begin else 'PostToolBatch'; name='session-start' if begin else 'post-tool-batch'
        data=dict(cwd=str(t),session_id=self.sid[t],hook_event_name=event)
        if begin:data.update(source='startup')
        else:data.update(tool_calls=[dict(tool_name='Read',tool_use_id=str(uuid.uuid4()),tool_input=dict(file_path=str(t/'red.mjs')))])
        cmd=['node','--disable-warning=ExperimentalWarning',str(self.pkg/f'dist/{name}.mjs')] if self.label=='stable' else [self.cmd,'hook','claude-code',name]
        answer=self.run(t,*cmd,extra=dict(CLAUDE_PLUGIN_ROOT=str(self.pkg),CLAUDE_PROJECT_DIR=str(t)),body=json.dumps(data)).replace('\\n','\n')
        lines=re.findall(r'^\s*(FAIL|PASS)\s+(.*review_\w+.*)$',answer,re.M)
        if begin or lines:print('hook',self.label,t.name,event,answer[:600])
        self.alerts.extend((t.name,x) for x,y in lines)
    def start(self,t):
        print('start',self.label,t.name,self.run(t,self.cmd,'start')[:300]); self.sid[t]=str(uuid.uuid4())
        self.hook(t,True);self.settle(t,270);self.hook(t)
    def settle(self,t,limit=90):
        start=now(); target=len(list(t.glob('*.test.mjs')))
        for _ in range(limit):
            time.sleep(1)
            status=self.status(t)
            if status==(target,target,0,target,0):break
        print('settle',self.label,t.name,round(now()-start,1),status)
        if status!=(target,target,0,target,0):print('INCOMPLETE',self.run(t,self.cmd,'status',ok=False)[:1200])
        return status
    def check(self,t):
        files={f.name for f in t.glob('*.test.mjs')}
        rows=self.sql("""select k.path,c.kind,s.outcome,s.validity,r.outcome from test_file_keys k join worktrees w on w.id=k.worktree_id left join checks c on c.test_path=k.path and c.project=k.project left join known_states s on s.worktree_id=k.worktree_id and s.check_id=c.id left join results r on r.check_id=c.id and r.key=k.key where w.root=?""",str(t))
        extra=self.sql("select c.test_path from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id where s.validity='current' and w.root=?",str(t))
        plain=self.run(t,'node','--test','--test-isolation=none','--test-reporter=tap',*sorted(files),extra={'PLAIN':'1'})
        passed={p+'.test.mjs' for p in re.findall(r'^ok \d+ - review_(\w+)',plain,re.M)}
        missing=files-{f for f,k,*_ in rows if k=='test'};gone={f for f, in extra}-files
        bad=[r for r in rows if r[0] not in passed or r[2:]!=('pass','current','pass')]
        print('FRESH',self.label,t.name,len(files),len(passed),len(rows),'missing',list(missing)[:5],'gone',list(gone)[:5],'bad',len(bad),bad[:5],plain[-180:])
        if files!=passed or gone or missing or bad:errors.append(('compare',self.label,t.name))
    def edit(self,t,s,v):
        put=self.top/'put';put.write_text(f'export default {v};');put.replace(t/(s+'.mjs'))
    def perf(self,period,count):
        t=self.a; n=len(self.log.read_text().splitlines());start=now();since=int(time.time()*1000);c0=cpu();seen=[]
        early=[]
        for i in range(count):
            edited=int(time.time()*1000)
            self.edit(t,'red',period*100+i+42)
            pause(start+(i+1)*period if period else start+2)
            early.append(self.sql("""select count(distinct k.path) from test_file_keys k join worktrees w on w.id=k.worktree_id join checks c on c.project=k.project and c.test_path=k.path and c.kind='test' join known_states s on s.worktree_id=w.id and s.check_id=c.id join results r on r.check_id=c.id and r.key=k.key where w.root=? and s.validity='current' and r.recorded_at>=? and (k.path='red.test.mjs' or (k.path between 'p0001.test.mjs' and 'p0019.test.mjs'))""",str(t),edited)[0][0])
            seen.append(self.sql("select count(*) from results r join checks c on c.id=r.check_id where c.kind='test' and r.recorded_at>=?",since)[0][0])
        self.settle(t);c1=cpu();m=len(self.log.read_text().splitlines());time.sleep(6);c2=cpu()
        print('PERF',self.label,period,count,'cpu/edit',round((c1-c0)/count,3),'starts/edit',(m-n)/count,'answers (cumulative)',seen,'current readers by deadline',early,'total',sum(early),'idle cpu',round(c2-c1,2),'extra starts',len(self.log.read_text().splitlines())-m,'open',self.sql('select count(*) from runs where ended_at is null'))
    def scene(self,period,j):
        t=self.a;self.alerts=[];start=now();since=int(time.time()*1000)
        for i in range(8):
            self.edit(t,'red',(-1 if 1<=i<=4 else 1)*(period*1000+i+7))
            if i==2:(t/f'p{j:04}.test.mjs').write_text(case(f'p{j:04}',None,0))
            if i==3:(t/f'p{10+j:04}.test.mjs').rename(self.top/f'removed{j}')
            if i==4:(t/f'added{j}.test.mjs').write_text(case(f'added{j}','red',100))
            if i==6:(t/f'p{14+j:04}.test.mjs').rename(t/f'moved{j}.test.mjs');(t/f'moved{j}.test.mjs').write_text(case(f'moved{j}','red',150))
            for k in range(1,period+1):
                pause(start+i*period+k-.25);self.hook(t)
            print('tick',period,i,round(now()-start,2),self.status(t));pause(start+(i+1)*period)
        self.settle(t);self.hook(t);time.sleep(2);self.hook(t)
        transitions=self.sql("select c.test_path,t.from_outcome,t.to_outcome,t.revision from transitions t join checks c on c.id=t.check_id where c.kind='test' and t.at>=?",since)
        print('SCENE',period,self.alerts,transitions[:12]);self.check(t)
        if self.alerts!=[('a','FAIL'),('a','PASS')]:errors.append(('delivery',period))
    def pair(self):
        b=self.top/'b';self.run(self.a,'git','worktree','add','-qb','side',str(b),'HEAD');self.roots.append(b);self.start(b);self.alerts=[];start=now()
        for i in range(10):
            for j,t in enumerate(self.roots):self.edit(t,['red','blue'][(i+j)%2],(300+i+j*50)*(-1 if i in (2,4) else 1))
            for k in range(1,6):
                pause(start+5*i+k-.3)
                for t in self.roots:self.hook(t)
            pause(start+5*(i+1))
        for t in self.roots:self.settle(t);self.hook(t);self.check(t);self.hook(t)
        print('PAIR',self.alerts)
    def stop(self):
        for t in self.roots:print('stop',self.run(t,self.cmd,'stop',ok=False)[:200])

errors=[]
for num,label in enumerate(['BASE','MERGE','stable']):
    s=Scene(label,num)
    try:
        s.start(s.a);s.perf(0,1);s.perf(10,6);s.check(s.a)
        if label=='MERGE':
            s.scene(10,1)
    except Exception:
        errors.append(('setup or execution',label));traceback.print_exc()
    finally:s.stop()
print('errors',errors)
assert not errors
