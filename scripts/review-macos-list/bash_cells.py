"""Bounded beta234 recovery and real filesystem controls."""
import json,os,pathlib,shutil,time,traceback,subprocess
os.environ['REVIEW_FUNCTIONS_ONLY']='1'
from bash_series import World,emit,OUT,states,packet

original_start=World.start
def prepared(self,*args,**kwargs):
 if not getattr(self,'review_prepared',False):
  self.review_prepared=True;root=self.roots[0]
  if self.label=='link':
   for name in ('outside-a','outside-b'):
    target=self.top/name;target.mkdir();(target/'value').write_text(name)
   (root/'linked').symlink_to(self.top/'outside-a',target_is_directory=True)
   self.git(root,'add','linked');self.git(root,'commit','-qm','tracked outside folder link')
  if self.label=='checkout':
   folder=root/'branch-files';folder.mkdir()
   for n in range(2500):(folder/f'f{n:04d}.txt').write_text('branch-a')
   self.git(root,'add','.');self.git(root,'commit','-qm','branch a');self.git(root,'branch','review-a')
   self.git(root,'checkout','-qb','review-b')
   for n in range(2500):(folder/f'f{n:04d}.txt').write_text('branch-b')
   self.git(root,'add','.');self.git(root,'commit','-qm','branch b');self.git(root,'checkout','-q','review-a')
 return original_start(self,*args,**kwargs)
World.start=prepared
results=[];errors=[]
for cell in ('policy-off','new-session','link','checkout','prompt-control','stop-control'):
 w=None
 try:
  w=World('base','node',1,cell);root=w.roots[0];old=next(r[3] for r in states(w) if r[0]=='ROOT_0_active')
  if cell=='link':
   (root/'linked').unlink();(root/'linked').symlink_to(w.top/'outside-b',target_is_directory=True)
  elif cell=='checkout':w.git(root,'checkout','-q','review-b')
  else:
   folder=root/'bulk';folder.mkdir()
   for n in range(3000):(folder/f'f{n:04d}.txt').write_text('new')
  changed=time.monotonic();(root/'dep0.mjs').write_text("export default 'bad'; // cells\n")
  hooks=[packet(w,'Write','break',changed)]
  by=time.monotonic()+35
  while time.monotonic()<by:
   current=states(w);a=next(r for r in current if r[0]=='ROOT_0_active')
   if a[1:3]==('fail','current') and a[3]!=old and a[4] is None:break
   time.sleep(.025)
  else:raise AssertionError(('NO_CURRENT',current))
  assert w.plain(root)['ROOT_0_active']=='fail'
  for n in range(2):time.sleep(.5);hooks.append(packet(w,'Bash','break',changed))
  recovery=[]
  if cell=='policy-off':
   policy=json.loads((root/'squeal.config.json').read_text());policy['delivery']={'uncoveredEdits':False};(root/'squeal.config.json').write_text(json.dumps(policy))
   for n in range(3):time.sleep(1);recovery.append(packet(w,'Bash','after-policy',changed))
  elif cell=='new-session':
   w.sessions[str(root)]='review-new-'+str(time.time_ns());h=w.hook(root,'session-start');recovery.append(h)
   recovery.append(packet(w,'Bash','new-session',changed))
  # Test prompt first and Stop first in different controls, retaining all texts.
  order=('prompt','stop') if cell=='prompt-control' else ('stop','prompt')
  for action in order:
   if action=='stop':recovery.append(packet(w,None,'recovery',changed,'stop'))
   else:
    payload=dict(cwd=str(root),session_id=w.sessions[str(root)],hook_event_name='UserPromptSubmit',prompt='Continue inspecting the failure.')
    p=subprocess.run([str(w.cli),'hook','claude-code','user-prompt-submit'],cwd=root,env=w.env,input=json.dumps(payload),text=True,capture_output=True,timeout=12)
    row=dict(event='prompt',text=p.stdout,code=p.returncode,stderr=p.stderr,at_ms=(time.monotonic()-changed)*1000,payload=payload);emit('cell-prompt',cell=cell,**row);recovery.append(row)
  row=dict(cell=cell,before=hooks,recovery=recovery,states=current);results.append(row);emit('cell-result',**row)
 except BaseException as e:
  row=dict(cell=cell,error=repr(e),trace=traceback.format_exc());errors.append(row);emit('cell-error',**row)
 finally:
  if w:
   logs=w.roots[0]/'.git/squeal/logs'
   if logs.exists():shutil.copytree(logs,w.out/'hook-traces',dirs_exist_ok=True)
   w.close()
(OUT/'cells-summary.json').write_text(json.dumps(dict(results=results,errors=errors),indent=2))
raise SystemExit(bool(errors) or len(results)!=6)
