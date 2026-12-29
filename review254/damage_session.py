#!/usr/bin/env python3
import argparse,json,pathlib,time,traceback
from damage_attribution import Diagnostic
from damage2 import proven_damage
P=pathlib.Path

def status(c):
 roots=[]
 for root in c.roots:
  answer=c.call(['status','--json','.'],root,timeout=8)
  try:value=json.loads(answer['out'])
  except ValueError:value={}
  roots.append({'root':root.name,'exit':answer['code'],'selection':value.get('selection'),'daemon':value.get('daemon'),'counts':value.get('testFileCounts'),'outstanding':value.get('outstanding')})
 return roots

def complete(c,roots):
 return len(roots)==len(c.roots) and all(r['exit'] in (0,1) and r['selection'] and r['selection'].get('complete') is True and len(r['selection'].get('testFiles',[]))==c.count and all(f.get('state')=='current' and f.get('verdict')==c.expected_verdict for f in r['selection']['testFiles']) for r in roots)

def normal_session(c,damage_at):
 result={'normal_events':[],'samples':[],'first_right_observed_seconds':None};begun=time.monotonic()
 for turn,due in enumerate([0,40]):
  while True:
   sample=status(c);elapsed=time.monotonic()-begun;result['samples'].append({'seconds_after_endpoint':round(elapsed,3),'seconds_from_damage':round(time.monotonic()-damage_at,3),'roots':sample})
   if complete(c,sample) and result['first_right_observed_seconds'] is None:result['first_right_observed_seconds']=round(time.monotonic()-damage_at,3)
   if elapsed>=due:break
   time.sleep(min(1,due-elapsed))
  event={'turn':turn,'seconds_from_damage':round(time.monotonic()-damage_at,3),'calls':[]}
  for root in c.roots:
   event['calls'].append({'root':root.name,'hook':c.hook(root),'after_hook':status(c),'start':c.call(['start'],root,timeout=15)})
  result['normal_events'].append(event)
  if turn==0:
   # Poll while keeping the second event fixed at40s after endpoint.
   continue
 after=time.monotonic()
 while time.monotonic()-after<20:
  sample=status(c);result['samples'].append({'seconds_after_endpoint':round(time.monotonic()-begun,3),'seconds_from_damage':round(time.monotonic()-damage_at,3),'roots':sample})
  if complete(c,sample):
   if result['first_right_observed_seconds'] is None:result['first_right_observed_seconds']=round(time.monotonic()-damage_at,3)
   break
  time.sleep(1)
 final=status(c);verdict={'checks':[{'root':r['root'],'files':(r['selection'] or {}).get('testFiles',[])} for r in final]};result['final']=final;result['complete']=complete(c,final);result['direct_oracle']=c.verdicts(verdict);result['audit']=c.raw('audit');result['holders']=c.process_details()
 return result

def main():
 p=argparse.ArgumentParser();p.add_argument('--bundles',type=P,required=True);p.add_argument('--out',type=P,required=True);p.add_argument('--case',type=int,required=True);p.add_argument('--versions',nargs='+',choices=['head','standalone','stable'],default=['head','standalone','stable']);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True);n=a.case;phase=['import','sharing','edit'][(n//4)%3];target='test_file_keys';c=Diagnostic(a.bundles.resolve(),n,a.out,'session');c.expected_verdict='fail' if phase=='edit' else 'pass';row={'case':n,'phase':phase,'target':target,'versions':{}}
 try:
  c.setup(phase);row['phase_observed']=c.activate(phase);ids=c.freeze();row['owner_proof']=c.owner_proof;row['holders_at_freeze']=c.holders_at_freeze;row['phase_at_freeze']=c.sql_details(c.active_sql(phase));row['oracle_before']=c.oracle(target);damage_at=time.monotonic();row['injection']=c.raw('inject',page=c.pages[target],variant=n%4,noop=False);row['oracle_frozen_after']=c.oracle(target);row['crash']=c.crash(ids);row['oracle_reopen_after']=c.oracle(target);row['input']=c.raw('snapshot',snapshot=str(c.base/'snapshots/input'))
  assert row['phase_observed'] and row['phase_at_freeze'].get('rows',[[0]])[0][0]
  assert row['oracle_before']['ok'] and all(proven_damage(row[k]) for k in ['oracle_frozen_after','oracle_reopen_after'])
  assert row['crash']['no_fixture_holders'] and not row['crash']['remaining_inode_holders']
  if phase=='sharing':c.publish()
  for version in a.versions:
   c.version=version
   if version!='head':
    c.raw('restore',snapshot=str(c.base/'snapshots/input'));oracle=c.oracle(target);restored=c.raw('restore',snapshot=str(c.base/'snapshots/input'));assert restored['hashes']==row['input']['hashes'];damage_at=time.monotonic()
   initial=c.passive_settle(phase,version);row['versions'][version]={'initial':initial,'endpoint_holders':c.process_details(),'endpoint_inode_holders':c.inode_holders(),'endpoint_audit':c.raw('audit')};(a.out/'row.json').write_text(json.dumps(row,indent=2))
   row['versions'][version]['normal_session']=normal_session(c,damage_at);row['versions'][version]['crash']=c.crash();(a.out/'row.json').write_text(json.dumps(row,indent=2))
 except Exception as e:row['error']=repr(e);row['trace']=traceback.format_exc();(a.out/'row.json').write_text(json.dumps(row,indent=2));raise
 finally:c.finish()
if __name__=='__main__':main()
