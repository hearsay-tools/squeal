// What Squeal says after an env file is edited while its daemon runs.
// node probe.mjs <beta|stable> <package folder> <template with node_modules> <form> <rounds> <out.jsonl>
// HEAL: the ways to heal, of all, force, source, restart, restartforce, wait. DEFAULTS=1: Squeal's own settings. KEEP=1 keeps the folder.
// Everything is in a new folder of its own: HOME, XDG_*, the repository and so its store.
import { spawnSync, spawn } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { FORMS, write } from './forms.mjs';

const [label, packed, template, formName, roundsArg, outArg] = process.argv.slice(2);
const pack = resolve(packed), out = resolve(outArg), form = FORMS[formName];
if (!form) throw new Error(`no form ${formName}`);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const root = mkdtempSync(join(tmpdir(), 'env-'));
for (const p of ['home', 'tmp', 'run', 'state', 'cache', 'config', 'data']) mkdirSync(join(root, p), { mode: 0o700 });
const w = join(root, 'repo');
const env = { PATH: process.env.PATH, HOME: join(root, 'home'), TMPDIR: join(root, 'tmp'), XDG_RUNTIME_DIR: join(root, 'run'), XDG_STATE_HOME: join(root, 'state'),
  XDG_CACHE_HOME: join(root, 'cache'), XDG_CONFIG_HOME: join(root, 'config'), XDG_DATA_HOME: join(root, 'data'), GIT_CONFIG_NOSYSTEM: '1', GIT_NO_REPLACE_OBJECTS: '1', LANG: 'C.UTF-8',
  CLAUDE_PLUGIN_ROOT: pack, CLAUDE_PROJECT_DIR: w };
const call = (bin, args, input = '') => { const t = Date.now(); const r = spawnSync(bin, args, { cwd: w, env, input, encoding: 'utf8', timeout: 100000, maxBuffer: 32 << 20 });
  return { code: r.status, out: `${r.stdout}\n${r.stderr}`.trim(), ms: Date.now() - t }; };
