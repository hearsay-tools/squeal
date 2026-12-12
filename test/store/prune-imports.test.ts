import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { Connection } from "../../src/core/store/connection.js";
import { observeWrites } from "../../src/core/store/connection.js";
import { EXPORTED_TABLE, IMPORT_TABLES } from "../../src/core/store/imports.js";
import { dropImports, KEPT_IMPORTS } from "../../src/core/store/prune-imports.js";
import { DELETE_BATCH } from "../../src/core/store/prune-rules.js";
import { connectionOf } from "../../src/core/store/store.js";
import { RESULTS_FORMAT, type ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { IDENTITY_TABLE, identityId } from "../../src/core/store/transfer-identities.js";
import { emptyTally, importSlices } from "../../src/core/store/transfer-import-slices.js";
import { REKEY_TABLE } from "../../src/core/store/transfer-rekeys.js";
import { importMark } from "../../src/core/types/state.js";
import type { Store } from "../../src/core/types/store.js";
import {
  DAY_MS,
  fakeCommonDir,
  knownState,
  open,
  result,
  tempDir,
  testCheck,
  worktree,
} from "./helpers.js";
import { raceAfterRead } from "./prune-race.js";

/*
 * Row 018-85 (spec 018 D3 and D11 as amended 2026-12-07): a prune deletes an
 * expired import's whole identity group unless something still uses it, in
 * write transactions of at most `DELETE_BATCH` rows, and the re-keys of
 * worktrees no longer registered.
 */

const NOW = 100 * DAY_MS;
const OLD = NOW - 30 * DAY_MS;
const CUTOFF = NOW - 7 * DAY_MS;
const OPTIONS = { now: NOW, retentionDays: 7, maxSizeMb: null } as const;
const CHILDREN = ["import_files", "import_exported_files", "import_rekeys"] as const;

afterEach(() => observeWrites(null));

/** A store with one live registered worktree, `live`, and every import table. */
function storeWithImports(tables = "all" as "all" | "base"): { store: Store; conn: Connection } {
  const store = open(fakeCommonDir());
  const root = tempDir();
  writeFileSync(join(root, ".git"), "gitdir: elsewhere\n");
  store.worktrees.upsert(worktree("live", root));
  const conn = connectionOf(store);
  for (const sql of Object.values(IMPORT_TABLES)) conn.db.exec(sql);
  if (tables === "all") conn.db.exec(EXPORTED_TABLE + IDENTITY_TABLE + REKEY_TABLE);
  return { store, conn };
}

function has(conn: Connection, table: string): boolean {
  return conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", table) !== null;
}

/**
 * Import `id` at `at` with `identities` further identities, each its own
 * `imports` row, and `files` test files under each identity and exported.
 */
function addImport(
  conn: Connection,
  id: string,
  at: number,
  { identities = 0, files = 2, body = "c" } = {},
): string[] {
  const ids = [id];
  conn.transaction(() => {
    for (let slot = 1; slot <= identities; slot++) {
      const further = identityId(id, slot);
      ids.push(further);
      conn.run("INSERT INTO import_identities VALUES (?, ?, ?)", further, id, slot);
    }
    for (const i of ids) {
      conn.run("INSERT INTO imports VALUES (?, '{}', 'hash', ?)", i, at);
      for (let f = 0; f < files; f++) {
        conn.run("INSERT INTO import_files VALUES (?, '', ?, 'k', 'e', ?, 'o')", i, `f${f}`, body);
      }
    }
    if (has(conn, "import_exported_files")) {
      for (let f = 0; f < files; f++) {
        conn.run(
          "INSERT INTO import_exported_files VALUES (?, '', ?, 'k', 'e', ?, 'o')",
          id,
          `f${f}`,
          body,
        );
      }
    }
  });
  return ids;
}

function rekey(conn: Connection, worktreeId: string, importId: string, path = "f0"): void {
  conn.run(
    "INSERT INTO import_rekeys (worktree_id, import_id, project, path, list) VALUES (?, ?, '', ?, '')",
    worktreeId,
    importId,
    path,
  );
}

/** The rows `ids` hold in each import table. */
function rowsOf(conn: Connection, ids: readonly string[]): Record<string, number> {
  const list = JSON.stringify(ids);
  const count = (sql: string) => Number(conn.get(sql, list)?.n);
  const out: Record<string, number> = {
    imports: count(
      "SELECT count(*) AS n FROM imports WHERE id IN (SELECT value FROM json_each(?))",
    ),
  };
  for (const table of CHILDREN) {
    if (!has(conn, table)) continue;
    out[table] = count(
      `SELECT count(*) AS n FROM ${table} WHERE import_id IN (SELECT value FROM json_each(?))`,
    );
  }
  if (has(conn, "import_identities")) {
    out.import_identities = count(
      "SELECT count(*) AS n FROM import_identities WHERE import_id IN (SELECT value FROM json_each(?))",
    );
  }
  return out;
}

const total = (rows: Record<string, number>) => Object.values(rows).reduce((a, b) => a + b, 0);

function prune(conn: Connection): void {
  for (const slice of dropImports(conn, CUTOFF)) slice();
}

describe("the import tables' prune (row 018-85)", () => {
  it("runs on a store without import tables, or with only the first two", () => {
    const store = open(fakeCommonDir());
    expect(() => store.prune(OPTIONS)).not.toThrow();
    expect(has(connectionOf(store), "imports")).toBe(false);

    const { store: base, conn } = storeWithImports("base");
    const fresh = Array.from({ length: KEPT_IMPORTS }, (_, i) => addImport(conn, `new${i}`, NOW));
    const old = addImport(conn, "old", OLD);
    base.prune(OPTIONS);
    expect(total(rowsOf(conn, old))).toBe(0);
    for (const ids of fresh) expect(rowsOf(conn, ids)).toEqual({ imports: 1, import_files: 2 });
  });

  it("keeps the newest primaries, each with eight identities, whatever their age", () => {
    const { store, conn } = storeWithImports();
    const groups = Array.from({ length: KEPT_IMPORTS + 2 }, (_, i) =>
      addImport(conn, `imp${i}`, OLD + i, { identities: 7 }),
    );
    store.prune(OPTIONS);
    const kept = groups.filter((ids) => total(rowsOf(conn, ids)) > 0);
    expect(kept).toEqual(groups.slice(2));
    for (const ids of kept) {
      expect(rowsOf(conn, ids)).toEqual({
        imports: 8,
        import_files: 16,
        import_exported_files: 2,
        import_rekeys: 0,
        import_identities: 7,
      });
    }
  });

  it("keeps an import newer than the cutoff beyond the newest", () => {
    const { store, conn } = storeWithImports();
    const recent = addImport(conn, "recent", CUTOFF + 1);
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    store.prune(OPTIONS);
    expect(rowsOf(conn, recent).imports).toBe(1);
  });

  it("deletes an expired group whole, no write past DELETE_BATCH rows", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    const old = addImport(conn, "old", OLD, { identities: 3, files: 300 });
    rekey(conn, "gone-worktree", identityId("old", 2));
    const seen: number[] = [];
    observeWrites((db) => {
      const changes = () => Number(db.prepare("SELECT total_changes() AS n").get()?.n);
      const before = changes();
      return () => seen.push(changes() - before);
    });
    store.prune(OPTIONS);
    observeWrites(null);
    expect(rowsOf(conn, old)).toEqual({
      imports: 0,
      import_files: 0,
      import_exported_files: 0,
      import_rekeys: 0,
      import_identities: 0,
    });
    expect(Math.max(...seen)).toBeLessThanOrEqual(DELETE_BATCH);
  });

  it("keeps a group while a result is stored under one of its identities", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    const old = addImport(conn, "old", OLD, { identities: 3 });
    // Recent, so the results prune keeps it.
    store.results.putMany([
      result(testCheck("t"), "k1", { worktreeId: importMark(old[3] as string), recordedAt: NOW }),
    ]);
    store.prune(OPTIONS);
    expect(rowsOf(conn, old).imports).toBe(4);
    expect(rowsOf(conn, old).import_files).toBe(8);
  });

  it("keeps a group a registered worktree re-keyed, not one only a gone worktree did", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    const used = addImport(conn, "used", OLD, { identities: 2 });
    rekey(conn, "live", used[2] as string);
    const unused = addImport(conn, "unused", OLD);
    rekey(conn, "gone-worktree", "unused");
    store.prune(OPTIONS);
    expect(rowsOf(conn, used)).toMatchObject({ imports: 3, import_rekeys: 1 });
    expect(total(rowsOf(conn, unused))).toBe(0);
  });

  it("keeps a group a registered worktree's known state came from", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    const old = addImport(conn, "old", OLD, { identities: 1 });
    adopt(store, "live", old[1] as string);
    store.prune(OPTIONS);
    expect(rowsOf(conn, old).imports).toBe(2);
  });

  it("deletes a gone worktree's re-keys of an expired recorded import, leaving fresh and in-flight imports", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW + i);
    addImport(conn, "fresh", NOW - DAY_MS);
    rekey(conn, "unregistered", "fresh");
    rekey(conn, "unregistered", "n0"); // kept as one of the newest, yet expired
    rekey(conn, "unregistered", "in-flight"); // no `imports` row yet (written last)
    rekey(conn, "live", "in-flight");
    // `n0` expired: older than the cutoff although kept.
    conn.run("UPDATE imports SET imported_at = ? WHERE id = 'n0'", OLD);
    store.prune(OPTIONS);
    const left = conn
      .all("SELECT worktree_id, import_id FROM import_rekeys ORDER BY worktree_id, import_id")
      .map((row) => `${row.worktree_id}/${row.import_id}`);
    expect(left).toEqual(["live/in-flight", "unregistered/fresh", "unregistered/in-flight"]);
  });

  it("frees the deleted group's pages", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    addImport(conn, "old", OLD, { identities: 1, files: 400, body: "x".repeat(2000) });
    const pages = () => Number(conn.get("PRAGMA page_count")?.page_count);
    const before = pages();
    store.prune(OPTIONS);
    expect(Number(conn.get("PRAGMA freelist_count")?.freelist_count)).toBe(0);
    expect(before - pages()).toBeGreaterThan(400);
  });
});

