// Throwaway research probe: no daemon or configured remote is contacted.
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import { syncBuiltinESMExports } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const scratch = await fs.mkdtemp(join(tmpdir(), 'squeal-issue-355-'));
const originalRead = fs.readFile;
let heldPath;
let signalHeld;
let releaseRead;
let gate;
fs.readFile = async function (path, ...args) {
  if (String(path) === heldPath) {
    signalHeld();
    await gate;
  }
  return originalRead.call(this, path, ...args);
};
syncBuiltinESMExports();

const { createTreeHost } = await import('../../../../../../src/core/runner-host/remote/tree-host.ts');
const { runNodeTest } = await import('../../../../../../src/runners/node-test/run/run.ts');

try {
  const root = join(scratch, 'root');
  await fs.mkdir(root);
  await fs.writeFile(join(root, 'sample.test.cjs'), "require('node:test').test('passes', () => {});\n");
  const tree = createTreeHost(root, () => {});
  const project = { name: 'root:test:unit', node: process.execPath, argv: [], env: {}, include: ['*.test.cjs'] };
  const files = [{ project: project.name, path: 'sample.test.cjs' }];
  async function prepared(id) {
    const dir = await tree.runDir(id);
    const logDir = join(dir, 'node-test', encodeURIComponent(project.name));
    const result = await runNodeTest({ root, project, files, logDir, timeoutMs: 10000 });
    assert.equal(result.report.end, 'completed');
    assert.equal(result.report.completedFiles.length, 1);
    assert.ok(result.report.results.every(r => r.outcome === 'pass'));
    return { dir, logDir, result };
  }
  const control = await prepared('control');
  const controlLogs = await tree.logs(control.dir);
  console.log(JSON.stringify({ case: 'sequential-control', end: control.result.report.end, checks: control.result.report.results.length, logs: controlLogs.length }));

  const overlap = await prepared('held-read');
  const graph = (await fs.readdir(overlap.logDir)).find(name => /^graph-0-\d+\.ndjson$/.test(name));
  assert.ok(graph);
  heldPath = join(overlap.logDir, graph);
  const held = new Promise(resolve => { signalHeld = resolve; });
  gate = new Promise(resolve => { releaseRead = resolve; });
  const collected = tree.logs(overlap.dir).then(logs => ({ logs }), error => ({ error }));
  await held;
  await tree.runDir('next-while-collecting');
  const graphStillExists = await fs.access(heldPath).then(() => true, () => false);
  releaseRead();
  const answer = await collected;
  assert.equal(graphStillExists, false);
  assert.equal(answer.error?.code, 'ENOENT');
  console.log(JSON.stringify({ case: 'controlled-overlap', runnerEnd: overlap.result.report.end, checks: overlap.result.report.results.length, graphStillExists, code: answer.error.code, syscall: answer.error.syscall, missing: answer.error.path.replace(scratch, '<scratch>') }));
  heldPath = undefined;

  let failures = 0;
  const errors = [];
  for (let i = 0; i < 10; i++) {
    const trial = await prepared(`natural-${i}`);
    const reading = tree.logs(trial.dir).then(() => null, error => error);
    await tree.runDir(`concurrent-${i}`);
    const error = await reading;
    if (error) {
      failures++;
      errors.push({ code: error.code, syscall: error.syscall, missing: error.path?.replace(scratch, '<scratch>') });
    }
  }
  console.log(JSON.stringify({ case: 'ungated-overlap', trials: 10, failures, errors }));
} finally {
  fs.readFile = originalRead;
  syncBuiltinESMExports();
  await fs.rm(scratch, { recursive: true, force: true });
}
