// One plain Vitest run for each change and value: is each fixture what it says?
import { build, drawable, changeOf, FEATURES } from './fixture.mjs';
import { cpSync, mkdirSync, rmSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join, relative } from 'node:path';
const [version, dir, only] = process.argv.slice(2);
const faults = Object.keys(FEATURES).filter(n => FEATURES[n].fault);
const env = { PATH: process.env.PATH, HOME: join(dir, 'home'), TMPDIR: dir, CI: 'true', HTTPS_PROXY: process.env.HTTPS_PROXY ?? '', HTTP_PROXY: process.env.HTTP_PROXY ?? '' };
if (process.env.NODE_EXTRA_CA_CERTS) env.NODE_EXTRA_CA_CERTS = process.env.NODE_EXTRA_CA_CERTS;
const root = join(dir, 'p'); mkdirSync(root, { recursive: true }); mkdirSync(env.HOME, { recursive: true });
const { tests, testOf } = build(root, version, { per: 1, faults });
const inst = spawnSync('pnpm', ['install'], { cwd: root, env, encoding: 'utf8' });
if (inst.status) { console.log(inst.stdout, inst.stderr); process.exit(1); }
function run(cwd) {
  const out = join(dir, 'r.json'); rmSync(out, { force: true });
  const r = spawnSync('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${out}`], { cwd, env, encoding: 'utf8' });
  const d = JSON.parse(readFileSync(out, 'utf8'));
  return { total: d.numTotalTests, bad: d.testResults.filter(f => f.status === 'failed').map(f => relative(cwd, f.name) + ': ' + (f.message || f.assertionResults.map(a => a.failureMessages).join()).slice(0, 160)) };
}
console.log('tests', tests, JSON.stringify(run(root)));
for (const d of [...drawable([]), ...drawable(faults)]) {
  if (only && !only.split(',').includes(d.feature)) continue;
  const row = [];
  for (const v of [1, 0]) {
    const w = join(dir, 'w'); rmSync(w, { recursive: true, force: true });
    cpSync(root, w, { recursive: true, verbatimSymlinks: true });
    changeOf(d).make(w, v); const r = run(w); row.push(r);
  }
  const names = row[1].bad.map(b => b.split('-')[1]);
  console.log(d.feature, d.change, row[0].bad.length === 0 && names.includes(d.feature) ? 'OK' : 'WRONG', names.join(), row[0].bad.length ? row[0].bad : '');
}
