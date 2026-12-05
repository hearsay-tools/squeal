// Row 011-490, read-only: node:test walks at a lookup-only start of each Squawk
// worktree, before and after node:test stores its walk. Reads the Squawk store
// (node:sqlite readOnly), each worktree's squeal.config.json, `git worktree
// list`, stat() of listed paths, and the source files the node:test graph
// parses (the same static graph the adapter builds, from files alone). Nothing
// is written but $OUT; no daemon is started or stopped.
//
// For every keyed node:test file whose stored list names a path absent on disk
// in the worktree (the files row 011-487's rule refuses with no writer walk):
// - before: walked at every lookup-only start (no writer walk is stored);
// - after, the list as stored: the writer's walk, built today in the writer's
//   root, proves the list unless its closure is incomplete (no walk stored) or
//   it resolved a target absent here;
// - after, steady state: the worktree's own list and walk (what its first
//   walk writes), so only an incomplete closure is walked.
// The writer's walk is built from its files today, not from the bytes it read
// when it wrote the list: an approximation, stated in the notes.
//
// Usage, from the repository root: STORE=<store.sqlite> REPO=<main checkout> OUT=<json>
//   SRC=$PWD node_modules/.bin/tsx docs/specifications/011-core/tasks/011-490/squawk-node-walks.ts
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";
import { DatabaseSync } from "node:sqlite";

const SRC = process.env.SRC!;
const { listedDirectory } = await import(`${SRC}/src/core/keys/observed.ts`);
const { createNodeTestGraph } = await import(`${SRC}/src/runners/node-test/graph/index.ts`);
const { listTestFiles } = await import(`${SRC}/src/runners/node-test/adapter-files.ts`);

const db = new DatabaseSync(process.env.STORE!, { readOnly: true });
const repo = process.env.REPO!;
const heads = new Map<string, string>();
for (const block of execFileSync("git", ["-C", repo, "worktree", "list", "--porcelain"], { encoding: "utf8" }).split("\n\n")) {
  const root = /^worktree (.+)$/m.exec(block)?.[1];
  const head = /^HEAD (\w+)$/m.exec(block)?.[1];
  if (root && head) heads.set(root, head);
}
const runnerOf = new Map<string, string>();
for (const r of db.prepare("SELECT value FROM meta WHERE key LIKE 'runners:%'").all() as { value: string }[])
  for (const { project, runner } of JSON.parse(r.value)) runnerOf.set(project, runner);
const lists = new Map(
  (db.prepare("SELECT project, path, closure_paths, updated_by FROM test_files").all() as { project: string; path: string; closure_paths: string; updated_by: string }[]).map((r) => [`${r.project}\0${r.path}`, r]),
);
const roots = new Map((db.prepare("SELECT id, root FROM worktrees").all() as { id: string; root: string }[]).map((r) => [r.id, r.root]));
const hasResult = db.prepare("SELECT 1 AS f FROM results WHERE key = ? LIMIT 1");
const snapshotOf = (p: string) => posix.join(posix.dirname(p), "__snapshots__", `${posix.basename(p)}.snap`);

type Walk = { complete: boolean; imports: { path: string; static: string[]; dynamic: string[] }[] } | null;
const graphs = new Map<string, Promise<{ walk(path: string): Walk } | null>>();
/** The node:test graph of `project` in `root`, as its adapter builds it; null when it cannot. */
function graphOf(root: string, project: string) {
  const id = `${root}\0${project}`;
  if (!graphs.has(id)) {
    graphs.set(id, (async () => {
      try {
        const config = JSON.parse(readFileSync(join(root, "squeal.config.json"), "utf8"));
        const spec = (config.nodeTest ?? []).find((p: { name: string }) => p.name === project);
        if (spec === undefined) return null;
        const real = realpathSync(root);
        const files = listTestFiles(real, spec);
        const graph = await createNodeTestGraph({
          root: real,
          cwd: join(real, spec.cwd ?? "."),
          argv: spec.argv ?? [],
          testFiles: files,
          tsconfigPath: spec.env?.TSX_TSCONFIG_PATH,
        });
        const listed = new Set(files);
        return {
          walk: (path: string): Walk =>
            listed.has(path) ? { complete: graph.closure(path).complete, imports: graph.imports(path) } : null,
        };
      } catch {
        return null;
      }
    })());
  }
  return graphs.get(id)!;
}

