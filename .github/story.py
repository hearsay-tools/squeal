from w import *
import concurrent.futures as cf,traceback
A='test/target.test.mjs'
class Case(World):
 def __init__(s,mode):
  s.mode=mode
  super().__init__('chain'+mode,{'test/second.test.mjs':T+"it('other',()=>{});",'.node-version':'26.13.0\n'},dict(baseline=dict(onStart='lookup-then-run-missing'),runner=dict(hostIdleMinutes=20),complexity=dict(enabled=False)),dict(planning='local' if mode=='solo' else 'remote',whenLost='local' if mode=='fallback' else 'not-run',environmentMode='match-local'))
  (s.b/'with-git').touch();s.body('seed',False);s.g('add','.');s.g('commit','-qm','seed');s.start()
 def body(s,label,red):
  s.put(A,T+"import fs from 'node:fs';it('target',()=>{fs.readFileSync('.git/config');"+f"const here=process.cwd()==='{s.trees[0]}';if(!here)fs.writeFileSync('{s.b}/pid',String(process.ppid));fs.appendFileSync('{s.b}/ran',(here?'here':'there')+'-{label}\\n');"+("if(!here)throw Error('RED263');" if red else '')+"});")
 def cut(s,mode,label):
  s.machine(mode);pid=int((s.b/'pid').read_text());d=Path('/proc')/str(pid);cmd=(d/'cmdline').read_bytes();assert b'runner-host' in cmd and ((d/'cwd').resolve().is_relative_to(s.b) or str(s.b).encode() in cmd);os.kill(pid,signal.SIGKILL);s.body(label,True)
 def count(s):
  rows=lambda p:(s.b/p).read_text().splitlines() if (s.b/p).exists() else []
  return (sum(' status ' in (' '+l+' ') for l in rows('git.log')),len(rows('ssh.log')),len(rows('trees')),len(rows('ran')))
 def note(s,label,action=None,delay=0):
  b=s.count();t=time.time();a=action() if action else None;time.sleep(delay);after=s.count();delta=[x-y for x,y in zip(after,b)];raw=s.sq('status','--json')[1]; obj=json.loads(raw);remote=obj.get('remote');runs=(s.b/'ran').read_text().splitlines() if after[3] else []
  log('CHAIN',s.mode,label,round(time.time()-t,2),'looks,ssh calls,hosts,test executions',delta,'runs',runs[b[3]:],remote,obj.get('testFileCounts'),a, 'times', s.looks(t)[:12]);return a
 def ask(s,label):
  def ask():
   c,out,e,_=s.sq('status','--json','--wait','15000',A); d=json.loads(out); sel=d['selection'];assert sel==d['wait'] and c==sel['code'];return c,sel['result'],sel.get('reason'),[x.get('reason') for x in sel.get('testFiles',[])]
  return s.note(label,ask)
 def play(s):
  try:
   if s.ask('initial')[0]!=0 or not (s.b/'pid').exists():s.dump();raise RuntimeError('no initial pass there')
   for i,mode in enumerate(['refused','lost','lost']):
    p=str(i)+'-'+mode+'-';s.note(p+'cut',lambda:s.cut(mode,p),5);s.note(p+'idle',delay=92)
    s.note(p+'edit',lambda:s.body(p+'edit',True),3)
    s.note(p+'install',lambda:s.put('node_modules/.package-lock.json',json.dumps({'lockfileVersion':3,'name':p,'packages':{}})),4)
    s.note(p+'retry',lambda:s.sq('retry',A)[:3],3)
    for j in range(3):s.ask(p+'wait'+str(j))
    if i==2:
     s.machine('refused');s.ask('return-refusing');s.ask('still-refusing');s.note('refusing-idle',delay=92);s.ask('refusing-again')
    s.machine('ok');s.note(p+'repair-retry',lambda:s.sq('retry',A)[:3],1);v=s.ask(p+'after-retry')
    if v[0]!=1:
     s.note(p+'repair-edit',lambda:s.body(p+'red-repair',True),2);v=s.ask(p+'after-edit')
    if v[0]!=1:
     s.note(p+'explicit',lambda:s.sq('run','tests','--wait','17000',A)[:2]);s.ask(p+'after-explicit')
    s.body(p+'fixed',False);s.ask(p+'after-fix');s.note(p+'recovered-idle',delay=92 if i==2 else 1)
  except Exception:traceback.print_exc();s.dump();raise
  finally:log(s.mode,s.sq('stop')[:2])
with cf.ThreadPoolExecutor(3) as pool:list(pool.map(lambda m:Case(m).play(),['solo','remote','fallback']))
