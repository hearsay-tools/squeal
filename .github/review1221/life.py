import read as r,sys,time,json,subprocess as sp,concurrent.futures as cf
from read import sq,put,sql,wait,git,hook,body,rows
T='t.test.mjs'; U='u.test.mjs'; names=('left.mjs','right.mjs','other.mjs','signal.txt',T)
def see(t,label,more=False):
 print('CUT',label,t.name);rows(label)
 for name in names:
  for w in [False,True]:
   code,j=sq(t,'status',*(['--wait=10000'] if w else []),name,'--json');s=j.get('selection',{});print('VER',label,t.name,name,w,code,s.get('complete'),s.get('reason'),[(x['path'],x['state'],x.get('verdict')) for x in s.get('testFiles',[])])
 code,j=sq(t,'impact',*names[:-1],'--json');print('MAP',label,t.name,code,j.get('stale'),[(x['path'],[y['path'] for y in x['tests']]) for x in j.get('named',[])])
 code,j=sq(t,'why',T+' > works','--json');print('WHY',label,t.name,code,j.get('check'),str(j.get('knownState'))[:360]);
 if more:
  hook(t,'post-tool-batch');hook(t,'session-start');sq(t,'run','tests','left.mjs','--wait=10000');sq(t,'run','--all','--wait=12000');rows(label+'-checkpoint')
def touch(t,label):put(t,U,"test('u',()=>{});//"+label+t.name);wait(t,U)
def peers():
 r.make(3,'peer');a,b,c=r.A,r.B,r.C
 put(a,'left.mjs',"export default 'bad'");put(b,'right.mjs',"export default 'good'");git(b,'add','.');git(b,'commit','-qm','right')
 for t in (a,b,c):sq(t,'start');wait(t,T)
 touch(a,'peer');see(a,'initial',True)
 put(c,T,body('right'));put(c,'right.mjs',"export default 'good'");touch(a,'overlap');wait(c,T);touch(a,'after');see(a,'edit');see(c,'edited-peer')
 (c/T).unlink();touch(c,'gone');touch(a,'withdraw');see(a,'withdraw')
 git(b,'switch','-q','-c','same','main');wait(b,T);touch(a,'switch1');see(a,'switch1');git(b,'switch','-q','b');wait(b,T);touch(a,'switch2');see(a,'switch2')
 sq(b,'stop');git(a,'worktree','remove','--force',str(b));git(a,'worktree','prune');touch(a,'remove');see(a,'remove')
 git(a,'worktree','add','-q',str(b),'b');r.modules(b);put(b,T,body('other'));sq(b,'start');wait(b,T);touch(a,'reused');see(a,'reused')
 for t in (a,b,c):sq(t,'stop')
 for t in (a,b):sq(t,'start');wait(t,T)
 touch(a,'restart');see(a,'restart');put(a,'left.mjs',"export default 'good'");wait(a,'left.mjs');see(a,'recovery');put(a,'left.mjs',"export default 'bad'; //new");wait(a,'left.mjs');see(a,'regress')
 for t in (a,b):sq(t,'stop')
def mixed():
 r.make(3,'mix');a,b,c=r.A,r.B,r.C;pin=r.cmd;host=r.env.pop('SQUEAL_RUNNER_HOST')
 for i in range(3):
  if i==1:r.cmd=['node',r.D/'stable/dist/cli/squeal.mjs'];r.env.pop('SQUEAL_RUNNER_HOST')
  else:r.cmd=pin;r.env['SQUEAL_RUNNER_HOST']=host
  for t in (a,b,c):
   put(t,T,(t/T).read_text()+f'//stage{i}\n');sq(t,'start');wait(t,T)
  for t in (a,b,c):touch(t,str(i));see(t,'stage'+str(i))
  for t in (a,b,c):sq(t,'stop')
  print('INTEGRITY',i,sql('pragma quick_check'))
def null():
 r.make(3,'null');a,b,c=r.A,r.B,r.C
 for t in (a,b,c):sq(t,'start');wait(t,T)
 touch(a,'n');see(a,'null',True)
 for k in range(3):
  put(a,T,body('left',k==1)+'//'+str(k));wait(a,T);put(c,T,body('other',k==1)+'//'+str(k));wait(c,T);touch(a,'round'+str(k));see(a,'key'+str(k))
 for t in (a,b,c):sq(t,'stop')
def manual():
 r.make(2,'manual');a,b=r.A,r.B
 for t,x in [(a,'left'),(b,'other')]:
  put(t,T,body(x,True));obj=json.loads((t/'squeal.config.json').read_text());obj['checks']=[dict(name='oncall',runner='vitest',tests=[T],at='manual'),dict(name='auto',runner='vitest',tests=[U,'v.test.mjs'],at='edit')];put(t,'squeal.config.json',json.dumps(obj));sq(t,'start');sq(t,'run','oncall','--wait=10000');wait(t,T)
 touch(a,'manual');see(a,'manual');sq(a,'impact','left.mjs','other.mjs','--group','oncall=edit','--json');sq(a,'run','oncall','left.mjs','--wait=5000')
 for t in (a,b):sq(t,'stop')
for fn in ([manual,null] if r.side=="stable" else [peers,null,mixed,manual]):fn()
