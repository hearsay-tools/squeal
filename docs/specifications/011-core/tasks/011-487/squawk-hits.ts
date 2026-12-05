// Row 011-487 W1 follow-up, read-only: the Squawk store (node:sqlite readOnly),
// each worktree's squeal.config.json and stat() of paths in its root. Nothing
// is written anywhere but $OUT. For every keyed file of every worktree with a
// HEAD: the key its start computes today from the shared list (Squeal's own
// `assembleClosure` + `keyOver` over that worktree's stat-cache hashes), whether
// the store holds a result there (a HIT at start today), and the new rule's
// verdict with "absent" = no file on disk. Validation: the same key over a
// list the worktree wrote itself must equal the key it holds.
//
// Usage, from the repository root: STORE=<store.sqlite> REPO=<main checkout> OUT=<json>
//   SRC=$PWD node_modules/.bin/tsx docs/specifications/011-core/tasks/011-487/squawk-hits.ts
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { inflateRawSync } from "node:zlib";

const SRC = process.env.SRC!;
const { assembleClosure, createDeclaredInputs, isClosurePath } = await import(`${SRC}/src/core/keys/closure.ts`);
const { isObservedToolArtifact, listedDirectory } = await import(`${SRC}/src/core/keys/observed.ts`);
const { commitSegments, keyOver, NO_PARTS } = await import(`${SRC}/src/core/store/transfer-rekey.ts`);

const db = new DatabaseSync(process.env.STORE!, { readOnly: true });
const repo = process.env.REPO!;
const heads = new Map<string, string>();
for (const block of execFileSync("git", ["-C", repo, "worktree", "list", "--porcelain"], { encoding: "utf8" }).split("\n\n")) {
  const root = /^worktree (.+)$/m.exec(block)?.[1];
  const head = /^HEAD (\w+)$/m.exec(block)?.[1];
  if (root && head) heads.set(root, head);
}
const trees = new Map<string, Set<string>>();
const treeOf = (sha: string) => {
  if (!trees.has(sha)) {
    const out = execFileSync("git", ["-C", repo, "ls-tree", "-r", "--name-only", sha], { encoding: "utf8", maxBuffer: 1 << 28 });
    trees.set(sha, new Set(out.split("\n").filter(Boolean)));
  }
  return trees.get(sha)!;
};
const runnerOf = new Map<string, string>();
for (const r of db.prepare("SELECT value FROM meta WHERE key LIKE 'runners:%'").all() as { value: string }[])
  for (const { project, runner } of JSON.parse(r.value)) runnerOf.set(project, runner);
const observed = new Map<string, Record<string, string[]>>();
for (const r of db.prepare("SELECT key, value FROM meta WHERE key LIKE 'observed.%'").all() as { key: string; value: string }[])
  observed.set(r.key.slice("observed.".length), JSON.parse(r.value));
const observedOf = (project: string, path: string): string[] =>
  (observed.get(project)?.[path] ?? []).filter((p) => isClosurePath(p) && !isObservedToolArtifact(p));
const snapshotOf = (p: string) => posix.join(posix.dirname(p), "__snapshots__", `${posix.basename(p)}.snap`);
const lists = new Map(
  (db.prepare("SELECT project, path, closure_paths, updated_by FROM test_files").all() as { project: string; path: string; closure_paths: string; updated_by: string }[]).map((r) => [`${r.project}\0${r.path}`, r]),
);
const keysOf = new Map<string, Map<string, string | null>>();
const keyOf = (wt: string, project: string, path: string) => {
  if (!keysOf.has(wt))
    keysOf.set(wt, new Map((db.prepare("SELECT project, path, key FROM test_file_keys WHERE worktree_id = ?").all(wt) as { project: string; path: string; key: string | null }[]).map((r) => [`${r.project}\0${r.path}`, r.key])));
  return keysOf.get(wt)!.get(`${project}\0${path}`) ?? null;
};
const walkStmt = db.prepare("SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?");
const walkAt = db.prepare("SELECT 1 AS f FROM test_file_imports WHERE project = ? AND path = ? AND key = ?");
const hasResult = db.prepare("SELECT 1 AS f FROM results WHERE key = ? LIMIT 1");
const walkOf = (project: string, path: string, key: string): [string, string[], string[]][] | undefined => {
  const row = walkStmt.get(project, path, key) as { imports: Uint8Array } | undefined;
  return row === undefined ? undefined : JSON.parse(inflateRawSync(row.imports).toString("utf8"));
};

type Tally = Record<string, number>;
const add = (t: Tally, k: string, n = 1) => { t[k] = (t[k] ?? 0) + n; };
const total = { validation: {} as Tally, classes: {} as Record<string, Tally>, absentAtHeadOnDisk: 0, absentAtHead: 0, today: 0, next: 0 };
const rows: unknown[] = [];