type Tally = Record<string, number>;
const add = (t: Tally, k: string) => { t[k] = (t[k] ?? 0) + 1; };
const total = { before: 0, afterStored: 0, afterOwn: 0, classes: {} as Tally };
const rows: unknown[] = [];

for (const [id, root] of roots) {
  if (!heads.has(root) || !existsSync(root)) continue;
  const keyed = db.prepare("SELECT project, path, key FROM test_file_keys WHERE worktree_id = ? AND key IS NOT NULL").all(id) as { project: string; path: string; key: string }[];
  const hashes = new Set((db.prepare("SELECT path FROM file_hashes WHERE worktree_id = ?").all(id) as { path: string }[]).map((r) => r.path));
  const disk = new Map<string, boolean>();
  const absent = (snapshot: string) => (p: string) => {
    if (p === snapshot || listedDirectory(p) !== null || p.startsWith(".git")) return false;
    let on = disk.get(p);
    if (on === undefined) {
      on = hashes.has(p) || statSync(join(root, p), { throwIfNoEntry: false })?.isFile() === true;
      disk.set(p, on);
    }
    return !on;
  };
  const r = { worktree: id, head: heads.get(root)!.slice(0, 10), nodeTest: 0, before: 0, afterStored: 0, afterOwn: 0, classes: {} as Tally };
  for (const k of keyed) {
    if (runnerOf.get(k.project) !== "node-test") continue;
    r.nodeTest++;
    const row = lists.get(`${k.project}\0${k.path}`);
    if (row === undefined) continue;
    const isAbsent = absent(snapshotOf(k.path));
    const list: string[] = JSON.parse(row.closure_paths);
    if (!list.some(isAbsent)) continue;
    const hit = hasResult.get(k.key) !== undefined ? "held key has a result" : "held key has no result";
    r.before++;
    // After, the list as stored: the writer's walk proves it, or not.
    const writerRoot = roots.get(row.updated_by);
    const writer = writerRoot === undefined || !existsSync(writerRoot) ? null : await graphOf(writerRoot, k.project);
    const walk = writer?.walk(k.path) ?? null;
    let cls: string;
    if (walk === null) cls = "writer's graph unavailable";
    else if (!walk.complete) cls = "incomplete closure: no walk";
    else if (walk.imports.some((e) => isAbsent(e.path) || e.static.some(isAbsent) || e.dynamic.some(isAbsent))) cls = "writer resolved a target absent here";
    else cls = "proven";
    if (cls !== "proven") r.afterStored++;
    // After, steady state: this worktree's own walk.
    const own = (await graphOf(root, k.project))?.walk(k.path) ?? null;
    const ownCls = own === null ? "own graph unavailable" : own.complete ? "proven" : "incomplete closure: no walk";
    if (ownCls !== "proven") r.afterOwn++;
    const key = `${row.updated_by === id ? "own list" : "borrowed list"}, ${hit}: stored -> ${cls}; own -> ${ownCls}`;
    add(r.classes, key);
    add(total.classes, key);
  }
  if (r.nodeTest === 0) continue;
  total.before += r.before;
  total.afterStored += r.afterStored;
  total.afterOwn += r.afterOwn;
  rows.push(r);
}
writeFileSync(process.env.OUT!, JSON.stringify({ at: new Date().toISOString(), total, rows }, null, 1));
console.log(JSON.stringify(total, null, 1));
