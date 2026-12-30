import json,os,subprocess as sp,statistics as st,resource,time,tempfile,multiprocessing as mp
from pathlib import Path
root=Path(tempfile.mkdtemp(dir=os.environ['RUNNER_TEMP'])); paths=[root/str(i) for i in range(4)]
p=paths[0]; p.mkdir();os.chdir(p)
def git(*args,cwd=None):return sp.check_output(['git',*args],cwd=cwd,timeout=60,stderr=sp.PIPE)
git('init','-q')
def path(i):return Path(f'src/pkg{i%80:02}/dir{i//80%8}/{i}'+('.test.mjs' if i<3000 else '.mjs'))
for i in range(14998):
 f=path(i);f.parent.mkdir(exist_ok=True,parents=True);f.write_text(f'export default {i};\n')
Path('package.json').write_text('{}');Path('.gitignore').write_text('node_modules/\n')
git('add','.');git('-c','user.name=X','-c','user.email=x@example.org','commit','-qm','init')
for q in paths[1:]:git('worktree','add','-q','--detach',q,'HEAD')
for q in paths:(q/'node_modules').mkdir();git('status','--porcelain',cwd=q)
os.environ['GIT_OPTIONAL_LOCKS']='0'
status='status --porcelain=v2 --branch --no-ahead-behind -z --untracked-files=all --ignored=matching --no-renames --ignore-submodules=all'.split()
def cpu():
 u=resource.getrusage(resource.RUSAGE_CHILDREN);return u.ru_utime+u.ru_stime
def series(q,i,bar,queue):
 os.chdir(q);rows=[]
 for b in range(35):
  path(i+b).write_text('export default null;\n');git(*status);bar.wait(30)
  t=time.monotonic_ns();c=cpu();out=git(*status);c=cpu()-c;t=time.monotonic_ns()-t
  if b>=5:rows.append([t/1e6,c*1e3,len(out)])
 queue.put(rows)
allowed=sorted(os.sched_getaffinity(0));print('allowed',allowed,Path('/sys/fs/cgroup/cpu.max').read_text() if Path('/sys/fs/cgroup/cpu.max').exists() else '')
for cores in [4,2]:
 if len(allowed)<cores:continue
 os.sched_setaffinity(0,allowed[:cores]);
 for n in [1,4]:
  for q in paths:git('restore','.',cwd=q);git('status','--porcelain',cwd=q)
  bar=mp.Barrier(n);queue=mp.Queue();ps=[mp.Process(target=series,args=(q,0,bar,queue)) for q in paths[:n]]
  for task in ps:task.start()
  rows=sum([queue.get(timeout=130) for _ in ps],[])
  for task in ps:task.join(10);assert task.exitcode==0
  print('STATUS',cores,n,len(rows),[[round(st.mean(a),3),round(st.median(a),3),round(st.quantiles(a,n=20)[18],3)] for a in zip(*rows)])
