import os,sys,pathlib,tempfile,subprocess,json,time,shutil,sqlite3,statistics,traceback
P=pathlib.Path;root=P(sys.argv[1]);repo=P(sys.argv[2]);node=shutil.which('node');rows=[];errors=[]

def run(cmd,cwd,env,stdin=None,check=True):
 start=time.monotonic();p=subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,input=stdin,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=45)
 if check and p.returncode:raise RuntimeError(f'{cmd} {p.returncode}\n{p.stdout}\n{p.stderr}')
 return p,time.monotonic()-start

def cmd(label): return [str(root/label/'squeal')] if label!='stable' else [node,str(root/'stable/dist/cli/squeal.mjs')]

def execute(label,cwd,env,*args,check=True):return run(cmd(label)+list(args),cwd,env,check=check)

def git(cwd,env,*args):return run(['git',*args],cwd,env)[0].stdout.strip()

def seed(cwd,env):
 cwd.mkdir();git(cwd,env,'init','-q')
 (cwd/'package.json').write_text('{"type":"module"}')
 (cwd/'squeal.config.json').write_text('{"nodeTest":[{"name":"node","include":["*.test.mjs"]}],"coverage":{"enabled":false}}')
 (cwd/'x.test.mjs').write_text("import test from 'node:test';test('works',()=>{});")
 (cwd/'node_modules').mkdir();git(cwd,env,'add','.')
 git(cwd,env,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','seed')

def hook(label,cwd,env,harness,event,session='A',agent=None,payload_cwd=None):
 events={'start':'SessionStart','child-start':'SubagentStart','tool':'PostToolUse' if harness=='codex' else 'PostToolBatch','child-stop':'SubagentStop','end':'SessionEnd'}
 entry={'start':'session-start','child-start':'subagent-start' if harness=='codex' else 'session-start','tool':'post-tool-use' if harness=='codex' else 'post-tool-batch','child-stop':'subagent-stop' if harness=='codex' else 'stop','end':'session-end'}[event]
 data={'session_id':session,'transcript_path':f'rollout-{session}.jsonl','cwd':str(payload_cwd or cwd),'hook_event_name':events[event],'agent_type':'general-purpose','stop_hook_active':False,'tool_name':'Bash','tool_input':{'command':'true'},'tool_calls':[{'tool_name':'Bash','tool_input':{'command':'true'},'tool_output':'','tool_output_error':False}]}
 if agent:data['agent_id']=agent
 if event=='start':data['source']='startup'
 henv=env|{'CLAUDE_CODE_SESSION_ATTENDED':'1','SQUEAL_WAITER_TIMEOUT_MS':'50'}
 if label=='stable':
  source=root/'stable'/('codex' if harness=='codex' else 'dist')/(entry+'.mjs')
  command=[node,str(source)]
 else:command=cmd(label)+['hook',harness,entry]
 p,dur=run(command,cwd,henv,json.dumps(data),False)
 if p.returncode not in [0,2]:raise RuntimeError(f'{event}: {p.returncode} {p.stderr}')
 return p.stdout+p.stderr,dur

def consumers(cwd):
 db=cwd/'.git/squeal/store.sqlite'
 if not db.exists():return []
 with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
  return c.execute('SELECT session_id,agent_id,root FROM consumers c JOIN worktrees w ON w.id=c.worktree_id ORDER BY session_id,agent_id').fetchall()

def snapshot(path):
 return sorted((str(p.relative_to(path)),p.stat().st_size if p.is_file() else -1) for p in path.rglob('*'))

def behavior(label,harness):
 with tempfile.TemporaryDirectory(prefix='h-',dir=os.environ['TMPDIR']) as td:
  t=P(td).resolve();env={'PATH':os.environ['PATH'],'HOME':str(t),'TMPDIR':str(t),'XDG_RUNTIME_DIR':str(t),'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RUNNER_HOST':str(root/label/'dist/cli/squeal.mjs')}
  main=t/'m';seed(main,env);opened=[main];checks={}
  try:
   # No previous opt-in or store, compare the whole fixture tree.
   absent=t/'z';absent.mkdir();git(absent,env,'init','-q')
   before=snapshot(absent);said,_=hook(label,absent,env,harness,'child-stop',agent='same');checks['absentTreeSame']=snapshot(absent)==before
   # Opted-in config without an initialized store, same tree check.
   fresh=t/'f';seed(fresh,env);before=snapshot(fresh);hook(label,fresh,env,harness,'child-stop',agent='same');checks['configuredTreeSame']=snapshot(fresh)==before
   execute(label,main,env,'start');hook(label,main,env,harness,'start','A');hook(label,main,env,harness,'start','B')
   a=t/'a';b=t/'b'
   for path in [a,b]:git(main,env,'worktree','add','-q','--detach',str(path));execute(label,path,env,'start');opened.append(path)
   hook(label,a,env,harness,'child-start','A','same');hook(label,b,env,harness,'child-start','B','same')
   # Same Git history elsewhere must have a separate clone and separate message cursors.
   clone=t/'clone';git(main,env,'clone','-q',str(main),str(clone));execute(label,clone,env,'start');opened.append(clone)
   hook(label,clone,env,harness,'start','C');hook(label,clone,env,harness,'child-start','C','same')
   for path,marker in [(a,'FAIL_ALPHA'),(b,'FAIL_BETA'),(clone,'FAIL_CLONE')]:
    (path/'x.test.mjs').write_text(f"import test from 'node:test';test('{marker}',()=>{{throw Error('{marker}')}});")
    p,_=execute(label,path,env,'status','--wait','20000','x.test.mjs',check=False)
    assert p.returncode==1,(label,harness,'oracle',p.stdout,p.stderr)
   checks['routesBefore']=[(s,g,P(r).name) for s,g,r in consumers(main)]
   heard={}
   for s in ['A','B']:
    heard[s]=[hook(label,main,env,harness,'tool',s,'same')[0] for _ in range(2)]
   heard['C']=[hook(label,clone,env,harness,'tool','C','same')[0] for _ in range(2)]
   checks['heard']={s:[[m for m in ['FAIL_ALPHA','FAIL_BETA','FAIL_CLONE'] if m in text] for text in texts] for s,texts in heard.items()}
   checks['parentLeak']=[m for s in ['A','B'] for m in ['FAIL_ALPHA','FAIL_BETA','FAIL_CLONE'] if m in hook(label,main,env,harness,'tool',s)[0]]
   checks['routeCorrect']=checks['heard']=={'A':[['FAIL_ALPHA'],[]],'B':[['FAIL_BETA'],[]],'C':[['FAIL_CLONE'],[]]} and not checks['parentLeak']
   alias=t/'alias';alias.symlink_to(a,target_is_directory=True)
   alias_said,_=hook(label,main,env,harness,'tool','A','same',alias)
   checks['symlinkLeak']=any(m in alias_said for m in ['FAIL_BETA','FAIL_CLONE'])
   checks['symlinkRoute']=[(s,g,P(r).name) for s,g,r in consumers(main)]
   # A recovery is emitted once through the same retained root at the parent cwd.
   (a/'x.test.mjs').write_text("import test from 'node:test';test('FAIL_ALPHA',()=>{});")
   p,_=execute(label,a,env,'status','--wait','20000','x.test.mjs',check=False)
   assert p.returncode==0,('recovery oracle',p.stdout,p.stderr)
   recovered=[hook(label,main,env,harness,'tool','A','same')[0] for _ in range(2)]
   checks['recoveryOnce']=['FAIL -> PASS' in text for text in recovered]==[True,False]
   execute(label,b,env,'stop');git(main,env,'worktree','remove','--force',str(b))
   hook(label,main,env,harness,'child-stop','B','same');checks['deletedStaysAbsent']=not b.exists()
   checks['deletedFallback']=[(s,g,P(r).name) for s,g,r in consumers(main) if s=='B' and g=='same']
   hook(label,main,env,harness,'end','B');checks['deletedCleaned']=not any(s=='B' for s,g,r in consumers(main))
   hook(label,main,env,harness,'child-stop','A','same');checks['otherUnaffected']=any(s=='A' and g=='main' for s,g,r in consumers(main))
   if label=='head':
    assert checks['routeCorrect'],('routing',checks)
    assert checks['absentTreeSame'] and checks['configuredTreeSame'],('stop creates files',checks)
    assert not checks['symlinkLeak'] and checks['deletedStaysAbsent'] and checks['deletedCleaned'] and checks['otherUnaffected'],checks
    assert checks['recoveryOnce'],('recovery',checks)
   row={'label':label,'harness':harness,'checks':checks};rows.append(row);print(json.dumps(row),flush=True)
  finally:
   for path in opened:
    if path.exists():execute(label,path,env,'stop','--until-start',check=False)

for label in ['head','base','stable']:
 for harness in ['codex','claude-code']:
  try:behavior(label,harness)
  except Exception as e:errors.append({'label':label,'harness':harness,'error':str(e)});print(traceback.format_exc(),flush=True)
# Equal no-output tool calls, alternating base/head per pair, 30 pairs for each clone size.
for count in [1,20,60]:
 fixtures=[]
 try:
  for label in ['base','head']:
   td=tempfile.TemporaryDirectory(prefix='t-',dir=os.environ['TMPDIR']);t=P(td.name).resolve();env={'PATH':os.environ['PATH'],'HOME':str(t),'TMPDIR':str(t),'XDG_RUNTIME_DIR':str(t),'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RUNNER_HOST':str(root/label/'dist/cli/squeal.mjs')}
   main=t/'m';seed(main,env);execute(label,main,env,'start');hook(label,main,env,'codex','start')
   for i in range(count):
    child=t/f'w{i}';git(main,env,'worktree','add','-q','--detach',str(child))
   execute(label,child,env,'start');hook(label,child,env,'codex','child-start',agent='kid')
   fixtures.append((label,td,t,env,main,child))
  samples={label:[] for label,*_ in fixtures}
  for i in range(30):
   for label,td,t,env,main,child in fixtures if i%2==0 else list(reversed(fixtures)):
    said,elapsed=hook(label,main,env,'codex','tool',agent='kid');samples[label].append(elapsed)
  row={'worktrees':count,'timings':{label:{'n':len(v),'medianMs':statistics.median(v)*1000,'longestMs':max(v)*1000,'samplesMs':[x*1000 for x in v]} for label,v in samples.items()}}
  assert max(samples['head'])<1.8,('hook deadline',row)
  rows.append(row);print(json.dumps(row),flush=True)
 except Exception as e:errors.append({'timing':count,'error':str(e)});print(traceback.format_exc(),flush=True)
 finally:
  for label,td,t,env,main,child in fixtures:
   execute(label,main,env,'stop','--until-start',check=False);execute(label,child,env,'stop','--until-start',check=False);td.cleanup()
(root/'hook-results.json').write_text(json.dumps({'platform':sys.platform,'rows':rows,'errors':errors},indent=2));print('HOOK SUMMARY',len(rows),'complete',len(errors),'errors',flush=True)
sys.exit(bool(errors))
