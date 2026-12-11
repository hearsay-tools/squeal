import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { storePaths } from "../../../../src/core/store/paths.js";
import { connectionOf } from "../../../../src/core/store/store.js";
import type { ResultRepo, Store } from "../../../../src/core/types/store.js";
import type { CaseOutput, PruneInput } from "../case.js";
import { scratchStore } from "./shared.js";

/*
 * The `prune` kind (row 021-09): rows written straight into a fresh store
 * through SQL, which both trees' schema holds alike, then the tree's own
 * `Store.prune`. Outputs: what it says it removed and what the store and
 * the run logs hold after, and with `asked`, which of those keys have a
 * result after it (row 011-315). The store's size after is wording: the
 * pages a vacuum leaves are no stored meaning.
 */

const DAY_MS = 24 * 60 * 60 * 1000;
const NOW = 400 * DAY_MS;
const RETENTION_DAYS = 7;
/** A location long enough that a few hundred deleted results free whole pages. */
const LOCATION = "x".repeat(300);

const ago = (days: number) => NOW - days * DAY_MS;

/** Prunes the store `input` describes, made under `dir` as its common dir. */
export function pruneCase(input: PruneInput, dir: string): CaseOutput {
  const store = scratchStore(dir);
  try {
    const db = connectionOf(store).db;
    const { runsDir } = storePaths(dir);
    const roots = new Map(input.worktrees.map((w) => [w.id, rootOf(dir, w.id, w.root)]));
    db.exec("BEGIN IMMEDIATE");
    let check = 0;
    for (const w of input.worktrees) {
      db.prepare(
        `INSERT INTO worktrees (id, root, common_dir, is_main, registered_at) VALUES (?, ?, ?, ?, 0)`,
      ).run(w.id, roots.get(w.id) ?? "", dir, w.root === "main" ? 1 : 0);
      for (let i = 0; i < (w.rows ?? 0); i++) {
        const id = addCheck(db, ++check);
        db.prepare(
          `INSERT INTO known_states (worktree_id, check_id, outcome, validity) VALUES (?, ?, 'pass', 'current')`,
        ).run(w.id, id);
        db.prepare(
          `INSERT INTO file_hashes (worktree_id, path, mtime_ms, ctime_ms, size, inode, hash)
           VALUES (?, ?, 0, 0, 0, 0, 'h')`,
        ).run(w.id, `src/f${i}.ts`);
      }
    }
    for (const live of input.liveKeys ?? []) {
      db.prepare(
        `INSERT INTO test_file_keys (worktree_id, project, path, key, revision) VALUES (?, '', ?, ?, 1)`,
      ).run(live.worktree, `test/${live.key}.test.ts`, live.key);
    }
    for (const r of input.results) {
      for (let i = 0; i < r.count; i++) {
        const id = addCheck(db, ++check);
        db.prepare(
          `INSERT INTO results (check_id, key, outcome, duration_ms, location_path, worktree_id,
             revision, dirty, run_id, recorded_at, last_used_at)
           VALUES (?, ?, 'pass', 1, ?, ?, 1, 0, ?, ?, ?)`,
        ).run(id, r.key, LOCATION, r.worktree, r.run, ago(r.daysAgo), ago(r.daysAgo) + i);
      }
    }
    for (const c of input.checkpoints ?? []) {
      db.prepare(
        `INSERT INTO checkpoints (id, worktree_id, revision, kind, test_files, started_at,
           completed_at, end_state) VALUES (?, ?, 1, 'full', '[]', ?, ?, 'completed')`,
      ).run(c.id, c.worktree, ago(c.completedDaysAgo), ago(c.completedDaysAgo));
    }
    for (const run of input.runs ?? []) {
      const log = join(runsDir, run.id);
      mkdirSync(log, { recursive: true });
      writeFileSync(join(log, "output.log"), "log\n");
      const ended = run.endedDaysAgo === null ? null : ago(run.endedDaysAgo);
      db.prepare(
        `INSERT INTO runs (id, worktree_id, revision, test_files, checkpoint_id, log_dir,
           started_at, ended_at, end_state) VALUES (?, ?, 1, '[]', ?, ?, ?, ?, ?)`,
      ).run(
        run.id,
        run.worktree,
        run.checkpoint ?? null,
        log,
        ended ?? ago(0),
        ended,
        ended === null ? null : "completed",
      );
    }
    addLoadedLists(db, input.loadedLists);
    addListingViews(db, input.listingViews);
    addImportTables(db, input.imports);
    addMeta(db, input.meta);
    db.exec("COMMIT");

    const report = store.prune({
      now: NOW,
      retentionDays: RETENTION_DAYS,
      maxSizeMb: input.maxSizeMb ?? null,
    });
    const column = (sql: string) =>
      db
        .prepare(sql)
        .all()
        .map((row) => String(Object.values(row)[0]));
    const { bytesAfter, ...removed } = report;
    return {
      outputs: {
        ...withResults(store, input.asked),
        removed,
        worktrees: column("SELECT id FROM worktrees ORDER BY id"),
        results: column("SELECT worktree_id || ' ' || key FROM results ORDER BY 1"),
        runs: column("SELECT id FROM runs ORDER BY id"),
        logs: (input.runs ?? []).filter((r) => existsSync(join(runsDir, r.id))).map((r) => r.id),
        checkpoints: column("SELECT id FROM checkpoints ORDER BY id"),
        checks: column("SELECT count(*) FROM checks"),
        rows: column(
          `SELECT (SELECT count(*) FROM known_states) || ' states, ' ||
                  (SELECT count(*) FROM file_hashes) || ' hashes'`,
        ),
        ...metaAfter(db, input.meta),
      },
      wording: {
        bytesAfter,
        ...loadedListsLeft(db, input.loadedLists),
        ...listingViewsLeft(db, input.listingViews),
      },
    };
  } finally {
    store.close();
  }
}

