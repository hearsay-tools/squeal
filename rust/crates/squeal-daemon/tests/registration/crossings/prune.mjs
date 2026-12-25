// Stable's own clean-up of this store, some days from now. Its source runs as
// it is: Node strips the types, and the hook finds a `.js` import's `.ts`.
import { registerHooks } from "node:module";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";

registerHooks({
  resolve(specifier, context, next) {
    const source = specifier.startsWith(".") && specifier.endsWith(".js");
    return next(source ? `${specifier.slice(0, -3)}.ts` : specifier, context);
  },
});
const store = (path) => import(`../../../../../../src/core/store/${path}.ts`);
const { Connection } = await store("connection");
const { createWorktreeRepo } = await store("repos/worktrees");
const { prune } = await store("prune");
const [, , path, days] = process.argv;
const db = new DatabaseSync(path);
db.exec("PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON");
const conn = new Connection(db);
const paths = { runsDir: join(dirname(path), "runs") };
const now = Date.now() + Number(days) * 86_400_000;
prune(conn, createWorktreeRepo(conn), paths, { now, retentionDays: 7, maxSizeMb: null });
db.close();
