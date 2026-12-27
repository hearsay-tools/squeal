import sys,os,time,json,signal,subprocess as sp,threading,concurrent.futures,traceback
from pathlib import Path
import probe as b
STYLE=sys.argv[4]
class Readers(b.Project):
 def run(self,args,**kw):
  if not hasattr(self,'git_proxy'):
   real=b.shutil.which('git');self.git_proxy=self.control/'git-bin/git';self.git_proxy.parent.mkdir()
   script="#!/usr/bin/python3\nimport os,sys,time\nfrom pathlib import Path\ncontrol=Path("+repr(str(self.control))+")\npid=os.getppid();daemon=False\nfor _ in range(8):\n try:\n  proc=Path('/proc')/str(pid);args=(proc/'cmdline').read_bytes()\n  if b'--serve-live' in args:daemon=True;break\n  pid=int(next(x.split()[1] for x in (proc/'status').read_text().splitlines() if x.startswith('PPid:')))\n except (OSError,StopIteration):break\nif daemon and 'status' in sys.argv and (control/'arm-git').exists():\n (control/'git-blocked').write_text(repr(sys.argv))\n while (control/'arm-git').exists():time.sleep(.002)\nos.execv("+repr(real)+",["+repr(real)+",*sys.argv[1:]])\n"
   self.git_proxy.write_text(script);self.git_proxy.chmod(0o755);self.env['PATH']=str(self.git_proxy.parent)+os.pathsep+self.env['PATH']
  self.env['SQUEAL_RUNNER_HOST']=str(b.R/'.github/review-1049/reader-proxy.mjs');self.env['REAL_RUNNER_HOST']=str(b.BINS/'dist/cli/squeal.mjs')
  return super().run(args,**kw)
 def fixture(self):
  super().fixture()
  if STYLE=='plain':self.write('common.mjs','export const unused=1;')
  self.deps=[[f'own{n:02}.mjs'] for n in range(24)]
  for n in range(24):self.write(f'own{n:02}.mjs','export const value=1;');self.write_test(n,'1')
  self.config['checks']=[{'name':'required','at':'stop','runner':'nodeTest' if b.RUNNER=='node' else 'vitest','tests':['t01.test.mjs'],**({'project':'app'} if b.RUNNER=='node' else {})}]
  self.config['stop']={'blockOnKnownFailures':True,'waitMs':100,'slowWaitMs':300}
  self.write('squeal.config.json',json.dumps(self.config))
 def write_test(self,n,expression,stamp=0):
  imp="import test from 'node:test';" if b.RUNNER=='node' else "import {test} from 'vitest';"
  if STYLE=='plain':imp+=f"import {{value}} from './own{n:02}.mjs';";expr='value'
  else:expr=f"(await import('./own{n:02}.mjs')).value"
  self.write(self.path(n),imp+"import './common.mjs';\n"+f"test('value',async()=>{{const ok=({expr})===1;console.log('REVIEW_ORACLE '+JSON.stringify({{file:'{self.path(n)}',ok,error:''}}));if(!ok)throw Error('wrong value');}});\n// revision {stamp}\n")
 def cli(self,*args,**kw):
  r=super().cli(*args,**kw)
  if args==('start',) and not hasattr(self,'baseline_required'):
   self.baseline_required=True
   self.required_baseline=super().cli('run','required','--wait','60000')
  return r
 def hook(self,event):
  payload={'session_id':'10490000-0000-4000-8000-000000000001','turn_id':'10490000-0000-4000-8000-000000000002','cwd':str(self.w),'hook_event_name':{'session-start':'SessionStart','post-tool-use':'PostToolUse','stop':'Stop','stop-slow':'Stop'}[event],'source':'startup','tool_name':'Bash','tool_input':{'command':'git status --short'},'stop_hook_active':False}
  return ['hook','codex',event],json.dumps(payload)

def main():
 p=None;result={'runner':b.RUNNER,'version':b.VERSION,'style':STYLE,'readers':[]}
 try:
  p=object.__new__(Readers);Readers.__init__(p,'readers-'+STYLE,proxy=True)
  # The same proxy wraps initial and restarted hosts; arm only at restart.
  baseline=p.hook('session-start');initial=sp.run([str(b.BINS/'squeal'),*baseline[0]],input=baseline[1],cwd=p.w,env=p.env,capture_output=True,text=True,timeout=5);result['baseline_hook']={'exit':initial.returncode,'out':initial.stdout,'err':initial.stderr};result['baseline_required']=p.required_baseline
  p.audit_commits('before-stop',p.oracle,p.signatures);p.cli('stop');p.audit_commits('after-stop',p.oracle,p.signatures);p.write('own01.mjs','export const value=2; // edited while stopped');truth=p.plain();sigs=p.sigs();assert truth['t01.test.mjs']==False
  p.epoch=1;b.put(p.control/'arm-git','hold');start=time.monotonic();starter=sp.Popen([str(b.BINS/'squeal'),'start'],cwd=p.w,env=p.env,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
  p.wait(lambda:(p.control/'git-blocked').exists(),'restart first look',30);result['gate_seconds']=time.monotonic()-start;result['at_gate']=p.live();p.audit_commits('restart-first-look-held',truth,sigs)
  target='t01.test.mjs';calls=[('status',['status',target],None),('status-pathless',['status'],None),('status-json-pathless',['status','--json'],None),('status-json',['status','--json',target],None),('status-wait',['status','--wait','300',target],None),('run-literal',['run',target],None),('run-required',['run','required',target],None)]
  for event in ['session-start','post-tool-use','stop','stop-slow']:
   args,payload=p.hook(event);calls.append(('hook-'+event,args,payload))
  lock=threading.Lock();until=time.monotonic()+4
  def reader(item):
   name,args,payload=item
   for iteration in range(12):
    if time.monotonic()>until:break
    began=time.monotonic()
    try:
     x=sp.run([str(b.BINS/'squeal'),*args],input=payload,cwd=p.w,env=p.env,capture_output=True,text=True,timeout=4);r={'name':name,'args':args,'iteration':iteration,'began':began-start,'ended':time.monotonic()-start,'exit':x.returncode,'out':x.stdout,'err':x.stderr}
    except sp.TimeoutExpired as e:r={'name':name,'args':args,'iteration':iteration,'began':began-start,'ended':time.monotonic()-start,'timeout':True,'out':str(e.stdout),'err':str(e.stderr)}
    with lock:result['readers'].append(r)
  with concurrent.futures.ThreadPoolExecutor(max_workers=11) as pool:list(pool.map(reader,calls))
  result['held_seconds']=time.monotonic()-start;result['start_exited_while_held']=starter.poll() is not None;result['before_release']=p.live();p.audit_commits('after-readers-first-look-held',truth,sigs);(p.control/'arm-git').unlink(missing_ok=True);out,err=starter.communicate(timeout=40);result['start']={'exit':starter.returncode,'out':out,'err':err};p.cli('run','required','--wait','60000');p.wait(p.settled,'recovery');p.audit_commits('after-release',truth,sigs);result['final']=p.live();result['plain']=truth;result['raw_violations']=p.violations
 except Exception as e:result.update(error=repr(e),traceback=traceback.format_exc());print(result['traceback'],flush=True)
 finally:
  if p:
   (p.control/'arm-git').unlink(missing_ok=True);p.save(result);p.close()
 b.put(b.OUT/'readers-summary.json',json.dumps(result,indent=2));print(json.dumps({k:v for k,v in result.items() if k not in ['readers','raw_violations','at_gate','before_release','final','plain','baseline_hook','baseline_required']}))
 sys.exit(bool(result.get('error')))
if __name__=='__main__':main()
