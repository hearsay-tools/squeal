// 032-394: the moved or withdrawn x is owed: (K_new, queued) or, with 404,
// (NULL, queued). The frozen TS rules classify its old states `pending`. A state
// that came between a new file and its listing is hidden as all are (032-1256).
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
const core = (path) => import(`../../../../../../src/core/${path}.ts`);
const { Connection } = await core("store/connection");
const { createKnownStateRepo } = await core("store/repos/states");
const { createTestFileKeyRepo } = await core("store/repos/test-files");
const { classOf, tallyOf } = await core("state/file-class");
const { classify } = await core("state/derive");
const { createResultRepo } = await core("store/repos/results");
const [, , path, worktree, old, keyed] = process.argv;
const db = new DatabaseSync(path, { readOnly: true });
const conn = new Connection(db);
conn.read(() => {
  const [key] = createTestFileKeyRepo(conn).list(worktree);
  const states = createKnownStateRepo(conn)
    .list(worktree)
    .filter((s) => s.check.kind !== "setup");
  assert.equal(key.testFile.path, "x.test.mjs");
  assert.equal(key.pending, "queued");
  if (keyed === "moved") {
    assert.notEqual(key.key, null);
    assert.notEqual(key.key, old);
  } else {
    assert.equal(keyed, "withdrawn");
    assert.equal(key.key, null);
  }
  const moved = keyed === "moved";
  assert.equal(classOf(key, tallyOf(states)), moved ? "pending" : "unknown");
  assert.deepEqual(classify("pass", old, key), { validity: "pending", pendingPhase: "queued" });
  const history = createResultRepo(conn).byKey(old, 0);
  assert.equal(history.length, 2);
  assert.ok(history.every((s) => s.outcome === "pass"));
  assert.equal(states.length, 2);
  assert.ok(states.every((s) => s.outcome === "pass"));
  const [validity, phase] = moved ? ["pending", "queued"] : ["stale", null];
  assert.ok(states.every((s) => s.validity === validity && s.pendingPhase === phase));
});
db.close();
