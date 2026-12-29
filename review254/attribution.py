#!/usr/bin/env python3
import argparse,contextlib,json,os,pathlib,subprocess,time
from randomized import Fixture
P=pathlib.Path
SQL=["SELECT id,root,daemon_socket FROM worktrees", "SELECT * FROM test_file_keys ORDER BY worktree_id,path", "SELECT s.*,c.test_path,c.kind,c.full_name FROM known_states s JOIN checks c ON c.id=s.check_id ORDER BY s.worktree_id,c.test_path,c.kind", "SELECT r.*,c.test_path,c.kind,c.full_name FROM results r JOIN checks c ON c.id=r.check_id ORDER BY c.test_path,c.kind", "SELECT id,worktree_id,revision,test_files FROM runs", "SELECT * FROM meta WHERE key LIKE '%retr%' OR key LIKE 'claim-%' OR key LIKE 'import%' OR key LIKE '%observ%' OR key LIKE '%unlook%' OR key LIKE 'notes.%'"]
def snapshot(path):
 code="import sqlite3,json,sys; c=sqlite3.connect(sys.argv[1],timeout=.2); c.row_factory=sqlite3.Row; out=[]\ntry:\n for q in json.loads(sys.argv[2]):\n  try: out.append({'sql':q,'rows':[dict(r) for r in c.execute(q)]})\n  except Exception as e: out.append({'sql':q,'error':str(e)})\nfinally:c.close()\nprint(json.dumps(out))"
 r=subprocess.run(['python3','-c',code,str(path),json.dumps(SQL)],capture_output=True,text=True,timeout=4)
 return json.loads(r.stdout) if r.returncode==0 else {'error':r.stderr}
class Diagnostic(Fixture):
 def __init__(self,bundles,version,out,manual):
  super().__init__(bundles,'head' if version=='base' else version)
  if version!='stable':self.cli=[bundles/version/'bin/squeal']
  self.version=version;self.out=out;self.manual=manual;self.current_roots=[];self.samples=[];self.follow=[];self.active=False
 def clone(self,n,baseline,older=False):
  value=super().clone(n,baseline,older)
  self.current_roots=value[2]
  if self.manual and n=='sharing':pass
  return value
 def publish(self,remote,kind):
  super().publish(remote,kind)
  if self.manual and kind!='unreadable':
   answer=self.call(['import',str(self.export)],self.current_roots[0]);self.samples.append({'manual_import':answer,'timing':'publication'})
 def call(self,args,root,**kwargs):
  r=super().call(args,root,**kwargs)
  if args[0]=='status' and hasattr(self,'db') and self.db.exists():
   self.samples.append({'root':root.name,'args':args,'answer':r,'db':snapshot(self.db)})
  return r
 def stop(self,roots,parent):
  if self.active and len(roots)>=2:
   self.active=False;start=time.monotonic()
   for due in [0,1,3,10,30,60]:
    pause=start+due-time.monotonic()
    if pause>0:time.sleep(pause)
    sample={'seconds':round(time.monotonic()-start,3),'statuses':[]}
    for r in roots:
     answer=self.call(['status','--json','--full','0.test.mjs','1.test.mjs','2.test.mjs'],r)
     sample['statuses'].append({'root':r.name,**answer})
    sample['db']=snapshot(self.db);self.follow.append(sample)
  super().stop(roots,parent)

def main():
 p=argparse.ArgumentParser();p.add_argument('--bundles',type=P,required=True);p.add_argument('--version',required=True);p.add_argument('--series',type=int,default=2);p.add_argument('--manual',action='store_true');p.add_argument('--out',type=P,required=True);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True);f=Diagnostic(a.bundles.resolve(),a.version,a.out,a.manual)
 try:
  f.setup();f.active=True;row=f.series(a.series);(a.out/'row.json').write_text(json.dumps(row,indent=2));(a.out/'snapshots.json').write_text(json.dumps(f.samples,indent=2));(a.out/'follow.json').write_text(json.dumps(f.follow,indent=2));print(json.dumps({k:v for k,v in row.items() if k not in ['files','events']}))
 finally:
  (a.out/'commands.json').write_text(json.dumps(f.history,indent=2));f.active=False;f.cleanup()
if __name__=='__main__':main()
