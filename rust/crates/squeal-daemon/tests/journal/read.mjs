// Use the frozen repositories and verdict rules on scratch, without a TS build.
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
const { createKnownStateRepo } = await core("store/repos/states");
const { createTestFileKeyRepo } = await core("store/repos/test-files");
const { classOf, tallyOf } = await core("state/file-class");
const { classify } = await core("state/derive");
const { createResultRepo } = await core("store/repos/results");
const [, , path, worktree, old, expected] = process.argv;
const db = new DatabaseSync(path, { readOnly: true });
const conn = new Connection(db);
conn.read(() => {
  const [key] = createTestFileKeyRepo(conn).list(worktree);
  const states = createKnownStateRepo(conn)
    .list(worktree)
    .filter((s) => s.check.kind !== "setup");
  assert.equal(key.testFile.path, "x.test.mjs");
  const current = expected === "pass" || expected === "fail";
  const validity = current ? "current" : "stale";
  assert.equal(classOf(key, tallyOf(states)), current ? "current" : expected);
  assert.equal(key.key === null, expected === "unknown");
  assert.equal(key.pending, null);
  assert.equal(classify("pass", old, key).validity, expected === "pass" ? "current" : "stale");
  const history = createResultRepo(conn).byKey(old, 0);
  assert.equal(history.length, 2);
  assert.ok(history.every((s) => s.outcome === "pass"));
  assert.ok(states.every((s) => s.validity === validity && s.pendingPhase === null));
  if (expected === "fail") {
    assert.ok(states.some((s) => s.outcome === "fail"));
  } else {
    assert.equal(states.length, 2);
    assert.ok(states.every((s) => s.outcome === "pass"));
  }
});
db.close();
