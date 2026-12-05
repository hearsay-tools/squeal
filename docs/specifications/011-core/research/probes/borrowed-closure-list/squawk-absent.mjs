// Row 011-487 R1, throwaway. Read-only: the Squawk store (node:sqlite
// readOnly) and git objects through `git -C <repo> ls-tree` and
// `git worktree list` (no command runs in a linked worktree). For each live
// worktree: of its keyed test files, how many shared `test_files` rows name a
// path absent at its HEAD commit (the default snapshot path, listing paths
// and `.git` paths left out), and of those how many have a stored result at
// the key the worktree holds (the reproduced case's precondition). The
// commit tree stands in for the worktree's files: untracked and dirty files
// are not seen, so this is an estimate.
// Usage: STORE=<store.sqlite> REPO=<main checkout> node squawk-absent.mjs
import { execFileSync } from "node:child_process";
import { posix } from "node:path";
import { DatabaseSync } from "node:sqlite";

const repo = process.env.REPO;
const db = new DatabaseSync(process.env.STORE, { readOnly: true });
const porcelain = execFileSync("git", ["-C", repo, "worktree", "list", "--porcelain"], { encoding: "utf8" });
const heads = new Map();
for (const block of porcelain.split("\n\n")) {
  const root = /^worktree (.+)$/m.exec(block)?.[1];
  const head = /^HEAD (\w+)$/m.exec(block)?.[1];
  if (root && head) heads.set(root, head);
}
const trees = new Map();
const treeOf = (sha) => {
  if (!trees.has(sha)) {
    const out = execFileSync("git", ["-C", repo, "ls-tree", "-r", "--name-only", sha], { encoding: "utf8", maxBuffer: 1 << 28 });
    trees.set(sha, new Set(out.split("\n").filter(Boolean)));
  }
  return trees.get(sha);
};
const snapshotOf = (path) => posix.join(posix.dirname(path), "__snapshots__", `${posix.basename(path)}.snap`);
const lists = new Map(
  db.prepare("SELECT project, path, closure_paths, updated_by FROM test_files").all().map((r) => [`${r.project}\0${r.path}`, r]),
);
const hasResult = db.prepare("SELECT 1 FROM results WHERE key = ? LIMIT 1");
const rows = [];
for (const wt of db.prepare("SELECT id, root FROM worktrees").all()) {
  const head = heads.get(wt.root);
  if (head === undefined) continue;
  const tree = treeOf(head);
  const keys = db.prepare("SELECT project, path, key FROM test_file_keys WHERE worktree_id = ? AND key IS NOT NULL").all(wt.id);
  if (keys.length === 0) continue;
  let absentLists = 0;
  let absentWithResult = 0;
  let otherWriter = 0;
  let absentCode = 0;
  const examples = [];
  for (const k of keys) {
    const row = lists.get(`${k.project}\0${k.path}`);
    if (row === undefined) continue;
    if (row.updated_by !== wt.id) otherWriter += 1;
    const paths = JSON.parse(row.closure_paths);
    const absent = paths.filter(
      (p) => p !== snapshotOf(k.path) && !p.endsWith("/") && p !== "./" && !p.startsWith(".git/") && !tree.has(p),
    );
    // A manifest is read as a resolution input and is usually absent (row 023-14); counted apart.
    const code = absent.filter((p) => posix.basename(p) !== "package.json");
    if (code.length > 0) absentCode += 1;
    if (absent.length === 0) continue;
    absentLists += 1;
    if (hasResult.get(k.key) !== undefined) {
      absentWithResult += 1;
      if (examples.length < 2) examples.push({ path: k.path, absent: absent.slice(0, 3), absentCount: absent.length, writer: row.updated_by === wt.id ? "own" : "other" });
    }
  }
  rows.push({ worktree: wt.id, head: head.slice(0, 10), keyed: keys.length, rowsByOtherWriter: otherWriter, listsNamingAbsentPath: absentLists, listsNamingAbsentNonManifest: absentCode, ofThoseWithResultAtKey: absentWithResult, examples });
}
const total = rows.reduce(
  (t, r) => ({ worktrees: t.worktrees + 1, keyed: t.keyed + r.keyed, otherWriter: t.otherWriter + r.rowsByOtherWriter, absent: t.absent + r.listsNamingAbsentPath, absentNonManifest: t.absentNonManifest + r.listsNamingAbsentNonManifest, absentWithResult: t.absentWithResult + r.ofThoseWithResultAtKey }),
  { worktrees: 0, keyed: 0, otherWriter: 0, absent: 0, absentNonManifest: 0, absentWithResult: 0 },
);
console.log(JSON.stringify({ at: new Date().toISOString(), total, rows }, null, 1));
db.close();
