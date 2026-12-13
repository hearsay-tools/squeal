import assert from 'node:assert/strict';
import {existsSync, readFileSync, writeFileSync} from 'node:fs';
import {setTimeout as delay} from 'node:timers/promises';
import {pathToFileURL} from 'node:url';
const {squealPlugin} = await import(pathToFileURL(process.argv[1] + '/opencode/index.mjs'));
const {binding, cwd, home, scenario, primer} = JSON.parse(readFileSync(0,'utf8'));
const header = 'SQUEAL · registered at revision 0\nKnown failures: 0; 0 of 1 test file is current (run on the files as they are now), and `squeal status` counts the rest.';
const failure = `SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'`;
const recovery = `SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs).

PASS  [app] x.test.mjs > linked
      FAIL -> PASS
      at x.test.mjs:9:1`;

async function cut(name) {
  writeFileSync(`${home}/${name}`, '');
  const end = Date.now()+12000;
  while (!existsSync(`${home}/${name}.done`)) {
    assert(Date.now() < end, name);
    await delay(5);
  }
}

async function sdk(promptAsync) {
  const directory = binding.root, worktree = binding.root;
  const calls = [];
  const lookups = [];
  const session = {
    get: async ({path}) => {lookups.push(path.id); return {data: {id:path.id}};},
    promptAsync: async request => {calls.push(request.body); return promptAsync?.(request);},
  };
  const hooks = await squealPlugin({directory, worktree, binding, bin:'/pkg/bin', path:'/sdk'})(
    {directory, worktree, client:{session}});
  let seq = 0;
  async function message(sessionID='chat', text='hello') {
    const id = `m${++seq}`;
    const original = {id:'prt_zz', type:'text', text};
    const parts = [original];
    await hooks['chat.message']({sessionID}, {message:{id,sessionID}, parts});
    if (parts.length === 1) return null;
    assert.deepEqual(parts,[original,{id:'prt_zzz', messageID:id,sessionID,type:'text',text:parts[1].text,synthetic:true}]);
    return parts[1].text;
  }
  async function after(sessionID='chat') {
    const output = {output:'done'};
    await hooks['tool.execute.after']({sessionID,tool:'read'},output);
    return output.output;
  }
  const event = (type,properties) => hooks.event({event:{type,properties}});
  return {hooks, message, after, event, lookups, calls};
}

async function messages() {
  assert.equal(process.cwd(),cwd);
  assert.notEqual(cwd,binding.root);
  const {hooks,message,after,event,lookups,calls} = await sdk();
  await event('session.created', {info:{id:'leaf',parentID:'chat'}});
  assert.equal(await message('leaf'),header);
  assert.equal(await message(),header);
  assert.deepEqual(lookups,['chat']);
  const system = [];
  await hooks['experimental.chat.system.transform']({}, {system});
  assert.deepEqual(system,[primer]);
  const env = {};
  await hooks['shell.env']({sessionID:'leaf'}, {env});
  assert.deepEqual(env,{PATH:'/pkg/bin:/sdk',OPENCODE_SESSION_ID:'chat',OPENCODE_AGENT_ID:'leaf'});
  assert.equal(await message(),null);
  const before = workdir => hooks['tool.execute.before']({sessionID:'chat',tool:'bash'},
    {args:{command:'node --test x.test.mjs',workdir}});
  await before(cwd);
  await assert.rejects(before('.'), {message:`The command did not run. Squeal holds current results at revision 0 for the 1 test file it runs (x.test.mjs): 2 checks passed, no known failures, none inherited.
Squeal does not cover typecheck, build, or test suites it is not configured for. Run the command again to run it anyway; it will not be stopped again this session.`});
  await before('.');
  await before('.');
  await cut('registered');
  assert.equal(await after('leaf'),`done\n\n${failure}`);
  assert.equal(await message(),failure);
  assert.equal(await after(), 'done');
  assert.equal(await message('leaf'),null);
  await cut('failed');
  assert.equal(await message('leaf'),recovery);
  assert.equal(await after(),`done\n\n${recovery}`);
  assert.equal(await message(),null);
  assert.equal(await after('leaf'),'done');
  await cut('recovered');
  await event('session.idle',{sessionID:'leaf'});
  await cut('childIdle');
  await event('session.deleted',{info:{id:'chat'}});
  assert.deepEqual(calls,[]);
}

try {
  await ({messages})[scenario]();
  process.stdout.write(JSON.stringify('done'));
} catch (error) {
  process.stdout.write(JSON.stringify(error.stack));
}
