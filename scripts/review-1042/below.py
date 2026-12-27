"""Exact messages on the same rebuilt fixture path and deterministic session."""
import json,os,shutil,time,traceback
os.environ['REVIEW_FUNCTIONS_ONLY']='1'
from bash_series import World,emit,OUT,states
import common
common.uuid.uuid4=lambda:'1042-fixed-session'
allrows={};errors=[]
for leg in ('base','head'):
 w=None
 try:
  shutil.copyfile(common.REPO/'review-1042-bins'/f'{leg}-saved',common.REPO/'review-1042-bins/base-squeal');(common.REPO/'review-1042-bins/base-squeal').chmod(0o755)
  w=World('base','node',1,'below-fixed');r=w.roots[0];rows=[]
  for n in range(4):
   # 10 and 50 ordinary source edits, including filename escapes, all below limits.
   old=next(x[3] for x in states(w) if x[0]=='ROOT_0_active')
   for i in range(10 if n<2 else 50):(r/f'uncovered-{i}.mjs').write_text(f'export default {n};')
   for name in ['quote"comma,.mjs','back\\slash.mjs']:(r/name).write_text('export default 1;')
   val='bad' if n%2==0 else 'good';want='fail' if n%2==0 else 'pass';transition='PASS -> FAIL' if n%2==0 else 'FAIL -> PASS'
   (r/'dep0.mjs').write_text(f'export default {json.dumps(val)}; // same-{n}\n')
   by=time.monotonic()+40
   while time.monotonic()<by:
    a=next(x for x in states(w) if x[0]=='ROOT_0_active')
    if a[1:3]==(want,'current') and a[3]!=old and a[4] is None:break
    time.sleep(.025)
   else:raise AssertionError(('NO_CURRENT',a))
   assert w.plain(r)['ROOT_0_active']==want
   w.settle_all()
   time.sleep(.5) # also allow the inventory owner to finish its publication

   h=w.hook(r,marked=True);q=w.hook(r,marked=False)
   assert h['text'].count(transition)==1 and transition not in q['text'],('NEWS',h,q)
   assert 'No result for dep0.mjs' not in h['text'],h
   rows.extend([h['raw_stdout'],q['raw_stdout']])
  allrows[leg]=rows
 except BaseException as e:
  errors.append(dict(leg=leg,error=repr(e),trace=traceback.format_exc()))
 finally:
  if w:
   w.close();shutil.move(str(w.out),str(OUT/f'below-{leg}'));shutil.rmtree(w.top)
equal=allrows.get('base')==allrows.get('head') and len(allrows.get('base',[]))==8
result=dict(equal_bytes=equal,messages=allrows,errors=errors);(OUT/'below-summary.json').write_text(json.dumps(result,indent=2));emit('below-summary',**result)
raise SystemExit(bool(errors) or not equal)
