import os,sys,subprocess as sp,threading,sqlite3,time,json,re,contextlib
from pathlib import Path
from time import sleep,monotonic as now
import run,project,processes
T=Path(os.environ['TMPDIR'])
messages=sys.argv[1]=='messages'
N=1350 if messages else 2500
project.FILES=N
project.TESTS=2 if messages else 17
project.BROKEN=f'f{N-1:03}'
project.TITLE='only input review'
source='src/only.mjs'
subject='test/'+project.BROKEN+'.test.mjs'

class Review(run.Check):
 def __init__(self,label):
    super().__init__(label,T/'packages'/label,T/label)
    self.root=self.p.trees[0]
    self.p.donor=self.root
    self.p.write()
    root=self.root
    if messages:
        f=root/subject
        f.write_text(f.read_text().replace('() => expect(only).toBe(1)', 'async () => {await new Promise(r=>setTimeout(r,700));expect(only).toBe(1)}'))
    (root/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':False},'lint':{'enabled':False}}))
    (root/'vitest.config.mjs').write_text('export default { test: { include: ["test/*.test.mjs"], isolate:false, maxWorkers: 3 } };\n')
    sp.run(['pnpm','install','--ignore-scripts','--no-frozen-lockfile'],cwd=root,check=True,timeout=100)
    self.p.git(root,'init','-q','-b','main');self.p.git(root,'add','.');self.p.git(root,'commit','-qm','tests')
    self.splits=set(); self.done=threading.Event()
 def start(self):
    root=self.root
    print('START',self.label,self.p.sq(root,'start')[:200])
    for i in range(180):
        if self.p.listed(self.state/'store.sqlite')==N:break
        sleep(.5)
    print('KEYS',self.p.listed(self.state/'store.sqlite'))
    print('FIXTURE',self.p.sq(root,'run','--all','--wait','240000',ok=False,wait=255)[:400])
    current=self.sql('store',"select validity,outcome,count(*) from known_states group by 1,2")
    print('KNOWN',self.label,current)
    assert sum(n for v,o,n in current if v=='current' and o=='pass')>=N*project.TESTS
    self.hook(root,'SessionStart',source='startup')
    self.look(root,source)
    assert not self.heard,self.heard[:4]
    self.pid=self.daemon()
    print('READY',self.label,self.cost(),self.row())
    threading.Thread(target=self.watch,daemon=True).start()
 def daemon(self):
    found=[]
    for path in Path('/proc').glob('[0-9]*/cmdline'):
        with contextlib.suppress(OSError):
            cmd=path.read_bytes().replace(b'\0',b' ').decode(errors='replace')
            if str(self.p.base) in cmd and processes.DAEMON.search(cmd):found.append(path.parent)
    assert len(found)==1,found
    return found[0]
 def cost(self):
    stat=(self.pid/'stat').read_text().rsplit(')',1)[1].split()
    return round((int(stat[11])+int(stat[12]))*1000/os.sysconf('SC_CLK_TCK')),round(int((self.pid/'statm').read_text().split()[1])*os.sysconf('SC_PAGE_SIZE')/1e6,1)
 def watch(self):
    db=sqlite3.connect(f'file:{self.state}/store.sqlite?mode=ro',uri=True,timeout=3)
    while not self.done.wait(.01):
        a,b=db.execute('select (select revision from test_file_keys where path=?),(select revision from test_file_keys where path=?)',(subject,'test/f000.test.mjs')).fetchone()
        if a!=b and (a,b) not in self.splits:
            self.splits.add((a,b));print('SPLIT',self.label,a,b)
    db.close()
 def row(self):
    rows=self.sql('store',"select k.revision,substr(k.key,1,8),k.pending,s.validity,s.outcome,s.observed_at from test_file_keys k join checks c on c.project=k.project and c.test_path=k.path join known_states s on s.check_id=c.id where k.path=? and c.full_name like '%only input review%'",subject)
    assert len(rows)==1,rows
    return rows[0]
 def save(self,num,outcome):
    old=self.row(); text=(self.root/source).read_text(); count=len(self.heard)
    self.edit(self.root,source,text,'export const only = %d; // %d\n'%(1 if outcome=='pass' else 2,num))
    start=self.saved
    last=None; checks=0; settled=None
    while now()-start<20:
        row=self.row()
        current=row[0]>old[0] and row[1] and row[1]!=old[1] and row[2:5]==(None,'current',outcome) and row[5]!=old[5]
        if messages and last!=row:print('OBS',num,round(now()-start,3),row)
        last=row
        if len(self.heard)>count:
            assert current,('early',row,self.heard[count:])
            assert len(self.heard)==count+1,('duplicate',self.heard[count:])
            assert self.heard[-1][2]==outcome.upper() and project.TITLE in self.heard[-1][3],self.heard[-1]
        if current:
            if settled is None:settled=now()
            if not messages:break
            if len(self.heard)>count and now()-settled>1.3:break
        if messages:self.look(self.root,source);checks+=1
        sleep(.14 if messages else .1)
    print('SAVE',self.label,num,old,row,'hooks',checks,'reported',[(round(t-start,3),o,x) for t,_,o,x in self.heard[count:]])
    assert current and len(self.heard)-count==int(messages)
    if not messages:sleep(max(0,2.1-(now()-start)))
 def close(self):
    self.done.set();print('END',self.label,sorted(self.splits),self.hooks)
    self.p.sq(self.root,'stop',ok=False)
    path=self.out/'hooks.txt'
    if path.exists():print(path.read_text()[-3200:])
 def cost_window(self,n):
    self.save(1000+n,'pass');sleep(1)
    a=self.cost();start=now()
    for i in range(6):self.save(n*6+i,'pass')
    sleep(.7)
    b=self.cost()
    print('WINDOW',self.label,n,'before',a,'after',b,'elapsed',round(now()-start,2),'ms/save',round((b[0]-a[0])/6,2))
 def rest(self,n):
    sleep(max(0,50-(now()-self.saved)))
    print('REST',self.label,n,'seconds',round(now()-self.saved,2),'cpu/rSS',self.cost())

cases=[]
try:
    for label in (['head'] if messages else ['base','head']):
        case=Review(label);cases.append(case);case.start()
    if messages:
        for n in range(6):case.save(n,'fail' if n%2==0 else 'pass')
        for i in range(6):case.look(case.root,source);sleep(.3)
        print('TOLD',case.heard)
        assert len(case.heard)==6 and len(case.splits)>0
    else:
        for n in range(3):
            ordered=cases if n%2==0 else cases[::-1]
            for case in ordered:case.cost_window(n)
            for case in ordered:case.rest(n)
        for case in cases:assert len(case.splits)>0
finally:
    for case in cases:case.close()
