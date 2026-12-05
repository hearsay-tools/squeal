// Throwaway probe for research/import-shared-closure.md (row 018-79).
// Reads Squawk's store read-only and writes one JSON snapshot to $OUT.
// Usage: OUT=<file> EXPORT=<export.json> node gather.mjs
import { DatabaseSync } from "node:sqlite";
import { readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { execFileSync } from "node:child_process";

const STORE = `${homedir()}/projects/cezar/.git/squeal/store.sqlite`;
const REPO = `${homedir()}/projects/cezar`;
const IMPORT = "2f1b05aa66f82b8f";
const WORKTREE = "a642c3a8b5295c19"; // task 93a1b1e0's worktree row
const IMPORTER = "e56f14cc4de7aa24"; // task 0df31283's worktree row, whose daemon made import 2f1b05aa
const COMMIT = "cbeda929d7d4138c12a8f7408503abcbcc47d866";

const db = new DatabaseSync(STORE, { readOnly: true });
const bundle = JSON.parse(readFileSync(process.env.EXPORT, "utf8"));

const all = (sql, ...a) => db.prepare(sql).all(...a).map((r) => ({ ...r }));
const one = (sql, ...a) => {
  const r = db.prepare(sql).get(...a);
  return r === undefined ? null : { ...r };
};

const projects = [...new Set(bundle.testFiles.map((f) => f.project))];
const meta = {};
for (const p of projects) {
  for (const m of ["observed", "observedDirect", "observedModules", "observedStartup", "globs"]) {
    const row = one("SELECT value FROM meta WHERE key = ?", `${m}.${p}`);
    if (row !== null) meta[`${m}.${p}`] = row.value;
  }
}
const metaKeys = all("SELECT key, length(value) n FROM meta WHERE key LIKE '%e2e%' OR key LIKE '%server%'");

const files = bundle.testFiles.map((f) => {
  const shared = one("SELECT closure_paths, complete, method, updated_at, updated_by FROM test_files WHERE project = ? AND path = ?", f.project, f.path);
  const held = one("SELECT key, revision, pending FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?", WORKTREE, f.project, f.path);
  const importer = one("SELECT key, revision FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?", IMPORTER, f.project, f.path);
  const imported = one("SELECT key, environment, closure, observed FROM import_files WHERE import_id = ? AND project = ? AND path = ?", IMPORT, f.project, f.path);
  return { project: f.project, path: f.path, shared, held, importer, imported };
});

const environments = {};
const hashes = new Set([
  ...bundle.environments.map((e) => e.hash),
  ...all("SELECT hash FROM worktree_environment_hashes WHERE worktree_id = ?", WORKTREE).map((r) => r.hash),
]);
for (const h of hashes) environments[h] = one("SELECT descriptor, recorded_at FROM environments WHERE hash = ?", h);

const worktreeEnvs = all("SELECT project, hash, recorded_at FROM worktree_environment_hashes WHERE worktree_id = ?", WORKTREE);
const worktrees = all("SELECT id, root, is_main, daemon_version, daemon_started_at, daemon_heartbeat_at, daemon_socket IS NOT NULL AS socket FROM worktrees")
  .map((w) => ({ ...w, root: w.root.replace(homedir(), "~") }));
const revisions = all("SELECT number, created_at, head, dirty, trigger FROM revisions WHERE worktree_id = ? ORDER BY number", WORKTREE);
const workingHashes = all("SELECT path, hash FROM file_hashes WHERE worktree_id = ?", WORKTREE);

const lsTree = (commit) =>
  execFileSync("git", ["-C", REPO, "ls-tree", "-r", "--full-tree", commit], { maxBuffer: 1 << 30 })
    .toString()
    .trim()
    .split("\n")
    .map((line) => {
      const [info, path] = line.split("\t");
      const [mode, type, oid] = info.split(" ");
      return [path, type === "blob" ? oid : null, mode];
    })
    .filter(([, oid]) => oid !== null)
    .map(([p, o]) => [p, o]);

writeFileSync(
  process.env.OUT,
  JSON.stringify({ files, meta, metaKeys, environments, worktreeEnvs, worktrees, revisions, workingHashes, blobs: lsTree(COMMIT) }),
);
console.log("files", files.length, "workingHashes", workingHashes.length, "revisions", revisions.length);
