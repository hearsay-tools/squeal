// Independent row-1160 local probe. Run from a checkout with node --import tsx.
// This exercises production adapter, observed-set storage and key components.
// It does not claim to test Rust daemon scheduling or remote report refusal.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync,
  realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const sourceRoot = realpathSync(process.env.REVIEW_ROOT || process.cwd());
const self = fileURLToPath(import.meta.url);
const source = (p, root = sourceRoot) => import(pathToFileURL(join(root, p)).href);
const ref = { project: '', path: 'a.test.mjs' };
const git = (root, args) => {
  const p = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (p.status !== 0) throw new Error(`git ${args.join(' ')}: ${p.stderr}`);
  return p.stdout;
};

// Every SQLite reader/writer has a short lifetime in this separate process.
if (process.argv[2] === '--store') {
  const request = JSON.parse(readFileSync(process.argv[3], 'utf8'));
  const { openStore, isStoreOpenFailure } = await source('src/core/store/open.ts');
  const { ObservedSets, Listings, listedDirectory, listingPath } = await source('src/core/keys/observed.ts');
  const { ModuleSets } = await source('src/core/keys/modules.ts');
  const { assembleClosure } = await source('src/core/keys/closure.ts');
  const { checkKey } = await source('src/core/keys/check-key.ts');
  const { environmentHash } = await source('src/core/keys/environment-hash.ts');
  const { blobHash } = await source('src/core/hash/blob.ts');
  const { recordsForFile } = await source('src/core/scheduler/records.ts');
  const { describeFailure } = await source('src/core/state/fingerprint.ts');
  const store = openStore(request.store, { busyTimeoutMs: 10000 });
  if (isStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
  try {
    const observed = new ObservedSets(store);
    const modules = new ModuleSets(store);
    store.transaction(() => {
      for (const row of request.report.observed || []) {
        observed.see(row.testFile, [...row.paths, ...(row.directories || []).map(listingPath)]);
        modules.mark(row.testFile, row.modules || []);
      }
      observed.write();
      modules.write();
    });
    const closure = assembleClosure(request.closure, [], observed.of(ref));
    const listings = new Listings(() => closure.paths.filter(p => !p.endsWith('/')), request.root);
    const hashOf = p => {
      const directory = listedDirectory(p);
      if (directory !== null) return listings.hashOf(directory);
      const at = join(request.root, p);
      if (!existsSync(at) || !statSync(at).isFile()) return null;
      return blobHash(readFileSync(at), 'sha1');
    };
    // The install is fixed throughout this probe. We isolate the changed
    // observed/closure components rather than claim a full engine key.
    const env = environmentHash({ squealVersion: 'probe', nodeVersion: process.version,
      platform: process.platform, arch: process.arch, installedDependencies: 'fixed-probe-install', env: {} },
      request.environment, hashOf);
    const key = checkKey(env, closure, hashOf);
    const records = recordsForFile({ ref, key, report: request.report, previousChecks: [],
      provenance: { worktreeId: 'local-probe', revision: request.step, commit: null,
        dirty: true, runId: request.report.runId || `probe-${request.step}`, recordedAt: request.step + 1 },
      describe: describeFailure });
    store.transaction(() => store.results.putMany(records));
    const verdicts = rows => rows.map(r => ({ check: r.check, outcome: r.outcome,
      fingerprint: r.fingerprint })).sort((a,b) => JSON.stringify(a.check).localeCompare(JSON.stringify(b.check)));
    const saved = verdicts(store.results.byKey(key, 0));
    assert.deepEqual(saved, verdicts(records));
    const out = { key, env, paths: closure.paths, observed: observed.of(ref),
      modules: modules.of(ref), records: saved };
    // An older production records consumer must ignore the additive marker.
    if (request.oldRoot) {
      const old = await source('src/core/scheduler/records.ts', request.oldRoot);
      const cleanReport = { ...request.report, observed: request.report.observed?.map(({ computedOnly, ...r }) => r) };
      const input = { ref, key, previousChecks: [], provenance: records[0].provenance,
        describe: describeFailure };
      assert.deepEqual(old.recordsForFile({ ...input, report: request.report }),
        old.recordsForFile({ ...input, report: cleanReport }));
      out.oldConsumerIgnoresMarker = true;
    }
    writeFileSync(request.output, JSON.stringify(out));
  } finally { store.close(); }
  process.exit(0);
}

const output = resolve(process.env.REVIEW_OUT || process.cwd());
mkdirSync(output, { recursive: true });
const raw = join(output, 'local-1160.jsonl');
const emit = row => appendFileSync(raw, JSON.stringify(row) + '\n');
assert(process.env.TMPDIR, 'TMPDIR must be explicitly set');
const sandbox = mkdtempSync(join(realpathSync(process.env.TMPDIR), 'review-1160-local-'));
const root = join(sandbox, 'project');
const open = new Set();
let failures = 0;
try {
  mkdirSync(join(root, 'build'), { recursive: true });
  symlinkSync(join(sourceRoot, 'node_modules'), join(root, 'node_modules'), 'dir');
  writeFileSync(join(root, 'package.json'), '{"name":"review-local","private":true,"type":"module"}');
  writeFileSync(join(root, '.gitignore'), 'build/\nnode_modules/\nprobe-logs/\n');
  writeFileSync(join(root, 'vitest.config.mjs'),
    'export default {test:{include:["a.test.mjs"],maxWorkers:1,teardownTimeout:10000}};');
  writeFileSync(join(root, 'a.test.mjs'), `import { test, expect } from 'vitest';
    test('computed ignored build parity', async () => {
      const entry = await import(/* @vite-ignore */ ['.', 'build', 'entry.mjs'].join('/'));
      expect(entry.value % 2).toBe(0);
    });\n`);
  writeFileSync(join(root, 'build/entry.mjs'), 'export { value } from "./value.mjs";\n');
  writeFileSync(join(root, 'build/value.mjs'), 'export const value = 2;\n');
  git(root, ['init', '-q']);
  git(root, ['add', '.gitignore', 'package.json', 'vitest.config.mjs', 'a.test.mjs']);
  git(root, ['-c', 'user.name=probe', '-c', 'user.email=probe@example.invalid', 'commit', '-qm', 'fixture']);
  assert.match(git(root, ['check-ignore', 'build/value.mjs']), /build\/value\.mjs/);

  const { createVitestAdapter } = await source('src/runners/vitest/index.ts');
  const make = async () => {
    const adapter = await createVitestAdapter({ root, observe: () => true, cache: false, maxWorkers: 1 });
    open.add(adapter);
    return adapter;
  };
  const close = async a => { await a.close(); open.delete(a); };
  const warm = await make();
  let random = 0x1160621;
  const next = () => { random ^= random << 13; random ^= random >>> 17; random ^= random << 5; return random >>> 0; };
  let previousKey;
  const projection = report => report.results.map(r => ({ check: r.check, outcome: r.outcome }));
  const storeResult = (side, step, report, closure, environment) => {
    const request = join(sandbox, 'request.json');
    const result = join(sandbox, 'response.json');
    const store = side === 'warm' ? join(sandbox, 'warm-store') : join(sandbox, `fresh-store-${step}`);
    mkdirSync(store, { recursive: true });
    writeFileSync(request, JSON.stringify({ store, root, step, report, closure, environment,
      output: result, oldRoot: process.env.REVIEW_OLD_ROOT || undefined }));
    const p = spawnSync(process.execPath, [...process.execArgv, self, '--store', request],
      { cwd: sourceRoot, env: process.env, encoding: 'utf8', timeout: 30000 });
    assert.equal(p.status, 0, `store subprocess: ${p.stdout}\n${p.stderr}`);
    return JSON.parse(readFileSync(result, 'utf8'));
  };
  // Initial state plus 60 edits. Alternating parity requires actual test
  // outcomes to change even while the test source remains unchanged.
  for (let step = 0; step <= 60; step++) {
    const value = step === 0 ? 2 : (next() % 100000) * 2 + step % 2;
    if (step > 0) {
      writeFileSync(join(root, 'build/value.mjs'), `export const value = ${value}; // edit ${step}\n`);
      await warm.invalidate([{ path: 'build/value.mjs', kind: 'change' }]);
    }
    const fresh = await make();
    const row = { group: 'local', step, value, expected: value % 2 ? 'fail' : 'pass' };
    try {
      const snapshots = [];
      for (const [side, adapter] of [['warm', warm], ['fresh', fresh]]) {
        const environment = (await adapter.environment()).find(e => e.project === '');
        assert(environment, 'project environment missing');
        const closure = await adapter.closure(ref);
        const report = await adapter.run([ref], { runId: randomUUID(),
          logDir: join(root, 'probe-logs', `${side}-${step}`), timeoutMs: 30000 });
        assert.equal(report.end, 'completed', JSON.stringify(report));
        assert.equal(report.results.length, 1, JSON.stringify(report));
        assert.equal(report.results[0].outcome, row.expected, JSON.stringify(report));
        assert(report.completedFiles.some(f => f.path === ref.path));
        const observed = report.observed?.find(o => o.testFile.path === ref.path);
        assert(observed?.paths.includes('build/entry.mjs'), JSON.stringify(observed));
        assert(observed?.paths.includes('build/value.mjs'), JSON.stringify(observed));
        assert(observed?.modules?.includes('build/value.mjs'), JSON.stringify(observed));
        const stored = storeResult(side, step, report, closure, environment);
        assert(stored.paths.includes('build/value.mjs'));
        snapshots.push({ stored, report: projection(report), observed });
      }
      assert.equal(snapshots[0].stored.key, snapshots[1].stored.key, 'warm/fresh keys differ');
      assert.deepEqual(snapshots[0].stored.records, snapshots[1].stored.records, 'warm/fresh saved verdicts differ');
      assert.deepEqual(snapshots[0].report, snapshots[1].report, 'warm/fresh actual outcomes differ');
      if (step > 0) assert.notEqual(snapshots[0].stored.key, previousKey, 'build edit did not change key');
      previousKey = snapshots[0].stored.key;
      Object.assign(row, { pass: true, warm: snapshots[0], fresh: snapshots[1] });
    } catch (error) {
      failures++;
      Object.assign(row, { pass: false, error: String(error.stack || error)
        .replaceAll(root, '<fixture>').replaceAll(sandbox, '<scratch>').replaceAll(sourceRoot, '<candidate>') });
    } finally { await close(fresh); }
    emit(row);
  }
  emit({ group: 'local-summary', rows: 61, randomEdits: 60, failures,
    tested: 'Production Vitest warm/fresh adapters; persisted ObservedSets/ModuleSets; assembleClosure, environmentHash and checkKey; result rows round-trip through real SQLite in separate short processes.',
    notTested: ['Rust daemon automatic edit scheduling', 'Full engine dependency key composition',
      'Old remote report refusal without computedOnly (remote matrix responsibility)',
      ...(process.env.REVIEW_OLD_ROOT ? [] : ['Old consumer ignoring additive field'])] });
  if (failures) process.exitCode = 1;
} catch (error) {
  emit({ group: 'local-infrastructure', pass: false, error: String(error.stack || error)
    .replaceAll(sandbox, '<scratch>').replaceAll(sourceRoot, '<candidate>') });
  process.exitCode = 2;
} finally {
  for (const adapter of open) { try { await adapter.close(); } catch { process.exitCode ||= 2; } }
  rmSync(sandbox, { recursive: true, force: true });
}
