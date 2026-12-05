// Row 011-489, read-only: a Squeal store (node:sqlite readOnly) and stat() of
// paths in each worktree root. Nothing is written anywhere but $OUT. For every
// keyed Vitest file of every live worktree whose shared list names a path absent
// there (snapshot path and listing paths aside) and whose writer's walk at the
// writer's current key passes today's rule (no walked or resolved path absent):
// how each absent listed path relates to that walk, and whether every path the
// walk names is in the list. Per worktree: those pairs are walked once at its
// first lookup-only start after row 011-489, whose stores hold no recorded list walk.
//
// Usage: STORE=<store.sqlite> REPO=<main checkout> OUT=<json> node walk-match.ts
import { execFileSync } from "node:child_process";
import { existsSync, statSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { inflateRawSync } from "node:zlib";

const db = new DatabaseSync(process.env.STORE!, { readOnly: true });
const roots = new Set<string>();
for (const block of execFileSync("git", ["-C", process.env.REPO!, "worktree", "list", "--porcelain"], { encoding: "utf8" }).split("\n\n")) {
  const root = /^worktree (.+)$/m.exec(block)?.[1];
  if (root) roots.add(root);
}
const runnerOf = new Map<string, string>();
for (const r of db.prepare("SELECT value FROM meta WHERE key LIKE 'runners:%'").all() as { value: string }[])
  for (const { project, runner } of JSON.parse(r.value)) runnerOf.set(project, runner);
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
const walks = new Map<string, [string, string[], string[]][] | undefined>();
const walkOf = (project: string, path: string, key: string) => {
  const id = `${project}\0${path}\0${key}`;
  if (!walks.has(id)) {
    const row = walkStmt.get(project, path, key) as { imports: Uint8Array } | undefined;
    walks.set(id, row === undefined ? undefined : JSON.parse(inflateRawSync(row.imports).toString("utf8")));
  }
  return walks.get(id);
};
const TWINS: Record<string, string[]> = { ".js": [".ts", ".tsx"], ".jsx": [".tsx"], ".mjs": [".mts"], ".cjs": [".cts"] };
/** Loose: `p` is the target, the target with a suffix, an index inside it, or a TypeScript twin. */
const candidateOf = (p: string, target: string) => {
  if (p === target || p.startsWith(`${target}.`) || p.startsWith(`${target}/index.`)) return true;
  const ext = posix.extname(target);
  return (TWINS[ext] ?? []).some((twin) => p === target.slice(0, -ext.length) + twin);
};

type Tally = Record<string, number>;
const add = (t: Tally, k: string, n = 1) => { t[k] = (t[k] ?? 0) + n; };
const perStart: Record<string, number> = {};
const total = { pairs: 0, provenWithAbsent: 0, absentPaths: {} as Tally, listVerdict: {} as Tally, walkInList: {} as Tally, otherGroups: {} as Tally, otherExamples: [] as string[], notInListExamples: [] as string[] };

for (const wt of db.prepare("SELECT id, root FROM worktrees").all() as { id: string; root: string }[]) {
  if (!roots.has(wt.root) || !existsSync(wt.root)) continue;
  const keyed = db.prepare("SELECT project, path FROM test_file_keys WHERE worktree_id = ? AND key IS NOT NULL").all(wt.id) as { project: string; path: string }[];
  const hashes = new Set((db.prepare("SELECT path FROM file_hashes WHERE worktree_id = ?").all(wt.id) as { path: string }[]).map((r) => r.path));
  const disk = new Map<string, boolean>();
  const onDisk = (p: string) => {
    let v = disk.get(p);
    if (v === undefined) {
      v = hashes.has(p) || statSync(join(wt.root, p), { throwIfNoEntry: false })?.isFile() === true;
      disk.set(p, v);
    }
    return v;
  };
  for (const k of keyed) {
    if (runnerOf.get(k.project) !== "vitest") continue;
    const row = lists.get(`${k.project}\0${k.path}`);
    if (row === undefined || row.updated_by.startsWith("import:")) continue;
    total.pairs++;
    const list: string[] = JSON.parse(row.closure_paths);
    const snapshot = snapshotOf(k.path);
    const absent = (p: string) => p !== snapshot && !p.endsWith("/") && !onDisk(p);
    const absentListed = list.filter(absent);
    if (absentListed.length === 0) continue;
    const wkey = keyOf(row.updated_by, k.project, k.path);
    const walk = wkey === null ? undefined : walkOf(k.project, k.path, wkey);
    if (walk === undefined) continue;
    if (walk.some(([p, s, d]) => absent(p) || s.some(absent) || d.some(absent))) continue;
    total.provenWithAbsent++;
    perStart[wt.id] = (perStart[wt.id] ?? 0) + 1;
    const named = new Set(walk.flatMap(([p, s, d]) => [p, ...s, ...d]));
    const targets = [...named];
    let unexplained = 0;
    for (const p of absentListed) {
      let cls: string;
      if (named.has(p)) cls = "named by the walk";
      else if (targets.some((t) => candidateOf(p, t))) cls = "candidate of a walk path";
      else if (posix.basename(p) === "package.json") cls = "package.json";
      else {
        cls = "other";
        unexplained++;
        const seg = p.split("/");
        const group = `${seg.length > 1 ? seg[0] : "(root)"} ${posix.extname(p) || "(none)"}`;
        add(total.otherGroups, group);
        if (!total.otherExamples.some((e) => e.startsWith(`${group} `)) && total.otherExamples.length < 40)
          total.otherExamples.push(`${group} | ${k.path}: ${p}`);
      }
      add(total.absentPaths, cls);
    }
    add(total.listVerdict, unexplained === 0 ? "every absent path explained" : "an absent path unexplained");
    const listed = new Set(list);
    const missing = targets.filter((p) => !listed.has(p));
    add(total.walkInList, missing.length === 0 ? "walk within list" : "walk names an unlisted path");
    if (missing.length > 0 && total.notInListExamples.length < 30) total.notInListExamples.push(`${k.path}: ${missing.slice(0, 3).join(", ")}`);
  }
}
const starts = Object.values(perStart).sort((a, b) => a - b);
const firstStart = { worktrees: starts.length, min: starts[0] ?? 0, median: starts[Math.floor(starts.length / 2)] ?? 0, max: starts.at(-1) ?? 0, sum: starts.reduce((a, b) => a + b, 0) };
writeFileSync(process.env.OUT!, JSON.stringify({ at: new Date().toISOString(), store: process.env.STORE_NAME ?? "", firstStart, perStart, total }, null, 1));
console.log(JSON.stringify(firstStart));
console.log(JSON.stringify(total, null, 1));
