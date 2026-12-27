"""Branch return, restart, inward/outward links and inherited edit after unanswered Write."""
import json,os,shutil,time,traceback
os.environ['REVIEW_FUNCTIONS_ONLY']='1'
from bash_series import World,emit,OUT,states,packet
original=World.start
SECRET='OUTSIDE_CONTENT_MUST_NEVER_APPEAR_1042'
def prepared(w,*args,**kw):
 if not getattr(w,'prepared',False):
  w.prepared=True;r=w.roots[0]
  (w.top/'outside.mjs').write_text(SECRET)
  (r/'inside.mjs').write_text("export default 1;")
  if w.label=='links':
   (r/'link.mjs').symlink_to('inside.mjs');w.git(r,'add','.');w.git(r,'commit','-qm','inside link')
  if w.label=='checkout':
   d=r/'switch';d.mkdir()
   for i in range(2500):(d/f'f{i}.txt').write_text('a')
   w.git(r,'add','.');w.git(r,'commit','-qm','branch a');w.git(r,'branch','a');w.git(r,'checkout','-qb','b')
   for i in range(2500):(d/f'f{i}.txt').write_text('b')
   w.git(r,'add','.');w.git(r,'commit','-qm','branch b');w.git(r,'checkout','-q','a')
 return original(w,*args,**kw)
World.start=prepared
errors=[];results=[]
def one(w,n,value,tool='Bash'):
 r=w.roots[0];old=next(x[3] for x in states(w) if x[0]=='ROOT_0_active');want='fail' if value=='bad' else 'pass';transition='PASS -> FAIL' if value=='bad' else 'FAIL -> PASS'
 (r/'dep0.mjs').write_text(f'export default {json.dumps(value)}; // step{n}\n');start=time.monotonic()
 first=packet(w,'Write',str(n),start)
 by=time.monotonic()+60
 while time.monotonic()<by:
  rows=states(w);a=next(x for x in rows if x[0]=='ROOT_0_active')
  if a[1:3]==(want,'current') and a[3]!=old and a[4] is None:break
  time.sleep(.025)
 else:raise AssertionError(('NO_CURRENT',rows))
 assert w.plain(r)['ROOT_0_active']==want
 hooks=[first]+[packet(w,tool,str(n),start)]
 assert sum(h['text'].count(transition) for h in hooks)==1,('OWED_NOT_ONCE',hooks)
 # This sequence deliberately follows an unanswered Write with Read in its own case.
 quiet=packet(w,tool,str(n)+'quiet',start);stop=packet(w,None,str(n),start,'stop')
 for h in hooks+[quiet,stop]:
  assert SECRET not in h['text'],('OUTSIDE_CONTENT',h)
  assert not ('No result for dep0.mjs' in h['text']),('COVERED_MARKED_UNCOVERED',h)
 assert transition not in quiet['text'] and transition not in stop['text'],('DUPLICATE',quiet,stop)
 emit('control-phase',cell=w.label,step=n,want=want,tool=tool,hooks=hooks,quiet=quiet,stop=stop,states=rows)
 results.append(dict(cell=w.label,step=n,want=want))
for cell in ['checkout','links','write-then-read']:
 w=None
 try:
  w=World('base','node',1,cell);r=w.roots[0]
  if cell=='checkout':
   for n,(branch,v) in enumerate([('b','bad'),('a','good'),('b','bad'),('a','good')]):
    w.git(r,'checkout','-q',branch)
    if n==2:w.restart()
    one(w,n,v)
  elif cell=='links':
   for n,(target,v) in enumerate([(str(w.top/'outside.mjs'),'bad'),('inside.mjs','good'),(str(w.top/'outside.mjs'),'bad'),('inside.mjs','good')]):
    (r/'link.mjs').unlink();(r/'link.mjs').symlink_to(target)
    if n==2:w.restart()
    one(w,n,v)
  else:
   one(w,0,'bad','Read');one(w,1,'good','Read')
 except BaseException as e:
  err=dict(cell=cell,error=repr(e),trace=traceback.format_exc());errors.append(err);emit('control-error',**err)
 finally:
  if w:
   logs=w.roots[0]/'.git/squeal/logs'
   if logs.exists():shutil.copytree(logs,w.out/'hook-traces',dirs_exist_ok=True)
   w.close()
(OUT/'controls-summary.json').write_text(json.dumps(dict(results=results,errors=errors,planned=10),indent=2))
raise SystemExit(bool(errors) or len(results)!=10)
