# Follow-up experiments only. Never count them as the stable suite or edit a stable assertion.
from pathlib import Path
def fixture(file,start,end=None):
 src=Path('test/'+file+'.test.ts').read_text();return src[src.index(start):src.index(end) if end else None]
Path('test/cli/probe-retry.test.ts').write_text(fixture('cli/retry-no-result-daemon','import { randomUUID','describe(')+r'''
it('probe past crash wording',async()=>{
  const marker=join(tmpdir(),`crash-${randomUUID()}`);writeFileSync(marker,'');
  suite.cleanup(()=>rmSync(marker,{force:true}));
  const repo=suite.fixture({[CRASH]:crashing(marker)});suite.daemon(repo);await waitReady(repo);
  const ask=(...args:string[])=>spawnCli(suite.cli,args,{cwd:repo.root,env:repo.env}).exited;
  await ask('status','--wait','20000',CRASH);rmSync(marker);
  await ask('retry',CRASH,'--reason','load');await ask('status','--wait','20000',CRASH);
});
''')
Path('test/cli/probe-kept.test.ts').write_text(fixture('cli/run-group-daemon','import { existsSync','describe(')+fixture('cli/run-group-daemon','function gatedConfig(')+r'''
it('probe admission after the request deadline',async()=>{
  const gate=mkdtempSync('/tmp/sq-gate-');suite.cleanup(()=>rmSync(gate,{recursive:true,force:true}));
  const entered=join(gate,'entered'),release=join(gate,'release'),started=join(gate,'started');
  const repo=fixture({
    'squeal.config.json':JSON.stringify({...CODE_OFF,baseline:{onStart:'lookup-only'},checks:[{name:'e2e',runner:'vitest',tests:['test/e2e/**'],at:'manual'}]}),
    'vitest.config.ts':gatedConfig(entered,release),
    'test/e2e/manual.test.ts':`import {it} from 'vitest';import {writeFileSync} from 'node:fs';it('runs',()=>writeFileSync(${JSON.stringify(started)},'ok'));`
  });daemon(repo);
  const ask=(...args:string[])=>spawnCli(suite.cli,args,{cwd:repo.root,env:repo.env}).exited;
  try {
    for (const end=Date.now()+15000;!existsSync(entered)&&Date.now()<end;)await sleep(50);
    expect(existsSync(entered)).toBe(true);await ask('run','e2e','--wait','2000');
  }finally{writeFileSync(release,'go')}
  for(const end=Date.now()+10000;!existsSync(started)&&Date.now()<end;)await sleep(100);
  const log=(label:string)=>process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG,JSON.stringify([[label],0,String(existsSync(started)), ''])+'\n');
  log('ran-after-release');await ask('status');await ask('run','e2e','--wait','18000');log('after-second-call');
});
''')
Path('test/e2e/probe-stop.test.ts').write_text(fixture('e2e/antigravity-stop','import { describe','async function slowEditInTurn')+r'''
it('probe past registration timing',async(ctx)=>{
 const e=fixture(ctx,ANTIGRAVITY,{slow:true,policy:POLICY});
 await e.hook('session-start',e.main);await e.daemonReady(e.main);
 await e.settle(e.main,'settled slow baseline',slowCurrent);
 await e.hook('post-tool-batch',e.main);
 const before=(await e.status(e.main)).revision;e.write(e.main,'slow',SLOW(3));
 await e.settleFast(e.main,'pending slow',slowPending,before);
 await e.hook('stop',e.main);await e.antigravityHook('stop-slow',e.main);await e.status(e.main);
 const continued={stop_hook_active:true};await e.hook('stop',e.main,continued);await e.antigravityHook('stop-slow',e.main,continued);
},120000);
''')
