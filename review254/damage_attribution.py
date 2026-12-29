#!/usr/bin/env python3
import argparse,contextlib,json,os,pathlib,shutil,subprocess,time,traceback
from damage2 import Case,proven_damage
P=pathlib.Path
class Diagnostic(Case):
 def command(self):
  if self.version=='standalone':return [self.bundles/'standalone/bin/squeal']
  return super().command()
 def diagnostics(self):
  result={'processes':self.process_details(),'inode_holders':self.inode_holders(),'threads':[],'logs':[],'sql':{}}
  for query in ["SELECT * FROM runs", "SELECT * FROM test_file_keys", "SELECT key,value FROM meta WHERE key LIKE 'claim-%' OR key LIKE 'import%' OR key LIKE '%pending%' OR key LIKE '%queue%' OR key LIKE '%retries%' OR key LIKE 'store.%'"]:
   result['sql'][query]=self.sql_details(query)
  for proc in result['processes']:
   pid=proc['pid'];folder=P('/proc')/str(pid)
   for task in (folder/'task').iterdir():
    item={'pid':pid,'tid':int(task.name)}
    for name in ['comm','wchan','status']:
     try:item[name]=(task/name).read_text()
     except OSError as e:item[name]=str(e)
    result['threads'].append(item)
   if proc['inode_holder'] and shutil.which('gdb'):
    r=subprocess.run(['sudo','-n','gdb','-batch','-ex','set pagination off','-ex','thread apply all bt','-p',str(pid)],capture_output=True,text=True,timeout=25)
    result.setdefault('backtraces',[]).append({'pid':pid,'code':r.returncode,'out':r.stdout,'err':r.stderr})
  for path in self.db.parent.rglob('*'):
   if path.is_file() and ('log' in path.name or path.suffix=='.json') and path.name!='store.sqlite.check-failed':
    try:result['logs'].append({'path':str(path.relative_to(self.db.parent)),'text':path.read_text(errors='replace')[-64000:]})
    except OSError:pass
  return result

def main():
 p=argparse.ArgumentParser();p.add_argument('--bundles',type=P,required=True);p.add_argument('--out',type=P,required=True);p.add_argument('--case',type=int,required=True);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True);n=a.case;phase=['import','sharing','edit'][(n//4)%3];target='test_file_keys';c=Diagnostic(a.bundles.resolve(),n,a.out,'attribution');row={'case':n,'phase':phase,'target':target,'versions':{}}
 try:
  c.setup(phase);row['phase_observed']=c.activate(phase);ids=c.freeze();row['owner_proof']=c.owner_proof;row['holders_at_freeze']=c.holders_at_freeze;row['phase_at_freeze']=c.sql_details(c.active_sql(phase));row['oracle_before']=c.oracle(target);row['injection']=c.raw('inject',page=c.pages[target],variant=n%4,noop=False);row['oracle_frozen_after']=c.oracle(target);row['crash']=c.crash(ids);row['oracle_reopen_after']=c.oracle(target);row['input']=c.raw('snapshot',snapshot=str(c.base/'snapshots/input'))
  assert row['phase_observed'] and row['phase_at_freeze'].get('rows',[[0]])[0][0]
  assert row['oracle_before']['ok'] and all(proven_damage(row[k]) for k in ['oracle_frozen_after','oracle_reopen_after'])
  assert row['crash']['no_fixture_holders'] and not row['crash']['remaining_inode_holders']
  if phase=='sharing':c.publish()
  for version in ['head','standalone','stable']:
   c.version=version
   if version!='head':
    c.raw('restore',snapshot=str(c.base/'snapshots/input'));oracle=c.oracle(target);restored=c.raw('restore',snapshot=str(c.base/'snapshots/input'));assert restored['hashes']==row['input']['hashes']
   result=c.evaluate(phase,version,True);row['versions'][version]={'endpoint':result,'diagnostics':c.diagnostics()};(a.out/'row.json').write_text(json.dumps(row,indent=2))
   # Preserve the endpoint before trying an ordinary stop/start as diagnostic.
   stops=[]
   for root in c.roots:
    try:stops.append({'root':root.name,**c.call(['stop'],root,timeout=8)})
    except subprocess.TimeoutExpired:stops.append({'root':root.name,'code':'timeout'})
   row['versions'][version]['explicit_stops']=stops
   row['versions'][version]['after_stop_holders']=c.process_details()
   if not result['settled']:
    row['versions'][version]['after_stop_restart']=c.evaluate(phase,version,True)
   row['versions'][version]['crash']=c.crash();(a.out/'row.json').write_text(json.dumps(row,indent=2))
 except Exception as e:row['error']=repr(e);row['trace']=traceback.format_exc();(a.out/'row.json').write_text(json.dumps(row,indent=2));raise
 finally:c.finish()
if __name__=='__main__':main()
