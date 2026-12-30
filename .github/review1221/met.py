import read as r,json,sys,subprocess as sp,contextlib,collections,time,os,statistics
from read import put,git,body,modules,sql,Path
T='t.test.mjs'; U='u.test.mjs'; V='v.test.mjs'; tick=os.sysconf('SC_CLK_TCK')
def cli(t,*args):
 p=sp.run([*r.cmd,*args],cwd=t,env=r.env,capture_output=True,text=True,timeout=40)
 if p.returncode!=0:print('ERROR',t.name,args,p.returncode,p.stdout[:240],p.stderr[:220]);raise ValueError(args)
 if '--json' in args:return json.loads(p.stdout)['selection']
 print('CALL',t.name,args,p.returncode,p.stdout[:120])
def stat(d):
 s=(d/'stat').read_text();f=s[s.rindex(')')+2:].split();io=dict(l.split(': ') for l in (d/'io').read_text().splitlines());return int(f[11])+int(f[12]),int(io['wchar']),int(io['write_bytes'])
def snapshot():
 data={}
 for d in Path('/proc').iterdir():
  with contextlib.suppress(OSError):
   if d.name.isdigit() and (d/'exe').resolve()==r.cmd[0]:
    data['all',d.name]=stat(d)
    for t in (d/'task').iterdir():
     with contextlib.suppress(OSError):
      name=(t/'comm').read_text().strip()
      if name.startswith(('engine','writer')):data[name,t.name]=stat(t)
 return data
def rows():return sql('''select t.path,substr(w.root,-1),t.updated_at,length(t.closure_paths),substr(p.key,1,8),p.revision,substr(t.closure_paths,-72) from test_files t left join worktrees w on w.id=t.updated_by left join test_file_keys p on p.worktree_id=t.updated_by and p.project=t.project and p.path=t.path order by 1''')
r.make(3,'cost');a=r.A;trees=[a,r.B,r.C,r.H/'d',r.H/'e']
for t in trees[3:]:git(a,'worktree','add','-qb',t.name,str(t));modules(t)
for i,t in enumerate(trees):
 put(t,T,body('left' if i%2==0 else 'right')+'//'+t.name);put(t,'right.mjs',"export default 'good'; //"+t.name);put(t,V,"import './"+('right' if i%2==0 else 'left')+".mjs';test('pad',()=>{});//"+t.name);git(t,'add','.');git(t,'commit','-qm',t.name);cli(t,'warmup');cli(t,'status','--wait=10000',T,U,V,'--json');print('INITIAL',t.name,rows())
assert sum(x[3] for x in rows())>4<<20
start=snapshot();print('START',start);begin=time.monotonic();times=[];changes=[];was=rows();i=0
while i<180:
 due=begin+i
 if time.monotonic()<due:time.sleep(due-time.monotonic())
 t=trees[i%5];tic=time.monotonic();put(t,U,"test('u',()=>{});//"+str(i));s=cli(t,'status','--wait=8000',U,'--json');elapsed=time.monotonic()-tic;times.append(round(elapsed*1000));new=rows();changes.append([y[0] for x,y in zip(was,new) if x[1:3]!=y[1:3]]);was=new
 print('EDIT',i,t.name,times[-1],s['code'],s['complete'],s['verdict']['revision'],changes[-1]);
 if i%30==0:print('ROW',i,new)
 i+=1
 if time.monotonic()-begin>180:break
if time.monotonic()<begin+180:time.sleep(begin+180-time.monotonic())
end=snapshot();print('END',time.monotonic()-begin,end);print('ROW end',rows());counts=collections.defaultdict(lambda:[0,0,0]);
for (name,tid),a0 in start.items():
 if (name,tid) not in end:print('LOST',name,tid);continue
 key='engine' if name.startswith('engine') else name
 for j,(x,y) in enumerate(zip(a0,end[name,tid])):counts[key][j]+=y-x
print('RESULT',sys.argv[1:],i,{k:[v[0]/tick,v[1]/1e6,v[2]/1e6] for k,v in counts.items()},'ms p50 p95 max',statistics.median(times),sorted(times)[int(len(times)*.95)],max(times),'changes',collections.Counter(z for y in changes for z in y))
for t in trees:cli(t,'stop')
