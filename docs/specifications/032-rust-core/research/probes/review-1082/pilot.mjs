// Independent row-1082 probe. Run only on a disposable GitHub runner.
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync, readFileSync, existsSync, readdirSync, cpSync, chmodSync } from 'node:fs';
import { resolve, dirname, join, relative } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const [bundleArg, version = '4.1.10', scenario = 'control', outArg = 'evidence'] = process.argv.slice(2);
if (process.env.GITHUB_ACTIONS !== 'true') throw new Error('GitHub runner only');
const bundle = resolve(bundleArg), out = resolve(outArg);
mkdirSync(out, { recursive: true });
const root = join(process.env.RUNNER_TEMP, `r1082-${process.pid}`);
mkdirSync(root, { mode: 0o700 });
const home = join(root, 'home');
for (const p of ['home', 'tmp', 'run', 'state', 'cache']) mkdirSync(join(root, p), { mode: 0o700 });
const env = { PATH: process.env.PATH, HOME: home, TMPDIR: join(root, 'tmp'),
  XDG_RUNTIME_DIR: join(root, 'run'), XDG_STATE_HOME: join(root, 'state'),
  XDG_CACHE_HOME: join(root, 'cache'), GIT_NO_REPLACE_OBJECTS: '1',
  GIT_CONFIG_NOSYSTEM: '1', CI: 'true', SQUEAL_RUNNER_HOST: join(bundle, 'plugins/claude-code/dist/cli/squeal.mjs') };