/**
 * With `asked`, those of its keys with a result, in the order asked (row
 * 011-315). A tree before it has no `keysWithResults`: there the answer is
 * the keys `keysSince(0)` names, which that tree's code-store prune read
 * instead.
 */
function withResults(
  store: Store,
  asked: readonly string[] | undefined,
): { withResults?: readonly string[] } {
  if (asked === undefined) return {};
  const results: Pick<ResultRepo, "keysSince"> & Partial<Pick<ResultRepo, "keysWithResults">> =
    store.results;
  if (results.keysWithResults !== undefined) {
    return { withResults: results.keysWithResults(asked) };
  }
  const stored = new Set(results.keysSince(0).map((k) => k.key));
  return { withResults: [...new Set(asked)].filter((key) => stored.has(key)) };
}

/** Spec 022 D3's table, as releases 0.1.496 to 0.1.586 made it, with a list at each of `keys`. */
function addLoadedLists(db: ReturnType<typeof connectionOf>["db"], keys?: readonly string[]) {
  if (keys === undefined) return;
  db.exec(`CREATE TABLE loaded_modules (
    project TEXT NOT NULL, path TEXT NOT NULL, key TEXT NOT NULL,
    recorded_at INTEGER NOT NULL, modules TEXT NOT NULL,
    PRIMARY KEY (project, path, key)) STRICT, WITHOUT ROWID`);
  for (const key of keys) {
    db.prepare(
      `INSERT INTO loaded_modules (project, path, key, recorded_at, modules) VALUES ('', ?, ?, ?, '[]')`,
    ).run(`test/${key}.test.ts`, key, ago(0));
  }
}

/** The keys whose list a prune left, as wording: no key reads the table (a release leaves all). */
function loadedListsLeft(db: ReturnType<typeof connectionOf>["db"], keys?: readonly string[]) {
  if (keys === undefined) return {};
  const rows = db.prepare("SELECT key FROM loaded_modules ORDER BY key").all();
  return { loadedLists: rows.map((row) => String(row.key)) };
}

/** Row 025-58's table, as it makes it, with a listed directory of each of `worktrees`. */
function addListingViews(db: ReturnType<typeof connectionOf>["db"], worktrees?: readonly string[]) {
  if (worktrees === undefined) return;
  db.exec(`CREATE TABLE worktree_listing_views (
    worktree_id TEXT NOT NULL, path TEXT NOT NULL, identity TEXT, trusted INTEGER NOT NULL,
    view TEXT, recorded_at INTEGER NOT NULL,
    PRIMARY KEY (worktree_id, path)) STRICT, WITHOUT ROWID`);
  for (const id of worktrees) {
    db.prepare(
      `INSERT INTO worktree_listing_views (worktree_id, path, identity, trusted, view, recorded_at)
       VALUES (?, 'data/', '1/2/3', 1, 'v', ?)`,
    ).run(id, ago(0));
  }
}

/** The worktrees whose listings a prune left, as wording: no key reads the table. */
function listingViewsLeft(
  db: ReturnType<typeof connectionOf>["db"],
  worktrees?: readonly string[],
) {
  if (worktrees === undefined) return {};
  const rows = db.prepare("SELECT worktree_id FROM worktree_listing_views ORDER BY 1").all();
  return { listingViews: rows.map((row) => String(row.worktree_id)) };
}

