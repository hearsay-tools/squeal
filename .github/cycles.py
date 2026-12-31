from w import *
import traceback
MODE=sys.argv[1];N={str(k):Path(os.environ['N'+str(k)]).resolve() for k in (22,26)}
A='test/target.test.mjs';B='slow.fixture.mjs';cfgfile='vitest.config.mjs';good="export default {test:{cache:false,include:['test/*.test.mjs']}};\n";news='vitest runner could not list its test files:'
conf=dict(baseline=dict(onStart='lookup-then-run-missing'),nodeTest=[dict(name='extra',include=[B])],complexity=dict(enabled=False))
def trial(side):
 cfg={cfgfile:good,A:T+"it('works',()=>{});",B:"import test from 'node:test';test('works',()=>{});"}
 if MODE=='pin':cfg['.node-version']=sp.check_output([N['26'],'--version'],text=True).lstrip('v')
 s=World('cycles'+MODE,cfg,conf,dict(runners=['vitest'] if MODE=='pin' else ['node-test'],planning='remote' if MODE=='remote' else 'local',environmentMode='match-local',whenLost='local'),label=side)
 ssh=s.home/"ssh";ssh.write_text(ssh.read_text().replace("for cmd;",f"export PATH={N['26'].parent}:$PATH\nfor cmd;"))
 for place in [s.b/'there',s.trees[0]]:(place/'node_modules/@vitest').symlink_to((Path.cwd()/'node_modules/@vitest').resolve())
 s.env.update(CLAUDE_CODE_SESSION_ATTENDED='1');tag=MODE+'-'+side;node=s.home/'node';start=s.b/'start';trace=s.b/'log';rel=s.b/'rel';pick=s.b/'pick'
 if MODE=='pin':node.write_text('#!/bin/sh\n. '+str(pick)+'\n');node.chmod(0o755)
 def point(k):
  dest=s.b/'next'
  if MODE=='pin':dest.write_text(f'exec "{N[k]}" "$@"\n');dest.replace(pick)
  else:dest.symlink_to(N[k]);dest.replace(node)
  log('SET',tag,k,node.lstat().st_ino)
 def body(n):
  s.put(B,"import test from 'node:test';import fs from 'node:fs';test('works',()=>{"+f"fs.appendFileSync('{trace}',Date.now()+' '+process.version+' '+process.cwd()+' {n}\\n');"+(f"fs.writeFileSync('{start}','yes');let t=Date.now();while(!fs.existsSync('{rel}')&&Date.now()-t<5000)Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,20);" if n==1 else '')+"if(process.version.startsWith('v22.'))throw Error('NODE22FAIL')});")
 def hook(id,reg=False):
  blob=json.dumps(dict(cwd=str(s.trees[0]),session_id=id,source='startup',hook_event_name='SessionStart' if reg else 'PostToolBatch',tool_name='Edit',tool_calls=[dict(tool_name='Edit')]))
  out=sp.run([s.bin,'hook','claude-code','session-start' if reg else 'post-tool-batch'],input=blob,text=True,cwd=s.trees[0],env=s.env,capture_output=True,timeout=22)
  return out.stdout
 def tools(phase,n):
  told={k:'' for k in ['a','b']}
  for i in range(n):
   for k in told:
    text=hook(k);told[k]+=text
    if text and (news in text or 'FAIL' in text or 'no test' in text.lower()):log('MESSAGE',tag,phase,k,i,text[:800])
   time.sleep(.36)
  log('COUNT',tag,phase,[(k,v.count(news),v.count('NODE22FAIL'),v.count('No result for vitest.config.mjs')) for k,v in told.items()]);return told
 def restart():
  log('RESTART',tag,s.sq('stop')[:2]);time.sleep(.6);s.start()
 def named(phase):
  x=s.named(A,B,wait=17000 if side=='head' else 5000);log('NAMED',tag,phase,x,'TRACE',trace.read_text()[-480:] if trace.exists() else '');return x[0]
 try:
  point('26');body(0);s.start();log('REGISTER',hook('a',True),hook('b',True));assert named('seed')==0;tools('seed',3)
  if MODE in ('swap','pin'):
   body(1);deadline=time.time()+12
   while not start.exists() and time.time()<deadline:time.sleep(.02)
   assert start.exists();point('22');rel.touch();time.sleep(.8);result=named('in-flight');tools('in-flight',5)
   if side=='head':check(result==(0 if MODE=='pin' else 1),tag+' identity')
   if MODE=="pin":
    body(3);time.sleep(.6);rc=named("pin-after-edit");tools("pin-after-edit",4)
    if side=="head":check(rc==0,tag+" pin on new edit")
   if MODE=='swap':restart();named('mid-restart');tools('mid-restart',4)
   point('26');body(2);time.sleep(.5);result=named('back');tools('back',4)
   if side=='head':check(result==0,tag+' back')
   restart();named('restarted');tools('restarted',3)
  else:
   for n,e in enumerate(['invariant: alpha','','invariant: beta','','invariant: beta','']):
    s.put(cfgfile,(f'throw Error("{e}");' if e else '')+good+f'// step {n}')
    if not e:time.sleep(.8);named('fix')
    seen=tools(str(n),10 if e else 4);log('STATE',tag,n,s.sq('status')[1][:540]);restart();again=tools(str(n)+'-restart',8 if e else 3)
    if side=='head':
     for k in seen:
      both=seen[k]+again[k];check(both.count(news)==int(bool(e)),f'{tag} once {k} {n}');check('No result for vitest.config.mjs' not in both,f'{tag} config {k} {n}')
 except Exception:traceback.print_exc();bad.append(tag)
 finally:rel.touch();s.sq('stop')
trial('head');trial('base');end()
