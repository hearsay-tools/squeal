import os,sys,pathlib,time,subprocess,json,traceback
p=pathlib.Path(__file__).with_name('runtime.py');source=p.read_text();exec(source[:source.index("if os.environ.get('PART','').startswith('cost'):")])
def hook(f,event):
 payload={'session_id':'review','cwd':str(f.cwd),'transcript_path':str(f.t/'review.jsonl'),'source':'startup','hook_event_name':'SessionStart' if event=='session-start' else 'PostToolUse','tool_name':'Bash','tool_input':{'command':'true'}}
 p=subprocess.run(command(f.label)+['hook','codex',event],cwd=f.cwd,env=f.env|{'CLAUDE_CODE_SESSION_ATTENDED':'1','SQUEAL_WAITER_TIMEOUT_MS':'50'},input=json.dumps(payload),text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=60)
 return {'code':p.returncode,'out':p.stdout,'err':p.stderr}
def missing(label,projected,more=False):
 f=Fixture(label)
 try:
  project='left' if projected else ''
  write(f.cwd,'vitest.config.mjs',("export default {test:{maxWorkers:1,projects:[{test:{name:'left',include:['a.test.mjs']}},{test:{name:'right',include:['b.test.mjs']}}]}};" if projected else "export default {test:{maxWorkers:1,include:['*.test.mjs']}};"))
  f.config(['tick.txt','shared.txt'] if more else ['tick.txt'],True,project=project)
  write(f.cwd,'strict.txt','OK');write(f.cwd,'tick.txt','0');write(f.cwd,'shared.txt','OK')
  f.test("const x=fs.readFileSync('strict.txt','utf8');fs.writeFileSync('tick.txt',String(Date.now()));fs.readFileSync('tick.txt');if(x!=='OK')throw Error('strict');")
  f.test("if(fs.readFileSync('shared.txt','utf8')!=='OK')throw Error('shared');",'b.test.mjs');f.setup()
  start_hook=hook(f,'session-start') if label=='head' else None
  initial=f.run();(f.cwd/('shared.txt' if more else 'tick.txt')).unlink();write(f.cwd,'strict.txt','BAD');after=f.run();status=f.call('status','--full');h=hook(f,'post-tool-use') if label=='head' else None
  row={'missing':label,'twoProjects':projected,'unmadeByTest':more,'initial':initial.returncode,'after':after.returncode,'afterText':after.stdout,'status':status.stdout,'hook':h,'startHook':start_hook,'runs':f.count(),'oracle':f.oracle('a.test.mjs')}
  if label=='head':
   time.sleep(180);row['laterStatus']=f.call('status','--full').stdout;row['laterHook']=hook(f,'post-tool-use');write(f.cwd,'strict.txt','BAD again');time.sleep(3);row['editedStatus']=f.call('status','--full').stdout;row['editedHook']=hook(f,'post-tool-use');last=f.run();row['explicitAfterEdit']={'code':last.returncode,'text':last.stdout};row['finalHook']=hook(f,'post-tool-use')
  record(row)
 finally:f.close()
if os.environ['PART']=='explain-mac':
 for label in ['head','stable']:
  for seed,steps in [(5927,40),(8101,54)]:catch(f'replay-{label}-{seed}',lambda l=label,s=seed,n=steps:random_series(l,s,n))
else:
 for label in ['head','base','stable']:
  for projected,more in [(False,False),(True,False),(True,True)]:catch(f'missing-{label}-{projected}-{more}',lambda l=label,p=projected,m=more:missing(l,p,m))
(OUT/'explain-results.json').write_text(json.dumps({'rows':rows,'errors':errors},indent=2));sys.exit(bool(errors))
