import os,sys,subprocess as sp,threading,time,json,re,contextlib,uuid,statistics,collections
from pathlib import Path
from time import sleep,monotonic as now
import run,project
T=Path(os.environ['TMPDIR'])
mode=sys.argv[1]
single=mode=='cpu'; delivery=oversize=False
N=2500 if single else 2300
project.FILES=N;project.TESTS=17 if single else 19
project.BROKEN=f'f{N-1:03}'; project.TITLE='only input review'
source='src/only.mjs'; subject='test/'+project.BROKEN+'.test.mjs'
class Case(run.Check):
 def __init__(self,label):
    super().__init__(label,T/label,T/('probe-'+label))
    self.root=self.p.trees[0]
    self.p.trees=[self.p.base/f'w{i+1}' for i in range(1 if single else 5)]
    self.sessions={t:str(uuid.uuid4()) for t in self.p.trees}
    self.acts=[];self.over=threading.Event();self.mem=[];self.daemon=None
    self.p.donor=self.root
    self.p.write();root=self.root
    if single:
        for i in range(1000):
            with open(root/f'test/f{i:03}.test.mjs','a') as f:f.write("it('extra',()=>{});\n")
    (root/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':False},'lint':{'enabled':False}}))
    (root/'vitest.config.mjs').write_text('export default { test: { include: ["test/*.test.mjs"], isolate:false, maxWorkers: 3 } };\n')
    sp.run(['pnpm','install','--ignore-scripts','--no-frozen-lockfile'],cwd=root,check=True,timeout=100)
    self.p.git(root,'init','-q','-b','main');self.p.git(root,'add','.');self.p.git(root,'commit','-qm','tests')
    for t in self.p.trees[1:]:
        self.p.git(root,'worktree','add','-qb',t.name,t);self.p.packages(t)
    self.launch()
 def launch(self):
    self.daemon=sp.Popen([*self.p.squeal,'daemon',str(self.root)],cwd=self.root,env=self.p.env)
    self.pid=Path('/proc')/str(self.daemon.pid)
    for _ in range(120):
        assert self.daemon.poll() is None,'daemon failed to start'
        if self.p.listed(self.state/'store.sqlite')>=N:break
        sleep(.5)
    assert self.p.listed(self.state/'store.sqlite')>=N
 def start(self):
    root=self.root
    print('FIXTURE',self.label,self.p.sq(root,'run','--all','--wait','180000',ok=False,wait=200)[:420])
    for t in self.p.trees[1:]:print('START',t.name,self.p.sq(t,'start')[:100]);sleep(.35)
    def counts():return self.sql('store',"select worktree_id,count(*) from known_states where validity='current' and outcome='pass' group by 1")
    for k in range(130):
        rows=counts()
        if len(rows)==len(self.p.trees) and min(v for _,v in rows)>=46000:break
        if k==28:
            for t in self.p.trees[1:]:
                done=self.sql('store',"select count(*) from known_states where validity='current' and worktree_id in (select id from worktrees where root=?)",str(t))
                if done[0][0]<46000: print('FILL',t.name,self.p.sq(t,'run','--all','--wait','100000',ok=False,wait=120)[:100])
        sleep(.5)
    print('KNOWN',self.label,rows)
    assert len(rows)==len(self.p.trees) and min(v for _,v in rows)>=46000, rows
    assert self.daemon.poll() is None
    self.ids=dict(self.sql('store','select id,root from worktrees'))
    threading.Thread(target=self.sample_loop,daemon=True).start()
    for t in self.p.trees:self.hook(t,'SessionStart',source='startup');self.look(t,source)
    sleep(2)
    assert all(v==46000 for _,v in rows),rows
 def sample_loop(self):
    while not self.over.wait(.04):
        with contextlib.suppress(OSError,IndexError,TypeError):self.mem.append((now(),round(int(re.search(r'RssAnon:\s+(\d+)',(self.pid/'status').read_text())[1])*1024/1e6,2)))
 def cpu(self):
    assert self.daemon.poll() is None
    stat=(self.pid/'stat').read_text().rsplit(')',1)[1].split()
    return round((int(stat[11])+int(stat[12]))*1000/os.sysconf('SC_CLK_TCK'))
 def hook(self,t,event,**data):
    name={'SessionStart':'session-start','PostToolBatch':'post-tool-batch','PreToolUse':'pre-tool-use','Stop':'stop'}[event]
    data |= dict(cwd=str(t),session_id=self.sessions[t],hook_event_name=event)
    since=now();proc=sp.run([*self.p.squeal,'hook','claude-code',name],cwd=t,env=dict(self.p.env,CLAUDE_PLUGIN_ROOT=str(self.package),CLAUDE_PROJECT_DIR=str(t)),input=json.dumps(data),capture_output=True,timeout=8,text=True)
    elapsed=round(1000*(now()-since),2)
    text=(proc.stdout+'\n'+proc.stderr).replace('\\n','\n').replace('\\"','"').strip()
    self.acts.append((event,elapsed,proc.returncode))
    if text and (delivery or event=='Stop' or proc.returncode):print('RAW',self.label,t.name,event,elapsed,proc.returncode,repr(text[:550]))
    self.heard+=[(self.sessions[t],t.name,*m) for m in run.HEAD.findall(text)]
    return text
 def stop(self,t):return self.hook(t,'Stop',stop_hook_active=False,last_assistant_message='ok')
 def window(self,name,n,gap,fn):
    pos=len(self.acts);start=now();a=self.cpu()
    for i in range(n):
        if fn:fn(i)
        sleep(max(0,start+(i+1)*gap-now()))
    if fn:sleep(1)
    ms=self.cpu()-a;dt=now()-start;acts=self.acts[pos:];mb=[m for t,m in self.mem if t>=start]
    print('METRIC',self.label,name,'elapsed',round(dt,2),'n',n,'ms',ms,'ms/round',round(ms/n,2),'MB(min,peak,last)',min(mb),max(mb),mb[-1],'hooks',len(acts),'longest',max([x[1] for x in acts] or [0]),'rcs',dict(collections.Counter(x[2] for x in acts)))
    if not fn:self.idle=ms/dt
    else:print('NET',self.label,name,round((ms-self.idle*dt)/n,2))
 def measure(self):
    trees=self.p.trees
    def save(i):
        t=trees[i%len(trees)]
        self.edit(t,source,(t/source).read_text(),f'export const only = 1; // {i}\n');sleep(.36);self.look(t,source);sleep(.36);self.look(t,source)
    def look(i):
        for t in trees:self.look(t,source)
    self.window('rest',1,12,None)
    self.window('saves',10 if not oversize else 3,2,save)
    sleep(2)
    self.window('read',20,1,look)
    self.window('stop',len(trees),1.6,lambda i:self.stop(trees[i]))
    print('END',self.label,'heard',self.heard,'final',self.sql('store','select validity,outcome,count(*) from known_states group by 1,2'))
 def row(self):
    rows=self.sql('store',"select k.revision,substr(k.key,1,8),k.pending,s.validity,s.outcome,s.observed_at from test_file_keys k join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id where k.path=? and c.full_name like '%only input review%'",subject)
    assert len(rows)==1,rows
    return rows[0]
 def runs(self):
    return self.sql('store',"select count(*),max(ended_at) from runs where end_state='completed' and instr(test_files,?)>0",subject)[0]
 def one(self,num):
    a=self.cpu();old=self.row();other=self.runs();text=(self.root/source).read_text()
    self.edit(self.root,source,text,'export const only = 1; // %d\n'%num)
    for i in range(180):
        row=self.row();latest=self.runs()
        if row[0]>old[0] and row[1] and row[1]!=old[1] and row[2:5]==(None,'current','pass') and row[5]!=old[5] and latest!=other:break
        sleep(.1)
    else:
        print('UNSETTLED',self.label,num,old,row,other,latest,self.sql('store','select revision,end_state,substr(test_files,1,160) from runs order by started_at desc limit 4'));raise AssertionError()
    dt=now()-self.saved;sleep(max(0,2.1-dt))
    print('SAVE',self.label,num,row,'completed',latest,'dt',round(dt,3),'cpu',self.cpu()-a)
 def series(self):
    for window in range(3):
        self.one(1000+window);sleep(1)
        n=self.runs();start=now();a=self.cpu()
        for i in range(6):self.one(window*6+i)
        sleep(.7);b=self.cpu()
        print('WINDOW',self.label,window,'before',a,'after',b,'elapsed',round(now()-start,2),'ms/save',round((b-a)/6,2),'runs',n,self.runs())
    print('END',self.label,'heard',self.heard,'final',self.sql('store','select validity,outcome,count(*) from known_states group by 1,2'))
    assert not self.heard and all(a[2]==0 for a in self.acts)
 def shutdown(self):
    for t in self.p.trees[::-1]:self.p.sq(t,'stop',ok=False,wait=20)
    self.daemon.wait(timeout=45)
 def close(self):
    self.over.set()
    try:self.shutdown()
    except sp.TimeoutExpired:print("FINAL stop timed out",self.label)
for label in ['base','head']:
    case=Case(label)
    try:
        case.start()
        if single:case.series()
        else:case.measure()
    finally:case.close()
