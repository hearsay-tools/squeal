import { existsSync, readFileSync, statSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../src/core/code/store/open.js";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../src/core/lint/store/open.js";
import { Connection, observeWrites } from "../../src/core/store/connection.js";
import {
  isStoreOpenFailure,
  JOURNAL_SIZE_LIMIT_BYTES,
  openStore,
} from "../../src/core/store/open.js";
import { connectionOf } from "../../src/core/store/store.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import { deferCleanup } from "../unit-cleanup.js";
import { fakeCommonDir } from "./helpers.js";

const CODE_ON: Pick<Policy, "complexity"> = {
  complexity: { ...DEFAULT_POLICY.complexity, enabled: true },
};

const LINT_ON: Pick<Policy, "lint"> = {
  lint: { ...DEFAULT_POLICY.lint, enabled: true },
};

/*
 * Row 021-42 (`specifications/021-remote-store-and-execution/research/opener-drifts.md`):
 * pins of every writable store opener's connection pragmas (drifts closed in
 * rows 021-43 and 021-44) and the zero-write, zero-lock invariant of
 * `create: false` opens on current caches.
 */

function pragma(db: DatabaseSync, name: string): number {
  const row = db.prepare(`PRAGMA ${name}`).get();
  return Number(Object.values(row ?? {})[0]);
}

/** Captures the open `DatabaseSync` of a store whose opener exposes no `connection` hook. */
function dbViaWriteObserver(store: { readonly transaction: <T>(fn: () => T) => T }): DatabaseSync {
  let db: DatabaseSync | null = null;
  observeWrites((openDb) => {
    db = openDb;
    return null;
  });
  try {
    store.transaction(() => {});
  } finally {
    observeWrites(null);
  }
  if (db === null) throw new Error("expected store.transaction to report its DatabaseSync");
  return db;
}

interface WritableOpener {
  readonly name: string;
  readonly open: (commonDir: string) => { readonly db: DatabaseSync; readonly close: () => void };
  readonly expected: {
    readonly journalSizeLimit: number;
    readonly cacheSize: number;
    readonly tempStore: number;
    readonly synchronous: number;
    /** 0 is off; on, SQLite reads back the page count it spills past. */
    readonly cacheSpillOff: boolean;
  };
}

const OPENERS: readonly WritableOpener[] = [
  {
    name: "main store (openStore)",
    open(commonDir) {
      const store = openStore(commonDir);
      if (isStoreOpenFailure(store)) throw new Error(`openStore failed: ${JSON.stringify(store)}`);
      return { db: connectionOf(store).db, close: () => store.close() };
    },
    expected: {
      journalSizeLimit: JOURNAL_SIZE_LIMIT_BYTES,
      cacheSize: -16384,
      tempStore: 2, // MEMORY
      synchronous: 1, // NORMAL
      cacheSpillOff: false,
    },
  },
  {
    name: "code store (openCodeStore)",
    open(commonDir) {
      let db: DatabaseSync | null = null;
      const store = openCodeStore(commonDir, CODE_ON, {
        connection: (opened) => {
          db = opened;
          return new Connection(opened);
        },
      });
      if (isCodeStoreOpenFailure(store)) {
        throw new Error(`openCodeStore failed: ${JSON.stringify(store)}`);
      }
      if (db === null) throw new Error("openCodeStore did not pass its DatabaseSync");
      return { db, close: () => store.close() };
    },
    expected: {
      journalSizeLimit: JOURNAL_SIZE_LIMIT_BYTES,
      cacheSize: -16384,
      tempStore: 2, // MEMORY
      synchronous: 1, // NORMAL
      cacheSpillOff: false,
    },
  },
  {
    name: "lint store (openLintStore)",
    open(commonDir) {
      const store = openLintStore(commonDir, LINT_ON);
      if (isLintStoreOpenFailure(store)) {
        throw new Error(`openLintStore failed: ${JSON.stringify(store)}`);
      }
      return { db: dbViaWriteObserver(store), close: () => store.close() };
    },
    expected: {
      journalSizeLimit: JOURNAL_SIZE_LIMIT_BYTES,
      // Spec 025 D19 (row 025-56): 2 MiB, and no spill under the write lock (024 D5).
      cacheSize: -2048,
      tempStore: 2, // MEMORY
      synchronous: 1, // NORMAL
      cacheSpillOff: true,
    },
  },
];

describe.each(OPENERS)("writable opener pragmas: $name (021-42)", ({ open, expected }) => {
  it("sets today's journal_size_limit, cache_size, temp_store, synchronous and cache_spill", () => {
    const dir = fakeCommonDir();
    const handle = open(dir);
    deferCleanup(handle.close);
    expect({
      journalSizeLimit: pragma(handle.db, "journal_size_limit"),
      cacheSize: pragma(handle.db, "cache_size"),
      tempStore: pragma(handle.db, "temp_store"),
      synchronous: pragma(handle.db, "synchronous"),
      cacheSpillOff: pragma(handle.db, "cache_spill") === 0,
    }).toEqual(expected);
  });
});

interface CacheOpener {
  readonly name: string;
  readonly path: (commonDir: string) => string;
  readonly createAndSeed: (commonDir: string) => { readonly close: () => void };
  readonly openExisting: (commonDir: string) => { readonly close: () => void };
}

const CACHES: readonly CacheOpener[] = [
  {
    name: "code store",
    path: codeStorePath,
    createAndSeed(commonDir) {
      const store = openCodeStore(commonDir, CODE_ON);
      if (isCodeStoreOpenFailure(store)) {
        throw new Error(`openCodeStore failed: ${JSON.stringify(store)}`);
      }
      store.meta.set("probe", "1");
      return store;
    },
    openExisting(commonDir) {
      const store = openCodeStore(commonDir, CODE_ON, { create: false });
      if (isCodeStoreOpenFailure(store)) {
        throw new Error(`openCodeStore(create: false) failed: ${JSON.stringify(store)}`);
      }
      return store;
    },
  },
  {
    name: "lint store",
    path: lintStorePath,
    createAndSeed(commonDir) {
      const store = openLintStore(commonDir, LINT_ON);
      if (isLintStoreOpenFailure(store)) {
        throw new Error(`openLintStore failed: ${JSON.stringify(store)}`);
      }
      store.meta.set("probe", "1");
      return store;
    },
    openExisting(commonDir) {
      const store = openLintStore(commonDir, LINT_ON, { create: false });
      if (isLintStoreOpenFailure(store)) {
        throw new Error(`openLintStore(create: false) failed: ${JSON.stringify(store)}`);
      }
      return store;
    },
  },
];

function walSize(path: string): number | null {
  const wal = `${path}-wal`;
  return existsSync(wal) ? statSync(wal).size : null;
}

describe.each(CACHES)("create: false open on a current $name (021-42)", (cache) => {
  it("writes nothing and takes no lock", () => {
    const dir = fakeCommonDir();
    const path = cache.path(dir);
    const creator = cache.createAndSeed(dir);
    const second = new DatabaseSync(path);
    deferCleanup(() => second.close());
    second.exec("PRAGMA busy_timeout = 0");
    // Read once on the second connection while the creator is still open so the
    // WAL stays on disk and `data_version` tracks any write by another connection.
    expect(second.prepare("SELECT value FROM meta WHERE key = ?").get("probe")).toEqual({
      value: "1",
    });
    creator.close();

    const versionBefore = pragma(second, "data_version");
    const bytesBefore = readFileSync(path);
    const walBefore = walSize(path);
    expect(walBefore).toBeGreaterThan(0);

    const reader = cache.openExisting(dir);
    deferCleanup(reader.close);

    expect(pragma(second, "data_version")).toBe(versionBefore);
    expect(readFileSync(path).equals(bytesBefore)).toBe(true);
    expect(walSize(path)).toBe(walBefore);
    expect(() => {
      second.exec("BEGIN IMMEDIATE");
      second.exec("ROLLBACK");
    }).not.toThrow();
  });
});

describe("the lint store's small page cache (025 D19, row 025-56)", () => {
  it("writes no page to the WAL before a commit, however large the transaction", () => {
    const dir = fakeCommonDir();
    const store = openLintStore(dir, LINT_ON);
    if (isLintStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
    deferCleanup(() => store.close());
    const path = lintStorePath(dir);
    store.meta.set("seed", "1");
    const before = walSize(path);
    // About 12 MB of pages, six times the 2 MiB cache (spec 024 D5: no spill under the lock).
    let during: number | null = null;
    store.transaction(() => {
      for (let i = 0; i < 4_000; i++) store.meta.set(`big.${i}`, "x".repeat(3_000));
      during = walSize(path);
    });
    expect(during).toBe(before);
    expect(walSize(path)).toBeGreaterThan(12_000_000);
  });
});
