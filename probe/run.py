import json, tempfile, subprocess as sp, sys, os, shutil, time
from pathlib import Path

shard,n=map(int,sys.argv[1:]); root=Path.cwd();tmp=Path(os.environ['RUNNER_TEMP']); reports=tmp/'reports';reports.mkdir()
tools=tmp/'tools';tools.mkdir()
for cmd in ['git','node']:(tools/cmd).symlink_to(shutil.which(cmd))
rows=[s.split(' ',1) for s in Path('probe/list').read_text().splitlines() if s and not s.startswith('#')]
if os.environ.get("DIAG"): rows=[["cli/probe-kept"],["cli/probe-retry"],["e2e/probe-stop"]]
rows=rows[shard::n]
def run(spec,target):
 path='test/'+spec[0]+'.test.ts';assert Path(path).exists(),path
 home=Path(tempfile.mkdtemp(dir=tmp));script=home/'squeal';trace=home/'trace'; log=home/'log'; out=home/'out.json'; start=time.monotonic()
 command={'T':str(tools/'node')+' --disable-warning=ExperimentalWarning '+str(root/'plugins/claude-code/dist/cli/squeal.mjs'),'R':str(tmp/'beta/bin/squeal')}[target]
 script.write_text(f'#!/bin/sh\necho invoked >> "{trace}"\nexec {command} "$@"\n');script.chmod(0o755)
 env=dict(PATH=os.environ['PATH'],HOME=str(home),LANG='C.UTF-8',CI='true',SQUEAL_BIN=str(script),PROBE_TARGET=target,PROBE_ASYNC='1' if spec[0] in ('cli/status-wait','cli/status-wait-paths-slow') else '0',PROBE_TOOLS=str(tools),PROBE_LOG=str(log))
 cmd=['timeout','-k','5','170' if spec[0].startswith("e2e/") else '100','node_modules/.bin/vitest','run',path,'--testTimeout=60000','--reporter=json','--outputFile='+str(out)]+(['-t',spec[1]] if len(spec)>1 else [])
 proc=sp.run(cmd,env=env,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,errors='replace')
 data=json.loads(out.read_text()) if out.exists() else {}
 files=[x['name'] for x in data.get('testResults',[])]
 calls=len(trace.read_text().splitlines()) if trace.exists() else 0
 ok=proc.returncode==0 and data.get('success') and data.get('numPassedTests',0)>0 and files==[str(root/path)] and calls>0
 data.update(path=path,code=proc.returncode,sec=round(time.monotonic()-start,1),calls=calls,ok=bool(ok),log=proc.stdout[-3000:],cli=[json.loads(line) for line in log.read_text().splitlines()] if log.exists() else [])
 print(target,path,data['ok'],proc.returncode,data.get('numPassedTests'),data.get('numFailedTests'),calls,data['sec'],flush=True)
 (reports/(target+'-'+spec[0].replace('/','-')+'.json')).write_text(json.dumps(data));return ok

control=[s for s in rows if run(s,'T')]
for s in control:run(s,'R')
