// Throwaway research probe: real CLI, synthetic daemon. No provider or real daemon runs.
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, realpathSync, rmSync, readFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { spawn, execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { loadavg, availableParallelism } from 'node:os';

const cli = resolve(process.argv[2] ?? 'plugins/claude-code/dist/cli/squeal.mjs');
const load = loadavg();
if (load[0] > availableParallelism()) throw new Error('Host load above CPU count; skipped');
const temp = mkdtempSync('/tmp/sq346-');
const root = join(temp, 'repo');
mkdirSync(root);
execFileSync('git', ['init', '-q', root]);
const id = createHash('sha256').update(realpathSync(root)).digest('hex').slice(0, 16);
const socket = join(temp, `squeal-${id}.sock`);
const startedAt = Date.now();
let phase = 'ready';
let stops = 0;
let pings = 0;
let resolveFirst;
const firstStop = new Promise((resolve) => { resolveFirst = resolve; });
const children = new Set();
const server = createServer((connection) => {
  let buffer = '';
  connection.setEncoding('utf8');
  connection.on('error', () => {});
  connection.on('data', (data) => {
    buffer += data;
    if (!buffer.includes('\n')) return;
    const request = JSON.parse(buffer.split('\n')[0]);
    let response;
    if (request.type === 'ping') {
      pings++;
      response = { schemaVersion: 1, ok: true, type: 'ping', pid: process.pid,
        root, worktreeId: id, squealVersion: '0.1.704', startedAt, phase };
    } else if (request.type === 'stop') {
      stops++;
      phase = 'stopping';
      response = { schemaVersion: 1, ok: true, type: 'stop' };
      resolveFirst();
    } else throw new Error(`Unexpected request ${request.type}`);
    connection.end(`${JSON.stringify(response)}\n`);
  });
});

function stop(label) {
  return new Promise((resolve) => {
    const begin = performance.now();
    let firstOutputMs = null;
    let stdout = '';
    let stderr = '';
    const child = spawn(process.execPath, ['--disable-warning=ExperimentalWarning', cli, 'stop', root], {
      cwd: root, env: { ...process.env, XDG_RUNTIME_DIR: temp, SQUEAL_DAEMON_CHILD: '' },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    children.add(child);
    const timer = setTimeout(() => child.kill('SIGKILL'), 70000);
    child.stdout.on('data', (data) => {
      firstOutputMs ??= Math.round(performance.now() - begin);
      stdout += data;
    });
    child.stderr.on('data', (data) => { stderr += data; });
    child.on('close', (code, signal) => {
      clearTimeout(timer);
      children.delete(child);
      resolve({ label, code, signal, elapsedMs: Math.round(performance.now() - begin),
        firstStdoutMs: firstOutputMs, stdout: stdout.replaceAll(root, '<fixture>'),
        stderr: stderr.replaceAll(root, '<fixture>') });
    });
  });
}

try {
  await new Promise((resolve) => server.listen(socket, resolve));
  console.log(JSON.stringify({ date: new Date().toISOString(), node: process.version,
    load, cpus: availableParallelism(),
    cliSha256: createHash('sha256').update(readFileSync(cli)).digest('hex') }));
  const first = stop('first stop against ready socket');
  await firstStop;
  const second = stop('second stop against stopping socket');
  for (const result of await Promise.all([first, second])) console.log(JSON.stringify(result));
  await new Promise((resolve) => server.close(resolve));
  console.log(JSON.stringify(await stop('later stop after socket closed')));
  console.log(JSON.stringify({ stopRequests: stops, pingRequests: pings, remoteCalls: 0 }));
} finally {
  for (const child of children) child.kill('SIGKILL');
  server.close();
  rmSync(temp, { recursive: true, force: true });
}