/** Row 018-85: optional import tables seeded so import pruning runs without altering core outputs. */
function addImportTables(db: ReturnType<typeof connectionOf>["db"], mode?: "all" | "base") {
  if (mode === undefined) return;
  db.exec(`CREATE TABLE imports (
    id TEXT PRIMARY KEY, header TEXT NOT NULL, file_hash TEXT NOT NULL, imported_at INTEGER NOT NULL
  ) STRICT, WITHOUT ROWID;
  CREATE TABLE import_files (
    import_id TEXT NOT NULL, project TEXT NOT NULL, path TEXT NOT NULL,
    key TEXT NOT NULL, environment TEXT NOT NULL, closure TEXT NOT NULL, observed TEXT NOT NULL,
    PRIMARY KEY (import_id, project, path)
  ) STRICT, WITHOUT ROWID;`);
  if (mode === "all") {
    db.exec(`CREATE TABLE import_exported_files (
      import_id TEXT NOT NULL, project TEXT NOT NULL, path TEXT NOT NULL,
      key TEXT NOT NULL, environment TEXT NOT NULL, closure TEXT NOT NULL, observed TEXT NOT NULL,
      PRIMARY KEY (import_id, project, path)
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE import_identities (
      id TEXT PRIMARY KEY, import_id TEXT NOT NULL, slot INTEGER NOT NULL
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE import_rekeys (
      worktree_id TEXT NOT NULL, import_id TEXT NOT NULL, project TEXT NOT NULL, path TEXT NOT NULL,
      list TEXT NOT NULL, key TEXT, environment TEXT, closure TEXT, observed TEXT, refused TEXT,
      PRIMARY KEY (worktree_id, import_id, project, path)
    ) STRICT, WITHOUT ROWID;`);
  }
  const add = (id: string, daysAgo: number) => {
    db.prepare("INSERT INTO imports VALUES (?, '{}', 'h', ?)").run(id, ago(daysAgo));
    db.prepare("INSERT INTO import_files VALUES (?, '', 't.ts', 'k', 'e', 'c', 'o')").run(id);
    if (mode === "all") {
      db.prepare(
        "INSERT INTO import_exported_files VALUES (?, '', 't.ts', 'k', 'e', 'c', 'o')",
      ).run(id);
    }
  };
  for (let i = 0; i < 5; i++) add(`imp-new-${i}`, 1);
  add("imp-drop", 30);
  if (mode === "all") {
    db.prepare("INSERT INTO import_identities VALUES ('imp-drop-s1', 'imp-drop', 1)").run();
    db.prepare("INSERT INTO imports VALUES ('imp-drop-s1', '{}', 'h', ?)").run(ago(30));
    db.prepare(
      "INSERT INTO import_files VALUES ('imp-drop-s1', '', 't.ts', 'k', 'e', 'c', 'o')",
    ).run();
    db.prepare(
      "INSERT INTO import_rekeys (worktree_id, import_id, project, path, list) VALUES ('gone-wt', 'imp-drop', '', 't.ts', '')",
    ).run();
    add("imp-res", 30);
    add("imp-rekey", 30);
    db.prepare(
      "INSERT INTO import_rekeys (worktree_id, import_id, project, path, list) VALUES ('linked', 'imp-rekey', '', 't.ts', '')",
    ).run();
    db.prepare(
      "INSERT INTO import_rekeys (worktree_id, import_id, project, path, list) VALUES ('gone-wt', 'imp-rekey', '', 't.ts', '')",
    ).run();
    add("imp-state", 30);
    db.prepare(
      "UPDATE known_states SET origin_worktree = 'import:imp-state' WHERE worktree_id = 'linked'",
    ).run();
    add("imp-flight", 30);
    db.prepare("INSERT INTO meta (key, value) VALUES ('importing:imp-flight', ?)").run(
      String(ago(1)),
    );
    db.prepare("INSERT INTO meta (key, value) VALUES ('importing:imp-orphan', ?)").run(
      String(ago(30)),
    );
  }
}

/** A check row, its id `id`. */
function addCheck(db: ReturnType<typeof connectionOf>["db"], id: number): number {
  db.prepare(
    `INSERT INTO checks (id, kind, project, test_path, full_name, templated, first_seen_at)
     VALUES (?, 'test', '', 'test/a.test.ts', ?, 0, 0)`,
  ).run(id, `check ${id}`);
  return id;
}

/** The worktree's root: the repository at `dir`, a linked one, or a path that is not there. */
function rootOf(dir: string, id: string, root: PruneInput["worktrees"][number]["root"]): string {
  const path = join(dir, "roots", id);
  if (root === "gone") return path;
  mkdirSync(path, { recursive: true });
  if (root === "main") mkdirSync(join(path, ".git"), { recursive: true });
  else writeFileSync(join(path, ".git"), `gitdir: ${dir}/worktrees/${id}\n`);
  return path;
}

/** Writes `meta`'s rows, each value as JSON. */
function addMeta(db: ReturnType<typeof connectionOf>["db"], meta: PruneInput["meta"]): void {
  for (const [key, value] of Object.entries(meta ?? {})) {
    db.prepare("INSERT INTO meta (key, value) VALUES (?, ?)").run(key, JSON.stringify(value));
  }
}

/** With `meta`, what each of its keys holds after the prune, parsed; `null` when gone. */
function metaAfter(
  db: ReturnType<typeof connectionOf>["db"],
  meta: PruneInput["meta"],
): { meta?: Record<string, unknown> } {
  if (meta === undefined) return {};
  const read = db.prepare("SELECT value FROM meta WHERE key = ?");
  const after = Object.keys(meta).map((key) => {
    const row = read.get(key) as { value?: string } | undefined;
    return [key, row?.value === undefined ? null : JSON.parse(row.value)] as const;
  });
  return { meta: Object.fromEntries(after) };
}