for (const wt of db.prepare("SELECT id, root FROM worktrees").all() as { id: string; root: string }[]) {
  const head = heads.get(wt.root);
  if (head === undefined || !existsSync(wt.root)) continue;
  const keyed = db.prepare("SELECT project, path, key FROM test_file_keys WHERE worktree_id = ? AND key IS NOT NULL").all(wt.id) as { project: string; path: string; key: string }[];
  if (keyed.length === 0) continue;
  const tree = treeOf(head);
  const hashes = new Map((db.prepare("SELECT path, hash FROM file_hashes WHERE worktree_id = ?").all(wt.id) as { path: string; hash: string }[]).map((r) => [r.path, r.hash]));
  const segment = commitSegments(hashes);
  const env = new Map((db.prepare("SELECT project, hash FROM worktree_environment_hashes WHERE worktree_id = ?").all(wt.id) as { project: string; hash: string }[]).map((r) => [r.project, r.hash]));
  let inputs = {};
  try { inputs = JSON.parse(readFileSync(join(wt.root, "squeal.config.json"), "utf8")).inputs ?? {}; } catch {}
  const declared = createDeclaredInputs(inputs, hashes.keys());
  const disk = new Map<string, boolean>();
  const onDisk = (p: string) => {
    let v = disk.get(p);
    if (v === undefined) { v = hashes.has(p) || statSync(join(wt.root, p), { throwIfNoEntry: false }) !== undefined; disk.set(p, v); }
    return v;
  };
  const r = { worktree: wt.id, head: head.slice(0, 10), keyed: keyed.length, today: 0, next: 0, classes: {} as Record<string, Tally> };
  for (const k of keyed) {
    const row = lists.get(`${k.project}\0${k.path}`);
    const environment = env.get(k.project);
    if (row === undefined || environment === undefined) continue;
    const ref = { project: k.project, path: k.path };
    const base: string[] = JSON.parse(row.closure_paths);
    const paths = assembleClosure({ testFile: ref, paths: base.filter((p) => !isObservedToolArtifact(p)) }, declared.for(k.path), observedOf(k.project, k.path)).paths;
    const startKey: string = keyOver(environment, ref, paths, segment, NO_PARTS);
    const own = row.updated_by === wt.id;
    if (own) add(total.validation, startKey === k.key ? "own list reproduces held key" : "own list differs from held key");
    const hit = hasResult.get(startKey) !== undefined;
    const walked = walkAt.get(k.project, k.path, startKey) !== undefined;
    const snapshot = snapshotOf(k.path);
    const atHead = (p: string) => p !== snapshot && listedDirectory(p) === null && !p.startsWith(".git") && !tree.has(p);
    const absent = (p: string) => p !== snapshot && listedDirectory(p) === null && !p.startsWith(".git") && !onDisk(p);
    for (const p of base) if (atHead(p)) { total.absentAtHead++; if (onDisk(p)) total.absentAtHeadOnDisk++; }
    const anyAbsent = base.some(absent);
    // Today (023-46): a hit is trusted; a miss is walked unless no listed path is absent and a walk sits at its key.
    const today = !hit && (anyAbsent || !walked);
    // The new rule: unproven -> walked, hit or miss; a proven miss still needs a walk at its key.
    let cls = "proven";
    if (anyAbsent) {
      const runner = runnerOf.get(k.project) ?? "unknown";
      if (row.updated_by.startsWith("import:")) cls = "import-written";
      else {
        const wkey = keyOf(row.updated_by, k.project, k.path);
        const walk = wkey === null ? undefined : walkOf(k.project, k.path, wkey);
        if (walk === undefined) cls = `${runner}: no writer walk`;
        else if (walk.some(([p, s, d]) => absent(p) || s.some(absent) || d.some(absent))) cls = `${runner}: resolved target absent`;
      }
    }
    const next = cls !== "proven" || (!hit && !walked);
    if (today) r.today++;
    if (next) r.next++;
    const bucket = (r.classes[cls] ??= {});
    add(bucket, `${hit ? "hit" : "miss"}${today ? " walked today" : ""}${next ? " walked next" : ""}`);
    const tb = (total.classes[cls] ??= {});
    add(tb, `${hit ? "hit" : "miss"}${today ? " walked today" : ""}${next ? " walked next" : ""}`);
  }
  total.today += r.today;
  total.next += r.next;
  rows.push(r);
}
writeFileSync(process.env.OUT!, JSON.stringify({ at: new Date().toISOString(), total, rows }, null, 1));
console.log(JSON.stringify(total, null, 1));
