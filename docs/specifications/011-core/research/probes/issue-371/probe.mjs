// Throwaway research probe. Run only on a disposable boat.dev sandbox.
import { registerHooks } from 'node:module';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir, loadavg, cpus } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { DatabaseSync } from 'node:sqlite';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';

const source = resolve(process.argv[2]);
const cli = resolve(process.argv[3]);
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith('.') && specifier.endsWith('.js') && context.parentURL) {
      const ts = new URL(specifier.slice(0, -3) + '.ts', context.parentURL);
      if (existsSync(fileURLToPath(ts))) return next(ts.href, context);
    }
    return next(specifier, context);
  },
});
const fromSource = (path) => import(pathToFileURL(join(source, path)).href);
const { openStore, setBusyTimeout } = await fromSource('core/store/open.ts');
const dir = mkdtempSync(join(tmpdir(), 'squeal-issue371-'));
const commonDir = join(dir, '.git');
let store;
let holder;
try {
  assert.equal(spawnSync('git', ['init', '-q', dir]).status, 0);
  store = openStore(commonDir);
  assert.ok(!('reason' in store));
  const database = join(commonDir, 'squeal', 'store.sqlite');
  const id = createHash('sha256').update(dir).digest('hex').slice(0, 16);
  holder = new DatabaseSync(database);
  console.log(JSON.stringify({ node: process.version, sqlite: holder.prepare('select sqlite_version() as v').get().v, load: loadavg(), cpus: cpus().length }));
  const keyA = 'a'.repeat(64);
  const keyB = 'b'.repeat(64);
  const ref = { project: '', path: 'example.test.ts' };
  // Use the product's key repository and transaction, not a copied SQL schema.
  const row = { worktreeId: id, testFile: ref, key: keyA, revision: 1, pending: null };
  store.transaction(() => store.testFileKeys.upsertMany([row]));
  holder.exec('BEGIN IMMEDIATE');
  setBusyTimeout(store, 50);
  let writeError;
  try { store.transaction(() => store.testFileKeys.upsertMany([{ ...row, key: keyB }])); }
  catch (error) { writeError = { message: error.message, errcode: error.errcode }; }
  const afterFailure = store.testFileKeys.list(id)[0]?.key;
  holder.exec('ROLLBACK');
  store.transaction(() => store.testFileKeys.upsertMany([{ ...row, key: keyB }]));
  const afterRetry = store.testFileKeys.list(id)[0]?.key;
  assert.equal(writeError?.errcode, 5);
  assert.equal(afterFailure, keyA);
  assert.equal(afterRetry, keyB);
  console.log(JSON.stringify({ keyWrite: { writeError, oldKeyRetained: afterFailure === keyA, explicitRetryStoredNewKey: afterRetry === keyB } }));
  // Even with no stop mark, start ends command holds through a store write.
  holder.exec('BEGIN IMMEDIATE');
  const began = performance.now();
  const started = spawnSync(process.execPath, ['--disable-warning=ExperimentalWarning', cli, 'start', dir], { encoding: 'utf8', timeout: 20000, env: { ...process.env, SQUEAL_CLI: cli } });
  const tookMs = Math.round(performance.now() - began);
  holder.exec('ROLLBACK');
  console.log(JSON.stringify({ start: { status: started.status, signal: started.signal, tookMs, stdout: started.stdout, stderr: started.stderr.replaceAll(dir, '<scratch>') } }));
  assert.equal(started.status, 1);
  assert.match(started.stderr, /the store is busy after 10\./);
  assert.match(started.stderr, /nothing started/);
} finally {
  holder?.close();
  store?.close();
  rmSync(dir, { recursive: true, force: true });
}
