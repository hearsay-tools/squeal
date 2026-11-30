// Throwaway probe for row 026-63 (see README.md). Q3, exact part: rebuilds the
// key a start computes for a test file from the STORED closure alone
// (bootstrap.ts: `store.testFiles.get` then `keys.setClosure(..., true)`, no
// `packages`), with this worktree's Git blob hashes and its stored environment
// hash, as check-key.ts `keyFromSegments` does, and asks the store COPY
// whether results exist at that key. Tries both dependency segments a stored
// closure can get (dependencies.ts: "" without a package graph,
// `whole:<fingerprint>` with one). Opens the copy read-only.
// usage: node keycheck.mjs <store-copy.sqlite> <worktree-root> <files.json>... [--runtime <rules.json>]
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, realpathSync } from "node:fs";
import { join, matchesGlob } from "node:path";
import { DatabaseSync } from "node:sqlite";

const args = process.argv.slice(2);
const ri = args.indexOf("--runtime");
const rules = ri < 0 ? [] : JSON.parse(readFileSync(args[ri + 1], "utf8"));
const [store, root, ...lists] = ri < 0 ? args : args.slice(0, ri);
const db = new DatabaseSync(store, { readOnly: true });
const wt = createHash("sha256").update(realpathSync(root)).digest("hex").slice(0, 16);
const files = lists.flatMap((f) => JSON.parse(readFileSync(f, "utf8")));

// This worktree's hash source: the index's blob ids (a clean worktree's equal its files),
// then untracked, not ignored files hashed by Git.
const blobs = new Map();
for (const line of execFileSync("git", ["-C", root, "ls-files", "-s", "-z"], { encoding: "utf8", maxBuffer: 1 << 28 }).split("\0")) {
  const m = /^\d+ ([0-9a-f]+) \d\t(.*)$/s.exec(line);
  if (m) blobs.set(m[2], m[1]);
}
const others = execFileSync("git", ["-C", root, "ls-files", "--others", "--exclude-standard", "-z"], { encoding: "utf8", maxBuffer: 1 << 28 })
  .split("\0")
  .filter(Boolean);
if (others.length > 0) {
  const hashes = execFileSync("git", ["-C", root, "hash-object", "--stdin-paths"], { input: others.join("\n"), encoding: "utf8" }).trim().split("\n");
  others.forEach((p, i) => blobs.set(p, hashes[i]));
}

const envOf = new Map(
  db.prepare("SELECT project, hash FROM worktree_environment_hashes WHERE worktree_id = ?").all(wt).map((r) => [r.project, r.hash]),
);
const descOf = (hash) => JSON.parse(db.prepare("SELECT descriptor FROM environments WHERE hash = ?").get(hash)?.descriptor ?? "{}");
const qTestFile = db.prepare("SELECT closure_paths FROM test_files WHERE project = ? AND path = ?");
const qOwn = db.prepare("SELECT key FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?");
const qAny = db.prepare("SELECT outcome FROM results WHERE key = ?");
const qWalk = db.prepare("SELECT 1 FROM test_file_imports WHERE project = ? AND path = ? AND key = ? LIMIT 1");

// A closure path Git does not list but that exists here (an ignored file the closure
// reads) is tracked by the key index once it is keyed (`trackUntracked`): its blob id.
function blobOf(p) {
  if (blobs.has(p)) return blobs.get(p);
  let h;
  try {
    const bytes = readFileSync(join(root, p));
    h = createHash("sha1").update(`blob ${bytes.length}\0`).update(bytes).digest("hex");
  } catch {
    h = undefined;
  }
  blobs.set(p, h);
  return h;
}
function key(envHash, ref, paths, dependencies) {
  const segments = paths.map((p) => {
    const h = blobOf(p);
    return h === undefined ? "" : `${p}\0${h}\0`;
  });
  return createHash("sha256")
    .update(JSON.stringify(["squeal-check-key/2", envHash, ref.project, ref.path, dependencies]))
    .update("\0")
    .update(segments.join(""))
    .digest("hex");
}

const by = {};
for (const ref of files) {
  const t = (by[ref.project] ??= { listed: 0, runtime: 0, noStoredClosure: 0, listingPath: 0, noEnv: 0, rebuilt: 0, matchesOwnKey: 0, hit: 0, hitFail: 0, missWalkProven: 0, missNeedsClosure: 0, segment: {} });
  t.listed++;
  if (rules.some((r) => r.project === ref.project && r.tests.some((g) => matchesGlob(ref.path, g)))) {
    t.runtime++;
    continue;
  }
  const row = qTestFile.get(ref.project, ref.path);
  if (row === undefined) {
    t.noStoredClosure++;
    continue;
  }
  const paths = JSON.parse(row.closure_paths);
  // A listing segment (`dir/`) hashes the names on disk (row 023-76); not rebuilt here.
  if (paths.some((p) => p.endsWith("/"))) {
    t.listingPath++;
    continue;
  }
  const env = envOf.get(ref.project);
  if (env === undefined) {
    t.noEnv++;
    continue;
  }
  t.rebuilt++;
  const own = qOwn.get(wt, ref.project, ref.path)?.key ?? null;
  const fingerprint = descOf(env).installedDependencies ?? "";
  const variants = [["empty", ""], ["whole", `whole:${fingerprint}`]].map(([name, dep]) => {
    const k = key(env, ref, paths, dep);
    return { name, k, rows: qAny.all(k) };
  });
  if (variants.some((v) => v.k === own)) t.matchesOwnKey++;
  const found = variants.find((v) => v.rows.length > 0) ?? { name: "none", k: variants[0].k, rows: [] };
  t.segment[found.name] = (t.segment[found.name] ?? 0) + 1;
  if (found.rows.length > 0) {
    t.hit++;
    if (found.rows.some((r) => r.outcome === "fail")) t.hitFail++;
  } else if (qWalk.get(ref.project, ref.path, found.k) !== undefined) t.missWalkProven++;
  else t.missNeedsClosure++;
}
process.stdout.write(`${JSON.stringify({ worktreeId: wt, by }, null, 1)}\n`);
