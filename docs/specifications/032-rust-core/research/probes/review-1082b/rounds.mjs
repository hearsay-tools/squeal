// Review 032-1082 (second reviewer): counted rounds A, B and the fault cases.
// node rounds.mjs <built> <version> <mode: a|b|fault:<names>|live:<name>> <seed> <rounds> <out>
// Only on a disposable GitHub runner.
import { spawnSync, spawn } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync, chmodSync, utimesSync, statSync, renameSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { FEATURES, build, changeOf, drawable, put } from './fixture.mjs';
if (process.env.GITHUB_ACTIONS !== 'true') throw new Error('GitHub runner only');
const [builtArg, version, mode, seedArg, countArg, outArg] = process.argv.slice(2);
const built = resolve(builtArg), out = resolve(outArg), seed = Number(seedArg), count = Number(countArg);
const end = Date.now() + Number(process.env.MINUTES ?? 8) * 60000;
const commit = readFileSync(join(built, 'source-commit.txt'), 'utf8').trim();
const isHead = !commit.startsWith('859935cb75');
/** `live:<name>`: mode `a` whose live change is always of this feature. */
const liveOnly = mode.startsWith('live:') ? mode.slice(5) : '';
const faults = mode.startsWith('fault:') ? mode.slice(6).split(',') : [];
mkdirSync(out, { recursive: true });
const root = join(process.env.RUNNER_TEMP, `r-${process.pid}`);
for (const p of ['', 'home', 'tmp', 'run', 'state', 'cache']) mkdirSync(join(root, p), { mode: 0o700 });
const env = { PATH: process.env.PATH, HOME: join(root, 'home'), TMPDIR: join(root, 'tmp'), XDG_RUNTIME_DIR: join(root, 'run'),
  XDG_STATE_HOME: join(root, 'state'), XDG_CACHE_HOME: join(root, 'cache'), GIT_CONFIG_NOSYSTEM: '1', GIT_NO_REPLACE_OBJECTS: '1', CI: 'true',
  SQUEAL_RUNNER_HOST: join(built, 'plugins/claude-code/dist/cli/squeal.mjs') };
