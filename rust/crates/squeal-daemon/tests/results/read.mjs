// Run the unmodified TS repositories without a package install. Node strips
// types, this test-only hook resolves their relative ESM specifiers to source.
import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { DatabaseSync } from "node:sqlite";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js")) {
      return next(`${specifier.slice(0, -3)}.ts`, context);
    }
    return next(specifier, context);
  },
});
const core = (path) => import(`../../../../../src/core/${path}.ts`);
const { Connection } = await core("store/connection");
const { createKnownStateRepo, createTransitionRepo } = await core("store/repos/states");
const { createTestFileKeyRepo } = await core("store/repos/test-files");
const { createResultRepo } = await core("store/repos/results");
const { createRunRepo } = await core("store/repos/runs");
const { classOf, tallyOf } = await core("state/file-class");
const { classify } = await core("state/derive");
const [, , path, worktree, previous, expected] = process.argv;
const db = new DatabaseSync(path, { readOnly: true });
const conn = new Connection(db);
conn.read(() => {
  const [key] = createTestFileKeyRepo(conn).list(worktree);
  const own = createKnownStateRepo(conn).list(worktree);
  assert.equal(own.length, 2);
  assert.equal(classify("pass", previous, key).validity, expected);
  assert.equal(classOf(key, tallyOf(own)), expected);
  const results = createResultRepo(conn).byKey(previous, 0);
  assert.equal(results.length, 2);
  const { runId } = results[0].provenance;
  const run = createRunRepo(conn).get(runId);
  assert.equal(run.end, "completed");
  // The file's item also says which sets the run stored (032-655).
  const { sets, ...testFile } = run.testFiles[0];
  assert.equal(run.testFiles.length, 1);
  assert(sets.every((s) => /^[0-9a-f]{32}$/.test(s)));
  assert.deepEqual(testFile, key.testFile);
  assert.equal(run.worktreeId, worktree);
  if (worktree === "w") {
    const failed = results.find((r) => r.outcome === "fail");
    assert.equal(failed.errors[0].location.line, 3);
    assert.equal(failed.fingerprint, "Error: oops @ src.js:3:9");
    const [transition] = createTransitionRepo(conn).history(worktree, failed.check);
    assert.equal(transition.toFingerprint, failed.fingerprint);
    assert.equal(transition.revision, 2);
    assert.equal(failed.provenance.revision, 1);
  } else {
    assert(own.every((s) => s.outcome === "pass" && s.validity === "stale"));
  }
});
db.close();
