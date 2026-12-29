// Stable's own prune on the same store. argv: common dir, now, cap in bytes or "null".
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { openStore } from "../stable/src/core/store/open.ts";
for (const line of process.argv.slice(2)) {
  const [dir, now, cap, slow] = line.split("|") as [string, string, string, string];
  const db = new DatabaseSync(`${dir}/squeal/store.sqlite`);
  for (const w of db.prepare("SELECT id FROM worktrees").all() as { id: string }[]) {
    const root = `${dir}/tree-${w.id}`;
    mkdirSync(root, { recursive: true });
    if (!existsSync(`${root}/.git`)) writeFileSync(`${root}/.git`, "gitdir: x");
    db.prepare("UPDATE worktrees SET root=? WHERE id=?").run(root, w.id);
  }
  db.close();
  const store = openStore(dir as never, {}) as any;
  if ("reason" in store) throw new Error(JSON.stringify(store));
  const maxSizeMb = cap === "null" ? null : Number(cap) / 1048576;
  const t = performance.now();
  const report = store.prune({ now: Number(now), retentionDays: 7, maxSizeMb });
  if (slow) console.log(`RAW lock side=stable prune_ms=${performance.now() - t} report=${JSON.stringify(report)}`);
  store.close();
}
