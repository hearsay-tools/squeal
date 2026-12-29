#!/usr/bin/env python3
import argparse,json,os,pathlib,time
from randomized import Fixture
P=pathlib.Path
class Settled(Fixture):
 def __init__(self,*args):super().__init__(*args);self.observe=False;self.final=[];self.extra=0
 def stop(self,roots,parent):
  if self.observe:
   self.observe=False;start=time.monotonic();before=len((self.base/'starts').read_text().splitlines());self.final=[]
   for due in [0,1,3,10,30,60]:
    pause=start+due-time.monotonic()
    if pause>0:time.sleep(pause)
    sample={'seconds':round(time.monotonic()-start,3),'roots':[]};complete=True
    for root in roots:
     answer=self.call(['status','--json','--full','0.test.mjs','1.test.mjs','2.test.mjs'],root)
     try:s=json.loads(answer['out'])
     except ValueError:s={}
     files=s.get('selection',{}).get('testFiles',[]);sample['roots'].append({'root':root.name,'exit':answer['code'],'files':files});complete=complete and len(files)==3 and all(f.get('state')=='current' for f in files)
    self.final.append(sample)
    # Observe the full60seconds even after a current snapshot.
   self.extra=len((self.base/'starts').read_text().splitlines())-before
  super().stop(roots,parent)
 def series(self,n):
  self.observe=True;row=super().series(n);row['initial_files']=row.get('files',[]);row['settlement_samples']=self.final;row['initial_never_settled']=row.get('never_settled');row['test_starts']=row.get('test_starts',0)+self.extra
  if self.final and row.get('status')!='harness-error':
   by={(r['root'],f.get('path')):f for r in self.final[-1]['roots'] for f in r['files']};new=[]
   for old in row['initial_files']:
    actual=by.get((old['root'],old['path']),{});f=dict(old,current=actual.get('state')=='current',verdict=actual.get('verdict'));new.append(f)
   row['files']=new;row['never_settled']=sum(not f['current'] for f in new);row['missing']=sum((f['root'],f['path']) not in by for f in new);row['wrong_passes']=sum(f['current'] and f['verdict']=='pass' and f['expected']=='fail' for f in new);row['verdict_mismatches']=sum(f['current'] and f['verdict']!=f['expected'] for f in new);row['status']='pass' if not any(row[k] for k in ['never_settled','missing','wrong_passes','verdict_mismatches']) else 'failed'
  return row
p=argparse.ArgumentParser();p.add_argument('--bundles',type=P,required=True);p.add_argument('--out',type=P,required=True);p.add_argument('--shard',type=int,required=True);p.add_argument('--shards',type=int,default=30);p.add_argument('--version',choices=['head','stable'],required=True);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True);f=Settled(a.bundles.resolve(),a.version);rows=[]
try:
 f.setup();controls=f.control();(a.out/'controls.json').write_text(json.dumps(controls,indent=2));assert controls['import'] and controls['sharing']
 for n in range(150):
  if n%a.shards!=a.shard:continue
  rows.append(f.series(n));(a.out/'rows.json').write_text(json.dumps(rows,indent=2));print(json.dumps({k:v for k,v in rows[-1].items() if k not in ['files','initial_files','events','settlement_samples']}),flush=True)
finally:
 (a.out/'commands.json').write_text(json.dumps(f.history,indent=2));f.cleanup()
