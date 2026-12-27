import json,os,shutil,time,traceback
os.environ['REVIEW_FUNCTIONS_ONLY']='1'
from bash_series import World,emit,OUT,states,packet
results=[];errors=[]
for ending in ['txt','mjs']:
 w=None
 try:
  w=World('base','node',1,'read-large-'+ending);r=w.roots[0];bulk=r/'large';bulk.mkdir()
  for phase,val,want,transition in [('break','bad','fail','PASS -> FAIL'),('fix','good','pass','FAIL -> PASS')]:
   began=time.monotonic();unanswered=packet(w,'Write','before-'+phase,began);assert unanswered['text']=='',unanswered
   old=next(x[3] for x in states(w) if x[0]=='ROOT_0_active')
   for i in range(3000):(bulk/f'f{i}.{ending}').write_text('export default 1; // '+phase)
   (r/'dep0.mjs').write_text(f'export default {json.dumps(val)}; // {ending}-{phase}\n')
   by=time.monotonic()+60
   while time.monotonic()<by:
    rows=states(w);a=next(x for x in rows if x[0]=='ROOT_0_active')
    if a[1:3]==(want,'current') and a[3]!=old and a[4] is None:break
    time.sleep(.025)
   else:raise AssertionError(('NO_CURRENT',rows))
   assert w.plain(r)['ROOT_0_active']==want
   h=packet(w,'Read',phase,began);q=packet(w,'Read',phase+'quiet',began);stop=packet(w,None,phase,began,'stop')
   assert h['text'].count(transition)==1 and 'ROOT_0_active' in h['text'],('NEWS',h)
   assert transition not in q['text'] and transition not in stop['text'],('DUPLICATE',q,stop)
   assert 'No result for dep0.mjs' not in h['text'],('FALSE_UNCOVERED',h)
   row=dict(ending=ending,phase=phase,write=unanswered,read=h,quiet=q,stop=stop,states=rows);results.append(row);emit('read-large-result',**row)
 except BaseException as e:
  row=dict(ending=ending,error=repr(e),trace=traceback.format_exc());errors.append(row);emit('read-large-error',**row)
 finally:
  if w:
   logs=r/'.git/squeal/logs'
   if logs.exists():shutil.copytree(logs,w.out/'hook-traces',dirs_exist_ok=True)
   w.close()
(OUT/'read-large-summary.json').write_text(json.dumps(dict(planned=4,results=results,errors=errors),indent=2))
raise SystemExit(bool(errors) or len(results)!=4)