describe("the import tables' prune, two at once (row 018-85)", () => {
  /** An expired group, with the newest primaries beside it. */
  function expiredGroup(files = 2) {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    const old = addImport(conn, "old", OLD, { identities: 2, files });
    return { store, conn, old, whole: rowsOf(conn, old) };
  }

  it("keeps the group when a re-import stores its results between the read and the delete", () => {
    const { store, conn, old, whole } = expiredGroup();
    raceAfterRead(conn, dropImports(conn, CUTOFF), "imports", () => {
      store.results.putMany([
        result(testCheck("t"), "k1", { worktreeId: importMark(old[2] as string), recordedAt: NOW }),
      ]);
    });
    expect(rowsOf(conn, old)).toEqual(whole);
  });

  it("keeps the group when a live worktree adopts one of its results meanwhile", () => {
    const { store, conn, old, whole } = expiredGroup();
    raceAfterRead(conn, dropImports(conn, CUTOFF), "imports", () => adopt(store, "live", "old"));
    expect(rowsOf(conn, old)).toEqual(whole);
  });

  it("stops between slices, its parent rows kept, when a re-import lands mid-delete", () => {
    const { store, conn, old } = expiredGroup(DELETE_BATCH);
    let writes = 0;
    for (const slice of dropImports(conn, CUTOFF)) {
      if (slice() !== false) writes++;
      if (writes === 1) {
        store.results.putMany([
          result(testCheck("t"), "k1", { worktreeId: importMark("old"), recordedAt: NOW }),
        ]);
      }
    }
    expect(rowsOf(conn, old)).toMatchObject({ imports: 3, import_identities: 2 });
  });

  it("leaves no orphan when cut off, and the next prune finishes the group", () => {
    const { conn, old } = expiredGroup(DELETE_BATCH);
    for (const slice of dropImports(conn, CUTOFF)) {
      slice();
      const rows = rowsOf(conn, old);
      if (rows.import_files === 0 && rows.imports === 3) break;
      expect(rows.imports).toBe(3);
    }
    expect(rowsOf(conn, old)).toMatchObject({ imports: 3, import_identities: 2, import_files: 0 });
    prune(conn);
    expect(total(rowsOf(conn, old))).toBe(0);
  });

  it("keeps a worktree's re-keys when it registers between the read and the delete", () => {
    const { store, conn } = expiredGroup();
    conn.run("UPDATE imports SET imported_at = ? WHERE id = 'n0'", OLD);
    rekey(conn, "late", "n0");
    raceAfterRead(conn, dropImports(conn, CUTOFF), "import_rekeys", () => {
      store.worktrees.upsert(worktree("late", tempDir()));
    });
    expect(conn.all("SELECT worktree_id FROM import_rekeys")).toEqual([{ worktree_id: "late" }]);
  });

  it("keeps every import_files row when a concurrent sliced re-import refreshes an expired import mid-prune", () => {
    const count = DELETE_BATCH + 40;
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    addImport(conn, "old", OLD, { files: count });
    const bundle: ResultsBundle = {
      format: RESULTS_FORMAT,
      header: {
        squealVersion: "0.1.774",
        keyFormat: 21,
        createdAt: NOW,
        commit: "a".repeat(40),
        dirty: false,
        source: { kind: "local" },
      },
      environments: [{ project: "", hash: "e", descriptor: null }],
      testFiles: Array.from({ length: count }, (_, f) => ({
        project: "",
        path: `f${f}`,
        key: `k${f}`,
        closure: null,
        observed: { observed: [] },
      })),
      observedStartup: [],
      results: Array.from({ length: count }, (_, f) => ({
        project: "",
        testPath: `f${f}`,
        kind: "test" as const,
        fullName: `t${f}`,
        location: null,
        key: `k${f}`,
        outcome: "pass" as const,
        durationMs: 1,
      })),
    };
    const pruner = dropImports(conn, CUTOFF);
    const importer = importSlices(
      store,
      bundle,
      { importId: "old", fileHash: "hash", now: NOW },
      emptyTally(),
    );
    // Pruner reads candidates, then deletes one batch of `import_files` (256 rows).
    let deletes = 0;
    while (deletes < 1) {
      const next = pruner.next();
      expect(next.done).toBe(false);
      if (!next.done && next.value() !== false) deletes++;
    }
    expect(rowsOf(conn, ["old"]).import_files).toBe(count - DELETE_BATCH);
    // Interleave remaining import slices and prune slices one by one.
    let imp = importer.next();
    let pru = pruner.next();
    while (!imp.done || !pru.done) {
      if (!imp.done) {
        imp.value.run();
        imp = importer.next();
      }
      if (!pru.done) {
        pru.value();
        pru = pruner.next();
      }
    }
    expect(rowsOf(conn, ["old"])).toMatchObject({
      imports: 1,
      import_files: count,
      import_exported_files: count,
    });
    expect(conn.get("SELECT value FROM meta WHERE key = 'importing:old'")).toBeNull();
  });

  it("keeps an active expired re-import's unregistered-worktree re-key record (review 0.1.774 B2)", () => {
    const { store, conn } = storeWithImports();
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    addImport(conn, "old", OLD, { files: 1 });
    const bundle: ResultsBundle = {
      format: RESULTS_FORMAT,
      header: {
        squealVersion: "0.1.774",
        keyFormat: 21,
        createdAt: NOW,
        commit: "b".repeat(40),
        dirty: false,
        source: { kind: "local" },
      },
      environments: [{ project: "", hash: "e", descriptor: null }],
      testFiles: [
        {
          project: "",
          path: "f0",
          key: "k0",
          closure: null,
          observed: { observed: [] },
        },
      ],
      observedStartup: [],
      results: [
        {
          project: "",
          testPath: "f0",
          kind: "test",
          fullName: "t0",
          location: null,
          key: "k0",
          outcome: "pass",
          durationMs: 1,
        },
      ],
    };
    const importer = importSlices(
      store,
      bundle,
      {
        importId: "old",
        fileHash: "hash",
        now: NOW,
        rekeying: {
          worktreeId: "not-registered",
          blobs: null,
          gitEntry: null,
          closure: () => undefined,
        },
      },
      emptyTally(),
    );
    // Advance through the files slice (writes `importing:old` and `import_rekeys`).
    let step = importer.next();
    while (!step.done) {
      step.value.run();
      if (step.value.what === "an import's files") break;
      step = importer.next();
    }
    expect(
      conn.all(
        "SELECT worktree_id, import_id FROM import_rekeys WHERE worktree_id = 'not-registered'",
      ),
    ).toHaveLength(1);
    prune(conn);
    expect(
      conn.all(
        "SELECT worktree_id, import_id FROM import_rekeys WHERE worktree_id = 'not-registered'",
      ),
    ).toHaveLength(1);
    // Finish remaining slices and confirm the guard clears and the re-key survives.
    step = importer.next();
    while (!step.done) {
      step.value.run();
      step = importer.next();
    }
    expect(
      conn.all(
        "SELECT worktree_id, import_id FROM import_rekeys WHERE worktree_id = 'not-registered'",
      ),
    ).toHaveLength(1);
    expect(conn.get("SELECT value FROM meta WHERE key = 'importing:old'")).toBeNull();
  });

  it("uses covering index known_states_import_origin, skips when absent, and stays well under 250 ms (review 0.1.774 B4)", () => {
    const { conn } = storeWithImports();
    const planText = (sql: string, ...params: unknown[]) =>
      conn
        .all(`EXPLAIN QUERY PLAN ${sql}`, ...(params as [string]))
        .map((r) => String(r.detail))
        .join("\n");
    const candidatePlan = planText(
      `SELECT DISTINCT k.origin_worktree FROM known_states k
       WHERE k.origin_worktree GLOB 'import:*'
         AND EXISTS (SELECT 1 FROM worktrees w WHERE w.id = k.worktree_id)`,
    );
    const lockPlan = planText(
      `SELECT 1 AS found FROM known_states k
       WHERE k.origin_worktree GLOB 'import:*'
         AND k.origin_worktree IN (SELECT value FROM json_each(?))
         AND EXISTS (SELECT 1 FROM worktrees w WHERE w.id = k.worktree_id)
       LIMIT 1`,
      JSON.stringify([importMark("old")]),
    );
    expect(candidatePlan).toContain("COVERING INDEX known_states_import_origin");
    expect(lockPlan).toContain("COVERING INDEX known_states_import_origin");

    // Seed 50,000 own known_states rows and measure actual dropImports write-lock holds.
    for (let i = 0; i < KEPT_IMPORTS; i++) addImport(conn, `n${i}`, NOW);
    addImport(conn, "old", OLD, { files: 1 });
    conn.transaction(() => {
      for (let i = 1; i <= 50_000; i++) {
        conn.run(
          "INSERT INTO checks (id, kind, project, test_path, full_name, templated, first_seen_at) VALUES (?, 'test', '', 't.ts', ?, 0, 0)",
          i,
          `c${i}`,
        );
        conn.run(
          "INSERT INTO known_states (worktree_id, check_id, outcome, validity) VALUES ('live', ?, 'pass', 'current')",
          i,
        );
      }
    });
    const holdsMs: number[] = [];
    observeWrites(() => {
      const start = performance.now();
      return () => holdsMs.push(performance.now() - start);
    });
    prune(conn);
    observeWrites(null);
    expect(total(rowsOf(conn, ["old"]))).toBe(0);
    expect(holdsMs.length).toBeGreaterThan(0);
    expect(Math.max(...holdsMs)).toBeLessThan(250);

    // Without the partial index (older store opened create:false), group pruning skips safely.
    addImport(conn, "old2", OLD, { files: 1 });
    conn.db.exec("DROP INDEX known_states_import_origin");
    prune(conn);
    expect(rowsOf(conn, ["old2"]).imports).toBe(1);
  });

  it("removes expired orphan importing:* guards while keeping active first-import guards (review 0.1.774 N1)", () => {
    const { conn } = storeWithImports();
    conn.run("INSERT INTO meta (key, value) VALUES ('importing:crashed-old', ?)", String(OLD));
    conn.run("INSERT INTO meta (key, value) VALUES ('importing:active-first', ?)", String(NOW));
    prune(conn);
    expect(conn.get("SELECT value FROM meta WHERE key = 'importing:crashed-old'")).toBeNull();
    expect(conn.get("SELECT value FROM meta WHERE key = 'importing:active-first'")).toEqual({
      value: String(NOW),
    });
  });
});

/** `worktreeId` holds a known state that came from import identity `importId`. */
function adopt(store: Store, worktreeId: string, importId: string): void {
  store.knownStates.upsertMany([
    {
      ...knownState(worktreeId, testCheck("adopted")),
      origin: { kind: "imported", importId, commit: null },
    },
  ]);
}