let state = seed * 7919 + 17;
const random = () => { state = (state + 0x6d2b79f5) | 0; let t = Math.imul(state ^ (state >>> 15), 1 | state); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = list => list[Math.floor(random() * list.length)];
const sleep = ms => new Promise(r => setTimeout(r, ms));
function run(bin, args, cwd, ok = true) {
  const r = spawnSync(bin, args, { cwd, env, encoding: 'utf8', timeout: 90000, maxBuffer: 64 << 20 });
  if (ok && r.status !== 0) throw new Error(`${bin} ${args.join(' ')}: ${r.status} ${r.signal}\n${r.stdout}\n${r.stderr}`);
  return r;
}
const git = (cwd, ...args) => run('git', ['-c', 'user.name=Review', '-c', 'user.email=review@example.invalid', '-c', 'commit.gpgsign=false', ...args], cwd).stdout.trim();
const squeal = (cwd, ...args) => run(join(built, 'squeal'), args, cwd, false);
let TESTS;
const storeOf = common => join(common, 'squeal');
/** One answer for each test file, whose own check fails alone where it cannot be loaded. */
function byFile(rows) {
  const files = new Map();
  for (const r of rows) { const l = files.get(r.path) ?? []; files.set(r.path, l); l.push(r); }
  return [...files].map(([path, all]) => {
    const now = all.filter(r => r.validity === 'current' && !r.pending_phase && r.outcome !== 'unknown');
    if (now.some(r => r.outcome === 'fail') || now.length === all.length) return { path, outcome: now.some(r => r.outcome === 'fail') ? 'fail' : 'pass', validity: 'current', pending_phase: null };
    return all.find(r => !now.includes(r));
  });
}
function snapshot(cwd, common) {
  const path = join(storeOf(common), 'store.sqlite');
  if (!existsSync(path)) return null;
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    db.exec('PRAGMA busy_timeout=2000');
    const wt = db.prepare('SELECT id FROM worktrees WHERE root=?').get(cwd);
    if (!wt) return null;
    return { id: wt.id,
      files: db.prepare('SELECT path,closure_paths FROM test_files WHERE updated_by=? ORDER BY path').all(wt.id),
      keys: db.prepare('SELECT path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY path').all(wt.id),
      states: byFile(db.prepare("SELECT c.test_path AS path,s.outcome,s.validity,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? ORDER BY c.test_path").all(wt.id)) };
  } catch (e) { return { error: String(e), keys: [], states: [], files: [] }; } finally { db.close(); }
}
const ready = s => s?.keys.length === TESTS && s.keys.every(k => k.key && !k.pending) && s.states.length === TESTS && s.states.every(x => x.validity === 'current' && !x.pending_phase && x.outcome !== 'unknown');
/** The same answer for `quiet` ms. */
async function settled(cwd, common, label, quiet = 700, most = 75000) {
  const until = Date.now() + most;
  let last = '', since = 0, s;
  while (Date.now() < until) {
    s = snapshot(cwd, common);
    const now = ready(s) ? JSON.stringify([s.keys, s.states]) : '';
    if (now === '' || now !== last) { last = now; since = Date.now(); }
    else if (Date.now() - since >= quiet) return s;
    await sleep(100);
  }
  const left = { keys: s?.keys.length, noKey: s?.keys.filter(k => !k.key || k.pending).length, states: s?.states.length, notCurrent: s?.states.filter(x => x.validity !== 'current' || x.pending_phase).slice(0, 5) };
  throw new Error(`not settled: ${label}: ${JSON.stringify(left)}`);
}
function log(common, id) {
  const path = join(storeOf(common), 'logs', `daemon-${id}.log`);
  return existsSync(path) ? readFileSync(path, 'utf8') : '';
}
const taken = text => [...text.matchAll(/walks of test files: (\d+) taken over from other worktrees, (\d+) refused, (\d+) always made here; (\d+) made here/g)].map(m => m.slice(1).map(Number));
const storedLines = text => [...text.matchAll(/walks of test files: (\d+) of (\d+) stored/g)].map(m => m.slice(1).map(Number));
/** In the background, so that several can go at once. */
function plain(cwd, label) {
  const report = join(root, `${label}.json`);
  return new Promise((done, fail) => {
    const p = spawn('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${report}`], { cwd, env, stdio: 'ignore' });
    p.on('error', fail);
    p.on('exit', () => { try {
      const d = JSON.parse(readFileSync(report, 'utf8'));
      if (d.testResults.length !== TESTS) return fail(new Error(`plain Vitest saw ${d.testResults.length} files`));
      done(new Map(d.testResults.map(f => [relative(cwd, f.name), f.status === 'passed' ? 'pass' : 'fail'])));
    } catch (e) { fail(e); } });
  });
}
/** What Squeal calls current against what plain Vitest says. */
const wrong = (s, truth) => s.states.filter(x => x.outcome !== truth.get(x.path)).map(x => `${x.path} ${x.outcome} is ${truth.get(x.path)}`);
const total = {};
const add = (k, n = 1) => { total[k] = (total[k] ?? 0) + n; };
const note = row => { appendFileSync(join(out, 'rounds.jsonl'), JSON.stringify(row) + '\n'); };
const featureOf = path => path.split('/').pop().split('-')[1];
const count_ = list => { const c = {}; for (const x of list) c[x] = (c[x] ?? 0) + 1; return c; };

// ---- worktree 1
const one = join(root, 'one'); mkdirSync(one);
git(one, 'init', '-q');
TESTS = build(one, version, { faults, projects: seed % 4 === 3 }).tests;
run('pnpm', ['install'], one);
git(one, 'add', '-A'); git(one, 'commit', '-qm', 'fixture');
const common = join(one, '.git');
const summary = { commit, version, mode, seed, tests: TESTS, projects: seed % 4 === 3, status: 'not completed', total };
let serial = 0;
async function tree(name = `w${serial++}`) {
  const w = join(root, name);
  git(one, 'worktree', 'add', '-q', '--detach', w, 'HEAD');
  run('pnpm', ['install', '--offline', '--frozen-lockfile'], w);
  return w;
}
/** The same content in a clone of its own, which has no walks of others. */
async function alone(w, name) {
  const f = join(root, name);
  run('cp', ['-a', w, f], root); rmSync(join(f, '.git'), { recursive: true, force: true });
  git(f, 'init', '-q'); git(f, 'add', '-A'); git(f, 'commit', '-qm', 'same');
  squeal(f, 'start');
  try { return await settled(f, join(f, '.git'), 'fresh'); }
  finally { squeal(f, 'stop'); if (!process.env.KEEP) rmSync(f, { recursive: true, force: true }); }
}
function compare(here, fresh) {
  const keys = new Map(fresh.keys.map(k => [k.path, k.key])), paths = new Map(fresh.files.map(f => [f.path, f.closure_paths]));
  const sorted = t => JSON.stringify(JSON.parse(t).sort());
  return { keys: here.keys.filter(k => k.key !== keys.get(k.path)).map(k => k.path),
    inputs: here.files.filter(f => paths.has(f.path) && sorted(f.closure_paths) !== sorted(paths.get(f.path))).map(f => f.path), inputRows: here.files.length };
}
function drop(w) { squeal(w, 'stop'); try { git(one, 'worktree', 'remove', '--force', w); } catch { rmSync(w, { recursive: true, force: true }); git(one, 'worktree', 'prune'); } }
function draw(n) {
  const all = drawable(faults), got = [];
  while (got.length < Math.min(n, faults.length || n)) { const d = pick(all); if (!got.some(g => g.feature === d.feature) && d.feature !== liveOnly) got.push(d); }
  return got;
}
/** Settles, and gives a difference from plain Vitest more time before it counts. */
async function judge(w, truth, label) {
  let s = await settled(w, common, label), bad = wrong(s, truth);
  for (let i = 0; bad.length && i < 8; i++) { await sleep(1000); s = await settled(w, common, label); bad = wrong(s, truth); }
  return { s, bad };
}
/** The clone's daemon: no command of ours runs at the same time, and the lone clones have ended theirs. */
const daemon = () => {
  const own = run('pgrep', ['-f', `^${built}/squeal( |$)`], root, false).stdout.split('\n').filter(Boolean).map(Number);
  return own[0] ?? 0;
};
const walks = join(storeOf(common), 'walks');

async function roundA(k) {
  const row = { round: k, value: k % 2 }, w = await tree();
  row.drawn = faults.length ? draw(faults.length) : draw(1 + Math.floor(random() * 3));
  for (const d of row.drawn) changeOf(d).make(w, row.value);
  const flips = row.drawn.map(d => changeOf(d));
  const start = squeal(w, 'start'); if (start.status) row.start = start.stderr;
  const early = await settled(w, common, 'taking');
  const freshOf = alone(w, `${relative(root, w)}-f`);
  const fresh = await freshOf;
  const truth = await plain(w, 'before');
  const first = await judge(w, truth, 'first');
  row.taken = taken(log(common, first.s.id));
  row.valid = !isHead || (row.taken[0]?.[0] ?? 0) > 0;
  row.compare = compare(first.s, fresh); row.earlyKeys = compare(early, fresh).keys.length;
  row.wrongNow = first.bad; row.freshWrong = wrong(fresh, truth);
  // A change of another feature, while the runner here has transformed next to nothing.
  const others = drawable([]).filter(d => liveOnly ? d.feature === liveOnly : !row.drawn.some(g => g.feature === d.feature));
  row.live = pick(others); changeOf(row.live).make(w, 0);
  row.liveWait = squeal(w, 'status', '--wait', '60000', changeOf(row.live).at).status;
  const between = await plain(w, 'live'); row.wrongLive = (await judge(w, between, 'live')).bad;
  row.liveTaken = taken(log(common, first.s.id));
  row.liveMoved = [...between].filter(([p, o]) => truth.get(p) !== o).length;
  for (const f of flips) put(w, f.at, f.text(1 - row.value));
  const wait = squeal(w, 'status', '--wait', '60000', ...flips.map(f => f.at)); row.wait = wait.status;
  const after = await plain(w, 'after');
  const last = await judge(w, after, 'after');
  row.moved = [...after].filter(([p, o]) => between.get(p) !== o).length;
  row.wrongAfter = last.bad;
  drop(w);
  return row;
}

const KINDS = ['edit', 'kill', 'branch', 'store-edit', 'toggle', 'late-name', 'damage'];
async function roundB(k) {
  const kind = KINDS[k % KINDS.length], row = { round: k, kind, value: k % 2 };
  const w = await tree(), [d, d2] = draw(2);
  row.drawn = [d, d2]; row.at = Math.floor(random() * 1800);
  changeOf(d).make(w, row.value);
  const after = async () => { await sleep(row.at); };
  let judged = w;
  const second = async () => { const x = await tree(); changeOf(d).make(x, row.value); return x; };
  if (kind === 'edit') { squeal(w, 'start'); await after(); changeOf(d2).make(w, row.value); }
  else if (kind === 'kill') {
    squeal(w, 'start'); await after(); const pid = daemon(); row.pid = pid;
    if (pid) process.kill(pid, 'SIGKILL'); await sleep(200); changeOf(d2).make(w, row.value); row.again = squeal(w, 'start').status;
  } else if (kind === 'branch') {
    git(w, 'checkout', '-q', '-b', `b${k}`); git(w, 'add', '-A'); git(w, 'commit', '-qm', 'one');
    git(w, 'checkout', '-q', '-b', `c${k}`); changeOf(d2).make(w, row.value); git(w, 'add', '-A'); git(w, 'commit', '-qm', 'two');
    git(w, 'checkout', '-q', `b${k}`);
    squeal(w, 'start'); await after(); git(w, 'checkout', '-q', `c${k}`); await sleep(random() * 400); git(w, 'checkout', '-q', `b${k}`);
  } else if (kind === 'store-edit') {
    // w walks and stores while it is edited; another tree of the last content takes over.
    squeal(w, 'start'); await after(); changeOf(d2).make(w, row.value);
    if (random() < 0.5) { const pid = daemon(); await sleep(random() * 300); if (pid) process.kill(pid, 'SIGKILL'); await sleep(100); }
    judged = await second(); changeOf(d2).make(judged, row.value); squeal(judged, 'start');
  } else if (kind === 'toggle') {
    // A base of the tsconfig is another one for a moment of the listing, then restored with its old time.
    const file = join(w, 'tsconfig.base.json'), old = readFileSync(file), time = statSync(file);
    squeal(w, 'start'); await after();
    writeFileSync(file, '{"compilerOptions":{"verbatimModuleSyntax":true}}\n'); await sleep(random() * 700);
    writeFileSync(file, old); utimesSync(file, time.atime, time.mtime);
    await settled(w, common, 'toggled'); await sleep(500);
    judged = await second(); squeal(judged, 'start');
  } else if (kind === 'late-name') {
    // A file comes beside another one in the last moments of the listing; the daemon ends once the walks are stored.
    const lines = () => { const s = snapshot(w, common); return s?.id ? storedLines(log(common, s.id)).length : 0; };
    squeal(w, 'start'); await after(); changeOf(d2).make(w, row.value);
    const until = Date.now() + 6000; while (isHead && !lines() && Date.now() < until) await sleep(5);
    const pid = daemon(); if (pid) process.kill(pid, 'SIGKILL'); await sleep(100);
    judged = await second(); changeOf(d2).make(judged, row.value); squeal(judged, 'start');
  } else {
    row.damage = pick(['cut', 'garbage', 'swap', 'folder', 'no-read', 'no-write', 'file', 'empty', 'leftover']);
    const files = existsSync(walks) ? readdirSync(walks).filter(f => f.endsWith('.walks')).map(f => join(walks, f)) : [];
    row.files = files.length;
    if (isHead && existsSync(walks)) {
      for (const f of files) {
        const b = readFileSync(f);
        if (row.damage === 'cut') writeFileSync(f, b.subarray(0, Math.floor(b.length * random())));
        if (row.damage === 'garbage') { b[Math.floor(b.length * random())] ^= 0x55; writeFileSync(f, b); }
        if (row.damage === 'empty') writeFileSync(f, '');
        if (row.damage === 'folder') { rmSync(f); mkdirSync(f); }
        if (row.damage === 'no-read') chmodSync(f, 0);
      }
      if (row.damage === 'swap' && files.length > 1) { renameSync(files[0], `${files[0]}.x`); renameSync(files[1], files[0]); renameSync(`${files[0]}.x`, files[1]); }
      if (row.damage === 'no-write') chmodSync(walks, 0o500);
      if (row.damage === 'file') { rmSync(walks, { recursive: true }); writeFileSync(walks, 'not a folder'); }
      if (row.damage === 'leftover') { writeFileSync(join(walks, 'new.1'), 'half'); writeFileSync(join(walks, 'other.txt'), 'x'); }
    }
    row.start = squeal(w, 'start').status;
  }
  let s = await settled(judged, common, kind, 1500);
  const fresh = await alone(judged, `${relative(root, judged)}-f`);
  const truth = await plain(judged, 'b');
  const j = await judge(judged, truth, kind); s = j.s;
  row.taken = taken(log(common, s.id)); row.stored = storedLines(log(common, s.id));
  row.valid = (!isHead || row.taken.some(t => t[0] > 0) || kind === 'damage') && (kind !== 'kill' || row.pid > 0);
  row.compare = compare(s, fresh); row.wrongNow = j.bad; row.freshWrong = wrong(fresh, truth); row.wrongAfter = [];
  row.status = squeal(judged, 'status', '--json').status; row.daemon = daemon() > 0;
  if (kind === 'damage') { // whole again for the next round
    if (existsSync(walks)) { if (statSync(walks).isDirectory()) chmodSync(walks, 0o700); rmSync(walks, { recursive: true, force: true }); }
    const again = await tree(); squeal(again, 'start'); await settled(again, common, 'again'); drop(again);
  }
  drop(judged); if (judged !== w) drop(w);
  return row;
}

try {
  squeal(one, 'start');
  const s = await settled(one, common, 'one');
  const truth = await plain(one, 'one'); const bad = wrong(s, truth);
  if (bad.length || [...truth.values()].includes('fail')) throw new Error(`the first worktree is not right: ${bad} ${[...truth].filter(([, o]) => o === 'fail')}`);
  for (let i = 0; isHead && i < 100 && !storedLines(log(common, s.id)).length; i++) await sleep(100);
  summary.first = { taken: taken(log(common, s.id)), stored: storedLines(log(common, s.id)) };
  for (let k = 0; k < count && Date.now() < end; k++) {
    const began = Date.now();
    try {
      const row = await (mode === 'b' ? roundB : roundA)(k);
      row.ms = Date.now() - began; note(row);
      add('rounds'); if (row.valid) add('valid');
      add('takenWalks', row.taken.reduce((n, t) => n + t[0], 0)); add('refusedWalks', row.taken.reduce((n, t) => n + t[1], 0));
      add('comparedKeys', TESTS); add('comparedInputs', row.compare.inputRows);
      for (const [name, list] of [['otherKeys', row.compare.keys], ['otherInputs', row.compare.inputs], ['wrongNow', row.wrongNow], ['wrongLive', row.wrongLive ?? []], ['wrongAfter', row.wrongAfter], ['freshWrong', row.freshWrong]])
        if (list.length) { add(name, list.length); add(`${name}Rounds`); console.log(k, row.kind ?? '', name, JSON.stringify(row.drawn), name === 'wrongLive' ? JSON.stringify(row.live) : '', JSON.stringify(count_(list.map(featureOf)))); }
      add('wrongPass', [...row.wrongNow, ...(row.wrongLive ?? []), ...row.wrongAfter].filter(t => t.includes(' pass is ')).length);
      add('moved', row.moved ?? 0); add('liveMoved', row.liveMoved ?? 0);
    } catch (e) { add('errors'); note({ round: k, error: String(e.stack).slice(0, 3000) }); console.log(k, String(e).slice(0, 600)); if ((total.errors ?? 0) > 3) throw e; }
  }
  summary.status = 'completed';
} catch (e) { summary.status = 'probe error'; summary.error = String(e.stack).slice(0, 4000); }
finally {
  try { squeal(one, 'stop'); } catch {}
  const logs = join(storeOf(common), 'logs'); if (existsSync(logs)) run('cp', ['-r', logs, join(out, 'logs')], root, false);
  if (existsSync(walks)) summary.walks = readdirSync(walks).map(f => [f.slice(0, 8), statSync(join(walks, f)).size]);
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 2)); console.log(JSON.stringify(summary));
}
process.exit(summary.status === 'completed' ? 0 : 2);
