// Throwaway probe (row 025-47): copy the shared store into a scratch clone and
// give one source worktree's rows to the scratch clone, so a named wait there
// reads the real store's size and the source worktree's state, with no daemon.
// Usage: node copy-store.mjs <source store.sqlite> <scratch root> <source worktree id>
// The copy is one backup step (one read transaction on the source, no restart).
import { createHash } from "node:crypto";
import { realpathSync } from "node:fs";
import { join } from "node:path";
import { backup, DatabaseSync } from "node:sqlite";

const [source, scratch, sourceId] = process.argv.slice(2);
const root = realpathSync(scratch);
const id = createHash("sha256").update(root).digest("hex").slice(0, 16);
const dest = join(root, ".git", "squeal", "store.sqlite");
const src = new DatabaseSync(source, { readOnly: true });
const t0 = performance.now();
await backup(src, dest, { rate: 1_000_000_000 });
src.close();
console.log(`copied in ${(performance.now() - t0).toFixed(0)} ms to ${dest}`);
const db = new DatabaseSync(dest);
const tables = db
  .prepare("select name from sqlite_master where type='table'")
  .all()
  .map((t) => t.name)
  .filter((t) => db.prepare(`pragma table_info("${t}")`).all().some((c) => c.name === "worktree_id"));
db.exec("begin");
// Drop any rows of the scratch id first (none expected), then move the source's rows.
for (const t of tables) {
  db.prepare(`delete from "${t}" where worktree_id = ?`).run(id);
  const n = db.prepare(`update "${t}" set worktree_id = ? where worktree_id = ?`).run(id, sourceId).changes;
  console.log(`${t}: ${n} rows moved`);
}
db.prepare("delete from worktrees where id = ?").run(id);
const w = db
  .prepare("update worktrees set id = ?, root = ?, common_dir = ?, is_main = 0 where id = ?")
  .run(id, root, join(root, ".git"), sourceId).changes;
db.exec("commit");
console.log(`worktrees: ${w} row moved; scratch id ${id}`);
