// Throwaway probe for row 026-63 (see README.md). Q3: what a lookup-only
// listing would find in a COPY of a store, for one worktree, given the files a
// listing returned (LISTING_DUMP of listing.mjs). Opens the copy read-only.
// usage: node count.mjs <store-copy.sqlite> <worktree-root> <files.json>... [--runtime <rules.json>]
//
// Counting (an approximation of bootstrap.ts `baseline`, see README.md):
//   stored   : a `test_files` row exists and the file is not runtime-selected
//              (the start's own test, bootstrap.ts); `ownOrSameKey` is the
//              stricter 001 D6 subset (written by this worktree, or the
//              writer's current key equals this worktree's).
//   keyed    : this worktree's `test_file_keys` row has a key. A fresh worktree at
//              the same commit and environment computes the same key (content
//              addressed), so this worktree's keys stand in for a new one's.
//   current  : `results` rows exist at that key.
//   held     : at that key, another worktree's `fail` whose check this
//              worktree's `failure-keys:` meta does not hold at the same key
//              (state/inherited.ts `heldFailure`).
//   runtime  : matches a `runtimeFiles` rule (project equal, a `tests` glob).
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { matchesGlob } from "node:path";
import { execFileSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";

const args = process.argv.slice(2);
const ri = args.indexOf("--runtime");
const rules = ri < 0 ? [] : JSON.parse(readFileSync(args[ri + 1], "utf8"));
const [store, root, ...lists] = ri < 0 ? args : args.slice(0, ri);
const db = new DatabaseSync(store, { readOnly: true });
const wt = createHash("sha256").update(realpathSync(root)).digest("hex").slice(0, 16);
const head = execFileSync("git", ["-C", root, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const registered = db.prepare("SELECT root FROM worktrees WHERE id = ?").get(wt);
const lastRev = db
  .prepare("SELECT number, head, dirty, created_at FROM revisions WHERE worktree_id = ? ORDER BY number DESC LIMIT 1")
  .get(wt);
const files = lists.flatMap((f) => JSON.parse(readFileSync(f, "utf8")));
const fkRaw = db.prepare("SELECT value FROM meta WHERE key = ?").get(`failure-keys:${wt}`)?.value;
const failureKeys = new Map(Object.entries(fkRaw === undefined ? {} : JSON.parse(fkRaw)));

const qTestFile = db.prepare("SELECT updated_by FROM test_files WHERE project = ? AND path = ?");
const qKey = db.prepare("SELECT key, pending FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?");
const qResults = db.prepare(
  `SELECT r.outcome, r.worktree_id, c.kind, c.project, c.test_path, c.full_name
     FROM results r JOIN checks c ON c.id = r.check_id WHERE r.key = ?`,
);
const qWalk = db.prepare("SELECT 1 FROM test_file_imports WHERE project = ? AND path = ? AND key = ? LIMIT 1");

const by = {};
const tally = (project) =>
  (by[project] ??= { listed: 0, runtime: 0, stored: 0, ownOrSameKey: 0, keyed: 0, current: 0, currentPass: 0, currentFail: 0, held: 0, heldOwnFail: 0, walk: 0 });
for (const { project, path } of files) {
  const t = tally(project);
  t.listed++;
  const runtime = rules.some((r) => r.project === project && r.tests.some((g) => matchesGlob(path, g)));
  if (runtime) {
    t.runtime++;
    continue;
  }
  const tf = qTestFile.get(project, path);
  if (tf === undefined) continue;
  t.stored++;
  const own = qKey.get(wt, project, path);
  if (tf.updated_by === wt) t.ownOrSameKey++;
  else if (own?.key != null && qKey.get(tf.updated_by, project, path)?.key === own.key) t.ownOrSameKey++;
  if (own?.key == null) continue;
  t.keyed++;
  if (qWalk.get(project, path, own.key) !== undefined) t.walk++;
  const rows = qResults.all(own.key);
  if (rows.length === 0) continue;
  t.current++;
  const fails = rows.filter((r) => r.outcome === "fail");
  if (fails.length === 0) t.currentPass++;
  else t.currentFail++;
  const held = fails.some((r) => {
    if (r.worktree_id === wt) return false;
    const identity = `${r.kind}\0${r.project}\0${r.test_path}\0${r.kind === "test" ? r.full_name : ""}`;
    return failureKeys.get(identity) !== own.key;
  });
  if (held) t.held++;
  else if (fails.length > 0) t.heldOwnFail++;
}
const total = {};
for (const t of Object.values(by)) for (const [k, v] of Object.entries(t)) total[k] = (total[k] ?? 0) + v;
process.stdout.write(
  `${JSON.stringify({ worktreeId: wt, registered: registered !== undefined, head, lastRevision: lastRev ?? null, headMatches: lastRev?.head === head, failureKeys: failureKeys.size, total, by }, null, 1)}\n`,
);
