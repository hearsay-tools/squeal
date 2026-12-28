// Review 032-1082, last round. Written for this review; the snapshot of the store
// follows the probe of the round before (review-1082b/rounds.mjs).
// node probe.mjs <head build> <base build> <mode A|B> <kinds, comma> <seed> <rounds> <out>
// Each round compares worktree b (head binary) with a clone of the same files that the
// BASE binary keyed and ran, and with plain Vitest. Only on a GitHub runner.
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
if (process.env.GITHUB_ACTIONS !== 'true') throw new Error('GitHub runner only');
const [headArg, baseArg, mode, kindArg, seedArg, countArg, outArg] = process.argv.slice(2);
// Mode L: one late round of each kind, L-base with the base binary in every place.
const HEAD = resolve(mode === 'L-base' ? baseArg : headArg), BASE = resolve(baseArg), out = resolve(outArg), seed = Number(seedArg);
const kinds = kindArg.split(','), end = Date.now() + Number(process.env.MINUTES ?? 7.5) * 60000;
mkdirSync(out, { recursive: true });
const root = join(process.env.RUNNER_TEMP, `r-${process.pid}`);
const envOf = (built, name) => {
  const at = join(root, `env-${name}`);
  for (const p of ['home', 'tmp', 'run', 'state', 'cache']) mkdirSync(join(at, p), { recursive: true, mode: 0o700 });
  return { PATH: process.env.PATH, HOME: join(at, 'home'), TMPDIR: join(at, 'tmp'), XDG_RUNTIME_DIR: join(at, 'run'), XDG_STATE_HOME: join(at, 'state'),
    XDG_CACHE_HOME: join(at, 'cache'), GIT_CONFIG_NOSYSTEM: '1', GIT_NO_REPLACE_OBJECTS: '1', CI: 'true', SQUEAL_RUNNER_HOST: join(built, 'plugins/claude-code/dist/cli/squeal.mjs') };
};
mkdirSync(root, { mode: 0o700 });
const env = envOf(HEAD, 'head'), baseEnv = envOf(BASE, 'base');
let state = seed * 7919 + 17;
const random = () => { state = (state + 0x6d2b79f5) | 0; let t = Math.imul(state ^ (state >>> 15), 1 | state); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const put = (cwd, path, text) => { const p = join(cwd, path); mkdirSync(dirname(p), { recursive: true }); writeFileSync(p, text); };
function run(bin, args, cwd, ok = true, e = env) {
  const r = spawnSync(bin, args, { cwd, env: e, encoding: 'utf8', timeout: 90000, maxBuffer: 64 << 20 });
  if (ok && r.status !== 0) throw new Error(`${bin} ${args.join(' ')}: ${r.status} ${r.signal}\n${r.stdout}\n${r.stderr}`);
  return r;
}
const git = (cwd, ...a) => run('git', ['-c', 'user.name=R', '-c', 'user.email=r@example.invalid', '-c', 'commit.gpgsign=false', ...a], cwd).stdout.trim();
const squeal = (cwd, ...a) => run(join(HEAD, 'squeal'), a, cwd, false);
const later = (cwd, ...a) => new Promise(done => {
  const p = spawn(join(HEAD, 'squeal'), a, { cwd, env }), began = Date.now(); let text = '';
  for (const s of [p.stdout, p.stderr]) s.on('data', b => text += b);
  const stop = setTimeout(() => p.kill('SIGKILL'), 120000);
  p.on('close', (code, signal) => { clearTimeout(stop); done({ code, signal, ms: Date.now() - began, at: Date.now(), text: text.slice(-1500) }); });
});

// ---- the project. src/s<n> is slow to resolve where node_modules/.slow says so.
const CONFIG = `import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
const at = import.meta.dirname + '/';
const text = f => { try { return readFileSync(at + 'node_modules/' + f, 'utf8').trim(); } catch { return ''; } };
export default {
  plugins: [{ name: 'late', configResolved(c) {
    const alias = c.plugins.find(p => p.name === 'alias'), old = alias.resolveId, next = old?.handler ?? old;
    alias.resolveId = async function (id, ...rest) {
      if (/s\\d+\\.mjs$/.test(id)) appendFileSync(at + 'node_modules/.trace', Date.now() + ' ' + process.pid + ' walk ' + id + '\\n');
      const special = id === './pick.mjs' || id === './hid.mjs';
      if (special || /(^|\\/)s\\d+\\.mjs$/.test(id)) {
        const ms = Number((special && text('.slowpick')) || text('.slow') || 0);
        if (ms) { writeFileSync(at + 'node_modules/.walker', String(process.pid)); await new Promise(d => setTimeout(d, ms)); }
      }
      if (id === './pick.mjs') return at + 'src/' + text('.pick') + '.mjs';
      if (id === './hid.mjs' && text('.hid')) return at + text('.hid');
      return next?.call(this, id, ...rest);
    };
  } }],
  test: { cache: false, include: ['t/*.test.mjs'], maxWorkers: 4, testTimeout: 60000 },
};
`;
const maybe = to => `import all from './all.mjs';\nconst v = await import('${to}').then(m => m.default, () => 1);\nexport default all * v;\n`;
const SPECIAL = ["import all from './all.mjs';\nimport v from './pick.mjs';\nexport default all * v;\n", maybe('./hid.mjs'), maybe('./maybe.mjs'), maybe('only-here'), maybe('only-above')];
const CASES = { pick: 0, hidden: 1, local: 2, pkg: 3, above: 4 };
const testFile = n => `t/t${n}.test.mjs`;
const testText = n => `import { appendFileSync, readFileSync } from 'node:fs';\nimport { expect, test } from 'vitest';\nimport v from '../src/s${n}.mjs';\nlet ms = 0; try { ms = Number(readFileSync(import.meta.dirname + '/../node_modules/.testslow', 'utf8')); } catch {}\ntest('t${n}', async () => { appendFileSync(import.meta.dirname + '/../node_modules/.trace', Date.now() + ' ' + process.pid + ' test ${n}\\n'); if (${n < 10} && ms) await new Promise(d => setTimeout(d, ms)); expect(v).toBe(1); });\n`;
function build(cwd, tests) {
  mkdirSync(cwd, { recursive: true }); git(cwd, 'init', '-q');
  put(cwd, '.gitignore', 'node_modules\n');
  put(cwd, 'package.json', JSON.stringify({ private: true, type: 'module', packageManager: 'pnpm@12.15.0', devDependencies: { vitest: '5.0.3', vite: '8.4.0' } }, null, 2) + '\n');
  put(cwd, 'pnpm-workspace.yaml', 'packages:\n  - "."\nallowBuilds:\n  esbuild: true\n');
  put(cwd, 'squeal.config.json', JSON.stringify({ baseline: { onStart: 'lookup-then-run-missing' }, coverage: { enabled: false }, complexity: { enabled: false }, vitest: {} }));
  put(cwd, 'vitest.config.mjs', CONFIG);
  put(cwd, 'src/all.mjs', 'export default 1;\n'); put(cwd, 'src/one.mjs', 'export default 1;\n'); put(cwd, 'src/two.mjs', 'export default 0;\n');
  for (let n = 0; n < tests; n++) { put(cwd, `src/s${n}.mjs`, SPECIAL[n < 10 ? n % 5 : 9] ?? "import all from './all.mjs';\nexport default all;\n"); put(cwd, testFile(n), testText(n)); }
  run('pnpm', ['install'], cwd);
  put(cwd, 'node_modules/.pick', 'one');
  git(cwd, 'add', '-A'); git(cwd, 'commit', '-qm', 'fixture');
}
function tree(one, at) {
  git(one, 'worktree', 'add', '-q', '--detach', at, 'HEAD');
  run('pnpm', ['install', '--offline', '--frozen-lockfile'], at); put(at, 'node_modules/.pick', 'one'); return at;
}

// ---- what Squeal has
function snapshot(cwd, common) {
  const path = join(common, 'squeal/store.sqlite'); if (!existsSync(path)) return null;
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    db.exec('PRAGMA busy_timeout=2000');
    const wt = db.prepare('SELECT id FROM worktrees WHERE root=?').get(cwd); if (!wt) return null;
    const keys = db.prepare('SELECT path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY path').all(wt.id);
    const states = db.prepare('SELECT c.test_path AS path,s.outcome,s.validity,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? ORDER BY c.test_path').all(wt.id);
    const files = new Map(); for (const r of states) files.set(r.path, [...(files.get(r.path) ?? []), r]);
    const now = r => r.validity === 'current' && !r.pending_phase && r.outcome !== 'unknown';
    const results = {}; for (const [p, all] of files) { const c = all.filter(now); results[p] = c.some(r => r.outcome === 'fail') ? 'fail' : c.length === all.length ? 'pass' : 'open'; }
    return { id: wt.id, keys: Object.fromEntries(keys.map(k => [k.path, k.key && !k.pending ? k.key : null])), results };
  } catch { return null; } finally { db.close(); }
}
const logOf = (common, id) => { const p = join(common, `squeal/logs/daemon-${id}.log`); return existsSync(p) ? readFileSync(p, 'utf8') : ''; };
const nums = (text, re) => [...text.matchAll(re)].map(m => m.slice(1).map(Number));
const takenOf = t => nums(t, /walks of test files: (\d+) taken over from other worktrees, (\d+) refused, (\d+) always made here; (\d+) made here/g);
const confirmedOf = t => nums(t, /all confirmed here ([.\d]+) s .*?: (\d+) the same, (\d+) not/g);
const isOpen = t => (takenOf(t).at(-1)?.[0] ?? 0) > 0 && t.lastIndexOf('taken over from other worktrees') > t.lastIndexOf('all confirmed here');
/** Every test has a key and a result, nothing waits for a confirmation, and that for `quiet` ms. */
const LONG = mode.startsWith('L') ? 270000 : 90000;
async function settled(cwd, common, tests, seen, most = LONG, quiet = 700) {
  const until = Date.now() + most; let last = '', since = 0, s, open;
  while (Date.now() < until) {
    s = snapshot(cwd, common); open = s && isOpen(logOf(common, s.id)); seen?.(s, open);
    const ok = s && !open && Object.keys(s.keys).length === tests && Object.values(s.keys).every(Boolean) && Object.keys(s.results).length === tests && !Object.values(s.results).includes('open');
    const now = ok ? JSON.stringify([s.keys, s.results]) : '';
    if (!now || now !== last) { last = now; since = Date.now(); } else if (Date.now() - since >= quiet) return { ...s, ok: true };
    await sleep(60);
  }
  const v = Object.values(s?.results ?? {});
  return { ...s, ok: false, why: { open, keys: Object.values(s?.keys ?? {}).filter(Boolean).length, results: v.length, waiting: v.filter(x => x === 'open').length, tests, log: s ? logOf(common, s.id).slice(-2500) : '' } };
}
function plain(cwd) {
  const report = join(root, `plain-${Math.random()}.json`);
  run('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${report}`], cwd, false);
  return Object.fromEntries(JSON.parse(readFileSync(report, 'utf8')).testResults.map(f => [relative(cwd, f.name), f.status === 'passed' ? 'pass' : 'fail']));
}
/** The base binary on a copy of the same files, in a clone of its own. */
async function onBase(cwd, tests) {
  const f = join(dirname(cwd), 'fresh'); rmSync(f, { recursive: true, force: true });
  run('cp', ['-a', cwd, f], root); rmSync(join(f, '.git'), { recursive: true, force: true });
  for (const x of ['.slow', '.slowpick', '.testslow', '.walker']) rmSync(join(f, 'node_modules', x), { force: true });
  git(f, 'init', '-q'); git(f, 'add', '-A'); git(f, 'commit', '-qm', 'same');
  const sq = (...a) => run(join(BASE, 'squeal'), a, f, false, baseEnv);
  sq('start');
  try { return await settled(f, join(f, '.git'), tests, undefined, 60000); } finally { sq('stop'); rmSync(f, { recursive: true, force: true }); }
}
const differ = (a, b) => Object.keys({ ...a, ...b }).filter(k => a?.[k] !== b?.[k]).map(k => `${k}: ${String(a?.[k]).slice(0, 12)} / ${String(b?.[k]).slice(0, 12)}`);
function unslow(w) { for (const x of ['.slow', '.slowpick', '.testslow']) rmSync(join(w, 'node_modules', x), { force: true }); }
function drop(one, w) { squeal(w, 'stop'); try { git(one, 'worktree', 'remove', '--force', w); } catch { rmSync(w, { recursive: true, force: true }); git(one, 'worktree', 'prune'); } }
const alive = pid => { try { process.kill(pid, 0); return true; } catch { return false; } };
const daemonPid = () => Number(run('pgrep', ['-f', `^${HEAD}/squeal( |$)`], root, false).stdout.split('\n').filter(Boolean).at(0) ?? 0);

/** Compares b with the base and with plain Vitest, and prints both sides. */
async function judge(row, w, common, tests, seen) {
  const began = Date.now(), s = await settled(w, common, tests, seen);
  row.settledMs = Date.now() - began; row.settled = s.ok; if (!s.ok) row.why = s.why;
  const text = logOf(common, s.id);
  if (mode.startsWith('L')) {
    const db = new DatabaseSync(join(common, 'squeal/store.sqlite'), { readOnly: true });
    try { row.runTable = db.prepare('SELECT * FROM runs WHERE worktree_id=?').all(s.id).map(x => JSON.stringify(x).slice(0, 500)); } catch (e) { row.runTable = String(e); } finally { db.close(); }
    const t = join(w, 'node_modules/.trace'); row.events = existsSync(t) ? readFileSync(t, 'utf8') : ''; row.log = text; row.began = began;
  }
  row.taken = takenOf(text); row.confirmed = confirmedOf(text); row.corrected = [...text.matchAll(/the one of (\S+) is another here/g)].map(m => m[1]);
  unslow(w);
  const base = await onBase(w, tests), truth = plain(w);
  row.baseSettled = base.ok; if (!base.ok) row.baseWhy = base.why;
  const fails = r => Object.entries(r ?? {}).filter(x => x[1] === 'fail').map(x => x[0]).sort();
  row.compared = { keys: Object.keys(base.keys ?? {}).length, otherKeys: differ(s.keys, base.keys), otherResults: differ(s.results, truth), baseOtherResults: differ(base.results, truth), failsHere: fails(s.results), failsPlain: fails(truth), failsBase: fails(base.results) };
  row.wrong = row.settled && row.baseSettled && !!(row.compared.otherKeys.length + row.compared.otherResults.length);
  return { s, truth };
}
const watch = (row, at, faults, w) => (s, open) => {
  if (!s) return; const now = Date.now() - at;
  if (w && mode.startsWith('L') && now - (row.trace?.at(-1).at ?? -9e9) > 3000) {
    const v = Object.values(s.results), text = squeal(w, 'status').stdout.split('\n').slice(0, 12).join(' | ');
    (row.trace ??= []).push({ at: now, open, rows: Object.keys(s.keys).length, keyed: Object.values(s.keys).filter(Boolean).length, pass: v.filter(x => x === 'pass').length, fail: v.filter(x => x === 'fail').length, status: text.slice(0, 700) });
  }
  if (open) row.openSeen = true;
  const old = faults.filter(p => s.results[p] === 'pass');
  if (old.length) { row.oldPassFrom ??= now; row.oldPassTo = now; row.oldPassMost = Math.max(row.oldPassMost ?? 0, old.length); if (!open) row.oldPassClosed = (row.oldPassClosed ?? 0) + 1; }
};
async function untilOpen(w, common, seen, most = 30000) {
  const until = Date.now() + most;
  while (Date.now() < until) { const s = snapshot(w, common); if (s) { const t = logOf(common, s.id); seen?.(s, isOpen(t)); if (isOpen(t)) return s; if (takenOf(t).length) return null; } await sleep(20); }
  return null;
}
/** A third worktree like the first: a result that b saved at a wrong key would show here. */
async function third(row, one, common, tests, at) {
  const c = tree(one, at); squeal(c, 'start');
  const s = await settled(c, common, tests); const truth = plain(c);
  row.third = { settled: s.ok, otherResults: differ(s.results, truth), taken: takenOf(logOf(common, s.id)) };
  if (s.ok && row.third.otherResults.length) row.wrong = true;
  if (!s.ok) row.third.why = s.why;
  drop(one, c);
}

// ---- A
const ACT = {
  edit(c) { put(c.w, 'src/s15.mjs', 'export default 0;\n'); put(c.w, 'src/two.mjs', `export default 0; // ${c.k}\n`); put(c.w, 'src/s16.mjs', `import all from './all.mjs';\nexport default all; // ${c.k}\n`); },
  partial(c) { put(c.w, 'vitest.config.mjs', CONFIG + `// ${seed} ${c.k}\n`); put(c.w, 'src/s15.mjs', `export default ${c.k % 2}; // p\n`); c.runs.push(later(c.w, 'run', 'tests', testFile(15), '--wait', '100000')); },
  added(c) { const n = c.tests++; put(c.w, `src/s${n}.mjs`, 'export default 0;\n'); put(c.w, testFile(n), testText(n)); c.runs.push(later(c.w, 'run', 'tests', testFile(n), '--wait', '100000')); },
  run(c) { c.runs.push(later(c.w, 'run', 'tests', testFile(0), testFile(20), '--wait', '100000')); },
  stop(c) { c.row.stop = squeal(c.w, 'stop').status; squeal(c.w, 'start'); },
  runner(c) { const p = Number(readFileSync(join(c.w, 'node_modules/.walker'), 'utf8')); c.row.killed = [p, alive(p)]; try { process.kill(p, 'SIGKILL'); } catch {} },
  async daemon(c) { const p = daemonPid(); c.row.daemon = p; if (!p) throw new Error('no daemon'); process.kill(p, 'SIGKILL'); await sleep(200); squeal(c.w, 'start'); },
};
async function roundA(k, row, one, tests) {
  const common = join(one, '.git'), w = tree(one, join(root, `a${k}`)), c = { w, k, tests, row, runs: [] };
  put(w, 'node_modules/.pick', 'two'); put(w, 'src/only-hid.mjs', 'export default 0;\n'); put(w, 'node_modules/.hid', 'src/only-hid.mjs');
  put(w, 'node_modules/.slow', tests > 200 ? '300' : '900');
  const at = Date.now(), seen = watch(row, at, [0, 1, 5, 6].map(testFile));
  squeal(w, 'start');
  if (!await untilOpen(w, common, seen)) throw new Error('no confirmation seen');
  row.delay = Math.floor(random() * 3000); await sleep(row.delay);
  row.openAtAct = isOpen(logOf(common, snapshot(w, common).id));
  const acts = row.kind.split('+');
  for (const a of acts) { await ACT[a](c); if (acts.length > 1) await sleep(Math.floor(random() * 250)); }
  const early = Date.now(); squeal(w, 'status'); row.statusMs = Date.now() - early;
  row.openAfterAct = isOpen(logOf(common, snapshot(w, common).id));
  const { truth } = await judge(row, w, common, c.tests, seen);
  row.runs = (await Promise.all(c.runs)).map(r => ({ code: r.code, signal: r.signal, ms: r.ms, tail: r.text.slice(-500) }));
  // 0 is an answer for a test that fails only if the daemon that gave it was not ours to end.
  const target = acts.includes('partial') ? [testFile(15)] : acts.includes('added') ? [testFile(tests)] : acts.includes('run') ? [testFile(0), testFile(20)] : [];
  if (row.runs.some(r => r.code === 0) && target.some(t => truth[t] === 'fail')) { row.wrong = true; row.runWrong = true; }
  row.valid = row.openAtAct; drop(one, w);
}

// ---- B: <case>:<plain|late|kill|all>
async function roundB(k, row) {
  const [name, how] = row.kind.split(':'), tests = 30, base = join(root, `b${k}`), one = join(base, 'one'), common = join(one, '.git');
  build(one, tests);
  const slow = { late: '4000', both: '15000', slow15: '15000', both3: '3000' }[how];
  if (slow) put(one, 'node_modules/.testslow', slow);
  squeal(one, 'start');
  const until = Date.now() + 40000; let id;
  while (Date.now() < until) { id ??= snapshot(one, common)?.id; if (id && (mode === 'L-base' ? Object.values(snapshot(one, common).keys).filter(Boolean).length === tests || Object.keys(snapshot(one, common).keys).length === tests : /of \d+ stored for other/.test(logOf(common, id)))) break; await sleep(50); }
  row.first = [takenOf(logOf(common, id)), nums(logOf(common, id), /(\d+) of (\d+) stored/g)];
  if (!slow) { const s = await settled(one, common, tests); row.oneSettled = s.ok; }
  const w = tree(one, join(base, 'above/b')); const n = CASES[name], faults = [testFile(n), testFile(n + 5)];
  if (name === 'pick') put(w, 'node_modules/.pick', 'two');
  if (name === 'hidden') { put(w, 'src/only-hid.mjs', 'export default 0;\n'); put(w, 'node_modules/.hid', 'src/only-hid.mjs'); }
  if (name === 'local') put(w, 'src/maybe.mjs', 'export default 0;\n');
  const pack = (at, p) => { put(at, `node_modules/${p}/package.json`, JSON.stringify({ name: p, version: '1.0.0', type: 'module', main: './index.js' })); put(at, `node_modules/${p}/index.js`, 'export default 0;\n'); };
  if (name === 'pkg') pack(w, 'only-here');
  if (name === 'above') pack(join(base, 'above'), 'only-above');
  put(w, 'node_modules/.slow', '700'); if (how === 'late') { put(w, 'node_modules/.slowpick', '9000'); put(w, 'node_modules/.testslow', '15000'); }
  // Without a slow resolver: only ten tests of 15 s in both worktrees. `both3`: of 3 s. `slow15`: the resolver as in the other cases.
  if (how.startsWith('both')) rmSync(join(w, 'node_modules/.slow'));
  if (how === 'both' || how === 'slow15') put(w, 'node_modules/.testslow', '15000');
  if (how === 'both3') put(w, 'node_modules/.testslow', '3000');
  const at = Date.now(), seen = watch(row, at, faults, w);
  if (how === 'all') {
    const all = later(w, 'run', '--all', '--wait', '100000');
    const s = await untilOpen(w, common, seen); row.opened = !!s;
    const began = Date.now(); const r = squeal(w, 'status'); row.statusMs = Date.now() - began; row.statusOpen = s ? isOpen(logOf(common, s.id)) : null; row.statusCode = r.status;
    const r2 = await all; row.runs = [{ code: r2.code, ms: r2.ms, tail: r2.text.slice(-500) }];
    row.openAtAnswer = isOpen(logOf(common, snapshot(w, common).id));
    if (r2.code === 0 || row.openAtAnswer) { row.wrong = true; row.runWrong = true; }
  } else {
    squeal(w, 'start'); const s = mode === 'L-base' ? null : await untilOpen(w, common, seen); row.opened = !!s;
    if (how === 'kill') { row.delay = Math.floor(random() * 2500); await sleep(row.delay); row.openAtAct = s && isOpen(logOf(common, s.id)); await ACT.daemon({ w, row }); }
  }
  const bad = row.runWrong; await judge(row, w, common, tests, seen); row.wrong ||= !!bad;
  row.faultsFail = faults.every(f => row.compared.failsHere.includes(f)) && row.compared.failsPlain.length === 2;
  drop(one, w); if (slow) { unslow(one); const s = await settled(one, common, tests); row.oneSettled = s.ok; }
  await third(row, one, common, tests, join(base, 'c'));
  squeal(one, 'stop'); row.valid = row.first[1].length > 0 && row.taken.some(t => t[0] > 0);
  if (!process.env.KEEP) rmSync(base, { recursive: true, force: true });
}

const total = {}; const add = (k, n = 1) => { total[k] = (total[k] ?? 0) + n; };
const summary = { head: readFileSync(join(HEAD, 'source-commit.txt'), 'utf8').trim(), base: readFileSync(join(BASE, 'source-commit.txt'), 'utf8').trim(), mode, kinds, seed, total, status: 'not completed' };
let one, tests = kinds.some(x => /partial|added/.test(x)) ? 212 : 40, failed = 0;
try {
  if (mode === 'A') {
    one = join(root, 'one'); build(one, tests); squeal(one, 'start');
    const s = await settled(one, join(one, '.git'), tests); if (!s.ok) throw new Error(`first worktree: ${JSON.stringify(s.why)}`);
    for (let i = 0; i < 100 && !/of \d+ stored for other/.test(logOf(join(one, '.git'), s.id)); i++) await sleep(100);
    summary.first = nums(logOf(join(one, '.git'), s.id), /(\d+) of (\d+) stored/g); summary.firstWrong = differ(s.results, plain(one));
  }
  for (let k = 0; k < Number(countArg) && Date.now() < end; k++) {
    const row = { round: k, seed, kind: kinds[k % kinds.length] }, began = Date.now();
    try { await (mode === 'A' ? roundA(k, row, one, tests) : roundB(k, row)); }
    catch (e) { row.error = String(e.stack).slice(0, 1500); add('probeErrors'); if (++failed > 3) throw e; }
    row.ms = Date.now() - began; appendFileSync(join(out, 'rounds.jsonl'), JSON.stringify(row) + '\n'); console.log(JSON.stringify(row).slice(0, 9000));
    add('rounds'); if (row.valid) add('valid'); if (row.settled === false) add('unsettled'); if (row.baseSettled === false) add('baseUnsettled'); if (row.wrong) add('wrong');
  }
  if (mode === 'A') { const row = { kind: 'third' }; await third(row, one, join(one, '.git'), tests, join(root, 'c')); summary.third = row; if (row.wrong) add('wrong'); }
  summary.status = 'completed';
} catch (e) { summary.status = 'probe error'; summary.error = String(e.stack).slice(0, 3000); }
finally {
  if (one) { try { squeal(one, 'stop'); cpSync(join(one, '.git/squeal/logs'), join(out, 'logs'), { recursive: true }); } catch {} }
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 1)); console.log('SUMMARY ' + JSON.stringify(summary));
}
process.exit(summary.status === 'completed' && !total.wrong ? 0 : 2);