let command = 0;
function run(bin, args, cwd, ok = true) {
  const result = spawnSync(bin, args, { cwd, env, encoding: 'utf8', timeout: 95000, maxBuffer: 8 << 20 });
  writeFileSync(join(out, `${String(command++).padStart(3, '0')}-${bin.split('/').at(-1)}.json`), JSON.stringify({
    args, cwd: relative(root, cwd), status: result.status, signal: result.signal,
    error: result.error?.message, stdout: result.stdout, stderr: result.stderr,
  }, null, 2));
  if (ok && result.status !== 0) throw new Error(`${bin} ${args.join(' ')}: ${result.status}: ${result.stderr}\n${result.stdout}`);
  return result;
}
const git = (cwd, ...args) => run('git', args, cwd).stdout.trim();
function put(cwd, path, text) {
  const p = join(cwd, path); mkdirSync(dirname(p), { recursive: true }); writeFileSync(p, text);
}
const cli = join(bundle, 'squeal');
const squeal = (cwd, ...args) => run(cli, args, cwd, false);
const sleep = ms => new Promise(r => setTimeout(r, ms));
function dbPath(cwd) {
  const common = resolve(cwd, git(cwd, 'rev-parse', '--git-common-dir'));
  return join(common, 'squeal/store.sqlite');
}
function snapshot(cwd) {
  const path = dbPath(cwd);
  if (!existsSync(path)) return null;
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    const wt = db.prepare('SELECT id FROM worktrees WHERE root=?').get(cwd);
    if (!wt) return null;
    const files = db.prepare('SELECT project,path,closure_paths,complete,updated_by FROM test_files ORDER BY path').all();
    const keys = db.prepare('SELECT path,key,pending,revision FROM test_file_keys WHERE worktree_id=? ORDER BY path').all(wt.id);
    const states = db.prepare(`SELECT c.test_path AS path,s.outcome,s.validity,s.pending_phase,s.observed_at
      FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='test' ORDER BY c.test_path`).all(wt.id);
    const runs = db.prepare('SELECT id,test_files,started_at,ended_at,end_state FROM runs WHERE worktree_id=? ORDER BY started_at').all(wt.id);
    return { worktreeId: wt.id, files, keys, states, runs };
  } finally { db.close(); }
}
async function settled(cwd, label) {
  const end = Date.now() + 75000;
  let snap;
  while (Date.now() < end) {
    snap = snapshot(cwd);
    if (snap?.keys.length === 150 && snap.keys.every(k => k.key && !k.pending) &&
      snap.states.length === 150 && snap.states.every(s => s.validity === 'current' && !s.pending_phase)) {
      writeFileSync(join(out, `${label}-snapshot.json`), JSON.stringify(snap, null, 2)); return snap;
    }
    await sleep(200);
  }
  writeFileSync(join(out, `${label}-timeout.json`), JSON.stringify(snap, null, 2));
  const status = squeal(cwd, 'status', '--json');
  throw new Error(`not settled: ${label}: ${status.stdout}`);
}
function logs(cwd, label) {
  const log = join(dirname(dbPath(cwd)), 'logs');
  if (existsSync(log)) cpSync(log, join(out, `${label}-logs`), { recursive: true });
  let text = '';
  function collect(p) {
    for (const e of readdirSync(p, { withFileTypes: true })) {
      const at = join(p, e.name);
      if (e.isDirectory()) collect(at);
      else if (e.isFile() && e.name === `daemon-${snapshot(cwd)?.worktreeId}.log`) text += readFileSync(at, 'utf8');
    }
  }
  if (existsSync(log)) collect(log);
  return text;
}
function plain(cwd, label, expected) {
  const report = join(out, `${label}-vitest.json`);
  const r = run('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${report}`, '--maxWorkers=2'], cwd, false);
  let data;
  try { data = JSON.parse(readFileSync(report, 'utf8')); } catch { throw new Error(`plain Vitest gave no JSON: ${r.stdout}`); }
  if (data.numTotalTests !== 150 || (expected !== undefined && data.numFailedTests !== expected))
    throw new Error(`bad plain fixture: ${data.numTotalTests} tests, ${data.numFailedTests} failed, expected ${expected}`);
  return { exit: r.status, tests: data.numTotalTests, failed: data.numFailedTests,
    files: data.testResults.map(f => ({ path: relative(cwd, f.name), status: f.status })) };
}
function fixture(cwd) {
  mkdirSync(cwd); git(cwd, 'init', '-q');
  put(cwd, '.gitignore', 'node_modules\n.squeal-logs\n');
  put(cwd, 'package.json', JSON.stringify({ private: true, type: 'module', devDependencies: {
    vitest: version, ...(scenario === 'published-alias' ? { '@rollup/plugin-alias': '6.0.0' } : {}),
    ...(['react5', 'react6'].includes(scenario) ? { react: '19.2.0', 'react-dom': '19.2.0',
      '@vitejs/plugin-react': scenario === 'react5' ? '5.0.4' : '6.0.3' } : {}),
    ...(scenario === 'tailwind' ? { '@tailwindcss/vite': '4.3.2', tailwindcss: '4.3.2' } : {}),
  } }));
  put(cwd, 'squeal.config.json', JSON.stringify({ baseline: { onStart: 'lookup-then-run-missing' },
    coverage: { enabled: false }, complexity: { enabled: false }, vitest: {} }));
  const custom = scenario === 'plugin-name' ? `
    plugins: [{ name: 'vite:resolve-dev', enforce: 'pre', resolveId(id) {
      if (id === './choice') return resolve(here, readFileSync(resolve(here, 'route.txt'), 'utf8').trim());
    }}],` : scenario === 'published-alias' ? `
    plugins: [alias({ entries: [{ find: './choice', replacement: 'choice-entry',
      customResolver() { return resolve(here, readFileSync(resolve(here, 'route.txt'), 'utf8').trim()); }
    }] })],` : ['react5', 'react6'].includes(scenario) ? 'plugins: [react()],' : scenario === 'tailwind' ? 'plugins: [tailwindcss()],' : '';
  put(cwd, 'vitest.config.mjs', `import { defineConfig } from 'vitest/config';
${scenario === 'published-alias' ? "import alias from '@rollup/plugin-alias';" : ''}
${['react5', 'react6'].includes(scenario) ? "import react from '@vitejs/plugin-react';" : ''}
${scenario === 'tailwind' ? "import tailwindcss from '@tailwindcss/vite';" : ''}
import { readFileSync } from 'node:fs'; import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = fileURLToPath(new URL('.', import.meta.url));
export default defineConfig({${custom} test: { include: ['tests/*.test.js'], maxWorkers: 2,
${scenario === 'workspace' ? "projects: [{ extends: true, test: { name: 'left', include: ['tests/f0*.test.js'] } }, { extends: true, test: { name: 'right', include: ['tests/f1*.test.js'] } }]," : ''}
} });\n`);
  put(cwd, 'route.txt', 'src/alpha.js\n');
  put(cwd, 'src/alpha.js', 'export const value = 1;\n');
  put(cwd, 'src/beta.js', 'export const value = 1;\n');
  put(cwd, scenario === 'near-extension' ? 'src/choice.ts' : 'src/choice.js', 'export const value = 1;\n');
  if (['react5', 'react6'].includes(scenario)) {
    put(cwd, 'src/component.jsx', 'export default <span>probe</span>;\n');
    put(cwd, 'src/choice.js', "import component from './component.jsx'; export const value = component ? 1 : 0;\n");
  }
  if (scenario === 'tailwind') {
    put(cwd, 'src/theme.css', '@import "tailwindcss";\n');
    put(cwd, 'src/choice.js', "import './theme.css'; export const value = 1;\n");
  }
  for (let i = 0; i < 150; i++) {
    const chosen = i < 100 ? (['plugin-name', 'published-alias'].includes(scenario) ? './choice' : '../src/choice') : '../src/alpha.js';
    put(cwd, `tests/f${String(i).padStart(3, '0')}.test.js`, `import { test, expect } from 'vitest';
import { value } from '${chosen}';
test('value ${i}', () => expect(value).toBe(1));\n`);
  }
  run('pnpm', ['install'], cwd);
  git(cwd, 'add', '.'); git(cwd, '-c', 'user.name=Review', '-c', 'user.email=review@example.invalid', 'commit', '-qm', 'fixture');
}
const sourceCommit = readFileSync(join(bundle, 'source-commit.txt'), 'utf8').trim();
const summary = { version, scenario, sourceCommit, status: 'not completed' };
let w1, w2, fresh;
try {
  w1 = join(root, 'one'); fixture(w1);
  summary.initialPlain = plain(w1, 'one', 0);
  w2 = join(root, 'two'); git(w1, 'worktree', 'add', '--detach', w2, 'HEAD');
  run('pnpm', ['install', '--frozen-lockfile'], w2);
  if (['plugin-name', 'published-alias'].includes(scenario)) put(w2, 'route.txt', 'src/beta.js\n');
  else if (scenario === 'near-extension') put(w2, 'src/choice.js', 'export const value = 1;\n');
  else put(w2, 'note.txt', 'second worktree\n');
  summary.oneStart = squeal(w1, 'start').status;
  await settled(w1, 'one');
  // The cache writer is asynchronous. Require its successful log or fail this pilot.
  const waitUntil = Date.now() + 15000;
  let oneLog;
  do { oneLog = logs(w1, 'one'); if (sourceCommit.startsWith('859935cb75') || /\d+ of \d+ stored for other worktrees/.test(oneLog)) break; await sleep(200); } while (Date.now() < waitUntil);
  summary.stored = [...oneLog.matchAll(/(\d+) of (\d+) stored for other worktrees/g)].map(m => [Number(m[1]), Number(m[2])]);
  summary.twoStart = squeal(w2, 'start').status;
  const two = await settled(w2, 'two');
  await sleep(300);
  const twoLog = logs(w2, 'two');
  summary.takeovers = [...twoLog.matchAll(/(\d+) taken over from other worktrees, (\d+) refused/g)].map(m => ({ taken: +m[1], refused: +m[2] }));
  summary.beforePlain = plain(w2, 'two-before', 0);
  // Capture before the last-writer-wins closure table changes in another worktree.
  summary.foreignRows = two.files.filter(f => f.updated_by !== two.worktreeId).map(f => ({ path: f.path, updatedBy: f.updated_by }));
  summary.twoPaths = two.files.filter(f => f.updated_by === two.worktreeId).map(f => ({ path: f.path, paths: JSON.parse(f.closure_paths).sort() }));
  squeal(w2, 'stop'); squeal(w1, 'stop');
  // Fresh clone, same tracked content and uncommitted changes, no stored walks.
  fresh = join(root, 'fresh'); git(w1, 'clone', '--quiet', '--no-local', w1, fresh);
  run('pnpm', ['install', '--frozen-lockfile'], fresh);
  for (const f of ['route.txt', 'src/choice.js', 'note.txt']) if (existsSync(join(w2, f))) cpSync(join(w2, f), join(fresh, f));
  summary.freshStart = squeal(fresh, 'start').status;
  const freshSnap = await settled(fresh, 'fresh');
  summary.freshPaths = freshSnap.files.map(f => ({ path: f.path, paths: JSON.parse(f.closure_paths).sort() }));
  const by = new Map(summary.freshPaths.map(f => [f.path, f.paths]));
  summary.inputDifferences = summary.twoPaths.filter(f => JSON.stringify(f.paths) !== JSON.stringify(by.get(f.path))).map(f => ({ path: f.path, taken: f.paths, fresh: by.get(f.path) }));
  const freshKeys = new Map(freshSnap.keys.map(k => [k.path, k.key]));
  summary.keyDifferences = two.keys.filter(k => k.key !== freshKeys.get(k.path)).map(k => ({ path: k.path, taken: k.key, fresh: freshKeys.get(k.path) }));
  squeal(fresh, 'stop');
  // Return to the receiving worktree and change the newly relevant input.
  squeal(w2, 'start'); await settled(w2, 'two-restart');
  const changed = ['plugin-name', 'published-alias'].includes(scenario) ? 'src/beta.js' : 'src/choice.js';
  const before = snapshot(w2);
  put(w2, changed, 'export const value = 0;\n');
  const deadline = Date.now() + 25000;
  let after;
  do { await sleep(250); after = snapshot(w2); if (after?.states.filter(s => s.outcome === 'fail' && s.validity === 'current').length === 100) break; } while (Date.now() < deadline);
  summary.changed = changed;
  summary.changedPlain = plain(w2, 'two-changed', 100);
  summary.currentPassesAfterChange = after.states.filter(s => s.outcome === 'pass' && s.validity === 'current').length;
  summary.currentFailuresAfterChange = after.states.filter(s => s.outcome === 'fail' && s.validity === 'current').length;
  summary.newRuns = after.runs.filter(r => !before.runs.some(b => b.id === r.id));
  summary.wrongCurrentPasses = after.states.filter(s => s.outcome === 'pass' && s.validity === 'current' && summary.changedPlain.files.some(f => f.path === s.path && f.status === 'failed')).map(s => s.path);
  writeFileSync(join(out, 'two-after-snapshot.json'), JSON.stringify(after, null, 2));
  summary.status = 'completed';
} catch (e) { summary.status = 'probe error'; summary.error = e.stack; }
finally {
  for (const [label, cwd] of [['one-final', w1], ['two-final', w2], ['fresh-final', fresh]]) {
    if (cwd && existsSync(cwd)) { try { logs(cwd, label); squeal(cwd, 'stop'); } catch {} }
  }
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 2));
  console.log(JSON.stringify({ version, scenario, status: summary.status, error: summary.error,
    stored: summary.stored, takeovers: summary.takeovers, inputDifferences: summary.inputDifferences?.length,
    wrongCurrentPasses: summary.wrongCurrentPasses?.length, currentFailuresAfterChange: summary.currentFailuresAfterChange }));
  process.exitCode = summary.status === 'completed' ? 0 : 2;
}