const cli = label === 'beta' ? [join(pack, 'bin/squeal')] : ['node', '--disable-warning=ExperimentalWarning', join(pack, 'dist/cli/squeal.mjs')];
const squeal = (...args) => call(cli[0], [...cli.slice(1), ...args]);
const hookOf = name => label === 'beta' ? [cli[0], 'hook', 'claude-code', name] : ['node', '--disable-warning=ExperimentalWarning', join(pack, `dist/${name}.mjs`)];
function hook(kind, name, more = {}) {
  const [bin, ...args] = hookOf(name);
  return call(bin, args, JSON.stringify({ cwd: w, session_id: '11111111-2222-4333-8444-555555555555', hook_event_name: kind, ...more })).out.replaceAll('\\n', '\n');
}
const git = (...a) => { const r = call('git', ['-c', 'user.name=Probe', '-c', 'user.email=probe@example.invalid', '-c', 'commit.gpgsign=false', ...a]); if (r.code) throw new Error(r.out); };
const batch = (tool, file) => hook('PostToolBatch', 'post-tool-batch', { tool_calls: [{ tool_name: tool, tool_use_id: `t${Math.random()}`, tool_input: { file_path: join(w, file) } }] });
function states() {
  const path = join(w, '.git/squeal/store.sqlite');
  if (!existsSync(path)) return null;
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    db.exec('PRAGMA busy_timeout=2000');
    return db.prepare('SELECT c.test_path AS path,s.outcome,s.validity,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id ORDER BY c.test_path').all();
  } catch { return null; } finally { db.close(); }
}
function key() {
  const db = new DatabaseSync(join(w, '.git/squeal/store.sqlite'), { readOnly: true });
  try { return db.prepare("SELECT key FROM test_file_keys WHERE path='tests/form.test.ts'").get()?.key ?? null; } catch (e) { return String(e); } finally { db.close(); }
}
const said = () => { const s = (states() ?? []).filter(x => x.path === 'tests/form.test.ts'); return s.some(x => x.outcome === 'fail') ? `fail ${s[0].validity}` : s.length ? `${s[0].outcome} ${s[0].validity}` : 'nothing'; };
const ready = s => s && s.length >= 2 && s.every(x => x.validity === 'current' && !x.pending_phase && x.outcome !== 'unknown');
/** Current and the same for `quiet` ms, at least `least` ms after now. */
async function settle(least = 0, quiet = 2500, most = 70000) {
  const start = Date.now(); let last = '', since = start;
  while (Date.now() - start < most) {
    const s = states(), now = ready(s) ? JSON.stringify(s) : '';
    if (!now || now !== last) { last = now; since = Date.now(); }
    else if (Date.now() - since >= quiet && Date.now() - start >= least) return Date.now() - start;
    await sleep(100);
  }
  return -1;
}
const plain = () => new Promise(done => {
  const report = join(root, 'plain.json'); rmSync(report, { force: true });
  spawn('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${report}`], { cwd: w, env, stdio: 'ignore' })
    .on('exit', () => { try { done(JSON.parse(readFileSync(report, 'utf8')).testResults.map(f => `${f.name.split('/').pop()} ${f.status}`).sort().join(', ')); } catch (e) { done(String(e)); } });
});
const short = r => ({ code: r.code, ms: r.ms, out: r.out.slice(0, 1500) });
let serial = 0;
const good = () => form.set(w, 'good');
/** The env file is right, the daemon starts anew, everything passes. */
async function armed() {
  squeal('stop'); good(); put('src/used.ts', 'export const used = 1;\n'); put('src/apart.ts', 'export const apart = 1;\n');
  const s = squeal('start'); hook('SessionStart', 'session-start', { source: 'startup' });
  // With the default settings the daemon only looks results up at its start.
  if (process.env.DEFAULTS) squeal('run', '--all', '--wait');
  const ms = await settle(4000, 1500, 30000);
  if (ms < 0 || !said().startsWith('pass')) throw new Error(`not armed: ${ms} ${said()} ${s.out} ${JSON.stringify(states())}`);
  batch('Read', 'src/used.ts');
}
const put = (p, text) => write(w, p, text);
/** One edit of the env file that makes the test fail, and what is said then. */
async function edited(row) {
  const n = ++serial;
  hook('PreToolUse', 'pre-tool-use', { tool_name: 'Edit', tool_input: { file_path: join(w, form.file), old_string: 'good', new_string: 'bad' } });
  form.set(w, `bad${n}`);
  const texts = [batch('Edit', form.file)];
  row.wait = short(squeal('status', '--wait', '60000', form.file));
  row.settled = await settle(6000);
  texts.push(batch('Read', 'src/used.ts'));
  row.plain = await plain();
  row.status = short(squeal('status'));
  row.stop = hook('Stop', 'stop').slice(0, 800);
  row.hook = texts.filter(Boolean).join('\n--\n').slice(0, 1200);
  row.said = said();
}
const HEAL = {
  async all(row) { row.run = short(squeal('run', '--all', '--wait')); await settle(); },
  async force(row) { row.run = short(squeal('run', '--all', '--force', '--wait')); await settle(); },
  async source(row) {
    put('src/apart.ts', `export const apart = 1; // ${serial}\n`); batch('Edit', 'src/apart.ts'); squeal('status', '--wait', '60000', 'src/apart.ts'); await settle(4000); row.apart = said();
    put('src/used.ts', `export const used = 1; // ${serial}\n`); batch('Edit', 'src/used.ts'); row.run = short(squeal('status', '--wait', '60000', 'src/used.ts')); await settle(4000);
  },
  async wait(row) { await sleep(180000); row.run = short(squeal('status')); },
  /** A new daemon, and then every test again. */
  async restartforce(row) { squeal('stop'); squeal('start'); await settle(2000); row.run = short(squeal('run', '--all', '--force', '--wait')); await settle(); },
  async restart(row) { squeal('stop'); row.run = short(squeal('start')); await settle(2000); },
};
try {
  cpSync(resolve(template), w, { recursive: true, verbatimSymlinks: true });
  form.make(w); good();
  put('src/used.ts', 'export const used = 1;\n'); put('src/apart.ts', 'export const apart = 1;\n');
  put('tests/apart.test.ts', "import { expect, test } from 'vitest';\nimport { apart } from '../src/apart';\ntest('apart', () => { expect(apart).toBe(1); });\n");
  put('squeal.config.json', process.env.DEFAULTS ? '{}\n' : '{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false},"vitest":{}}\n');
  git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'fixture');
  for (let k = 0; k < Number(roundsArg); k++) for (const heal of (process.env.HEAL || 'all,force,source,restart').split(',')) {
    const row = { label, form: formName, round: k, heal, at: Date.now() };
    try {
      await armed(); row.keys = [key()]; await edited(row); row.keys.push(key());
      await HEAL[heal](row); row.after = said(); row.keys.push(key()); row.last = short(squeal('status')); row.hookAfter = batch('Read', 'src/used.ts').slice(0, 800);
    } catch (e) { row.error = String(e?.stack ?? e).slice(0, 1500); }
    row.ms = Date.now() - row.at;
    appendFileSync(out, JSON.stringify(row) + '\n');
    console.log(label, formName, k, heal, row.error ? row.error.slice(0, 300) : `plain [${row.plain}] wait ${row.wait.code} said [${row.said}] status ${row.status.code} hook ${/FAIL/.test(row.hook) ? 'FAIL' : 'silent'} stop ${/FAIL/.test(row.stop) ? 'FAIL' : 'silent'}${row.apart ? ` after another file's edit [${row.apart}]` : ''} run ${row.run.code} after [${row.after}] ${row.ms}ms`);
  }
} finally { squeal('stop'); if (!process.env.KEEP) rmSync(root, { recursive: true, force: true }); else console.log(root); }
