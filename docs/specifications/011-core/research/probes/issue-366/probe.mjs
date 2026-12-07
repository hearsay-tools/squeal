// Throwaway, dependency-free probe. Uses a new /tmp repository, never this checkout.
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir, cpus, loadavg } from 'node:os';
import { join } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
const cli = process.env.SQUEAL_CLI;
if (!cli) throw new Error('Set SQUEAL_CLI to the installed launcher');
console.log(JSON.stringify({ date: new Date().toISOString(), load: loadavg(), cpus: cpus().length, node: process.version }));
if (loadavg()[0] > cpus().length) throw new Error('Load exceeds CPU count; probe skipped');
const root = mkdtempSync(join(tmpdir(), 'squeal-issue-366-'));
const clean = s => s.replaceAll(root, '<fixture>').replaceAll(process.env.HOME, '~').replace(/CODEX_SESSION_ID \S+/g, 'CODEX_SESSION_ID <session>');
function run(cmd, args, expected) {
  console.log('$ ' + [cmd === cli ? 'squeal' : cmd, ...args].join(' '));
  const result = spawnSync(cmd, args, { cwd: root, encoding: 'utf8', timeout: 65000 });
  console.log(clean((result.stdout ?? '') + (result.stderr ?? '')));
  console.log('exit:', result.status);
  if (result.error) throw result.error;
  if (expected !== undefined && result.status !== expected) throw new Error('Unexpected exit');
  return result;
}
const write = (p, value) => writeFileSync(join(root, p), value);
mkdirSync(join(root, 'test')); mkdirSync(join(root, 'generated'));
write('package.json', '{"name":"issue-366-probe","private":true,"type":"module"}\n');
write('squeal.config.json', JSON.stringify({nodeTest:[{name:'unit',node:process.execPath,include:['test/*.test.mjs']}],checks:[{name:'unit-check',runner:'nodeTest',at:'edit'}],inputs:['generated/**'],coverage:{enabled:false}})+'\n');
write('test/tracked.test.mjs', `import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
test('all generated files are tracked', () => {
 const tracked = new Set(execFileSync('git',['ls-files'],{encoding:'utf8'}).trim().split('\\n'));
 const missing = readdirSync('generated').filter(name => !tracked.has('generated/'+name));
 assert.deepEqual(missing, []);
});
`);
write('generated/base.txt', 'base\n');
run('git',['init','-q'],0);
run('git',['config','user.name','Probe'],0);
run('git',['config','user.email','probe@example.invalid'],0);
run('git',['add','package.json','squeal.config.json','test/tracked.test.mjs','generated/base.txt'],0);
run('git',['-c','core.hooksPath=/dev/null','commit','-qm','base'],0);
run(cli,['--version'],0);
let daemon;
try {
 daemon=spawn(cli,['daemon',root],{cwd:root,stdio:['ignore','pipe','pipe']});
 let logs=''; daemon.stdout.on('data',d=>logs+=d); daemon.stderr.on('data',d=>logs+=d);
 await delay(1200);
 run(cli,['checks']);
 run(cli,['status','--wait','60000','test/tracked.test.mjs']);
 console.log('ACTION: create untracked generated/new.txt');
 write('generated/new.txt','new\n');
 run(cli,['status','--wait','60000','test/tracked.test.mjs']);
 run(cli,['status','--wait','60000','test/tracked.test.mjs']);
 run(cli,['why','all generated files are tracked']);
 run('node',['--test','test/tracked.test.mjs'],1);
 run('git',['add','generated/new.txt'],0);
 run('git',['-c','core.hooksPath=/dev/null','commit','-qm','track generated copy'],0);
 run('node',['--test','test/tracked.test.mjs'],0);
 run(cli,['status','--wait','60000','test/tracked.test.mjs']);
 run(cli,['status','--full']);
 run(cli,['why','all generated files are tracked']);
 console.log('DAEMON LOG\n'+clean(logs));
} finally {
 if (daemon) { daemon.kill('SIGTERM'); await delay(500); }
 rmSync(root,{recursive:true,force:true});
}
