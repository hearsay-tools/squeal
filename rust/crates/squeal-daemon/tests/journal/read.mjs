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
const [, , path, worktree, expected] = process.argv;
const db = new DatabaseSync(path, { readOnly: true });
const conn = new Connection(db);
conn.read(() => {
  const [key] = createTestFileKeyRepo(conn).list(worktree);
  const states = createKnownStateRepo(conn).list(worktree);
  assert.equal(key.testFile.path, "x.test.mjs");
  assert.equal(states.length, 2);
  assert.equal(classOf(key, tallyOf(states)), expected);
  assert.equal(key.key === null, expected === "unknown");
  assert.ok(states.every(s => s.outcome === "pass" && s.validity === (expected === "unknown" ? "stale" : expected)));
});
db.close();
