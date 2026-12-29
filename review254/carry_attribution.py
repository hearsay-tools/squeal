#!/usr/bin/env python3
import argparse,json,pathlib,time
from attribution import Diagnostic,snapshot,SQL
SQL.extend(["SELECT key,value FROM meta ORDER BY key", "SELECT * FROM worktrees"])
P=pathlib.Path
TARGET={10:'p',14:'q',50:'q',94:'p',98:'p',106:'r',118:'p'}
class Carry(Diagnostic):
 def __init__(self,*args):super().__init__(*args);self.events=[];self.endpoint=None;self.normal=[]
 def state(self,roots):
  statuses=[]
  for root in roots:statuses.append({'root':root.name,**self.call(['status','--json','--full','0.test.mjs','1.test.mjs','2.test.mjs'],root)})
  return {'statuses':statuses,'db':snapshot(self.db)}
 def stop(self,roots,parent):
  active=self.active
  if active and len(roots)>=2:
   # Diagnostic observes0..60s before stopping. Defer actual stop until the
   # next normal event below, preserving original statuses and SQL evidence.
   original=self.active;self.active=False;start=time.monotonic()
   for due in [0,1,3,10,30,60]:
    pause=start+due-time.monotonic()
    if pause>0:time.sleep(pause)
    self.follow.append({'seconds':round(time.monotonic()-start,3),**self.state(roots)})
   self.endpoint=self.follow[-1];target=next(r for r in roots if r.name==TARGET[self.series_id])
   self.events.append({'kind':'normal-hook','root':target.name,'answer':self.hook(target,'0.test.mjs')})
   begun=time.monotonic()
   for due in [0,1,3,10]:
    pause=begun+due-time.monotonic()
    if pause>0:time.sleep(pause)
    self.normal.append({'seconds_after_hook':round(time.monotonic()-begun,3),**self.state(roots)})
   super().stop(roots,parent)
  else:super().stop(roots,parent)
 def series(self,n):self.series_id=n;return super().series(n)

p=argparse.ArgumentParser();p.add_argument('--bundles',type=P,required=True);p.add_argument('--version',required=True);p.add_argument('--series',type=int,required=True);p.add_argument('--trial',type=int,required=True);p.add_argument('--out',type=P,required=True);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True);f=Carry(a.bundles.resolve(),a.version,a.out,False)
try:
 f.setup();f.active=True;row=f.series(a.series);row.update({'trial':a.trial,'version':a.version,'focus_root':TARGET[a.series],'focus_path':'0.test.mjs'});(a.out/'row.json').write_text(json.dumps(row,indent=2));(a.out/'snapshots.json').write_text(json.dumps(f.samples,indent=2));(a.out/'follow.json').write_text(json.dumps(f.follow,indent=2));(a.out/'events.json').write_text(json.dumps(f.events,indent=2));(a.out/'normal.json').write_text(json.dumps(f.normal,indent=2));print(json.dumps({k:v for k,v in row.items() if k not in ['files','events']}))
finally:
 (a.out/'commands.json').write_text(json.dumps(f.history,indent=2));f.active=False;f.cleanup()
