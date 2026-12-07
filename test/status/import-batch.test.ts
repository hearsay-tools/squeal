import { describe, expect, it } from "vitest";
import { readImports } from "../../src/core/status/imports.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { ImportStatus } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import {
  counted,
  environments,
  HERE,
  type ImportRows,
  storeWith,
  writeImports,
} from "./import-batch-store.js";

/*
 * Row 018-83 (018 D5, D11, D19; 025 D11): `readImports` reads the import
 * tables a fixed number of times per status read, whatever the number of
 * imports, and says of each what it said before: a file at a key one of the
 * import's further identities holds reads that identity's row, the lowest
 * slot first; a store an earlier release made, without the exported or
 * identity tables, reads `import_files` alone.
 */

const NONE = {
  sameKeyKept: 0,
  sameKeyNotAdopted: 0,
  environment: 0,
  closure: 0,
  observed: 0,
  content: 0,
  keysPending: 0,
  noKey: 0,
};

/** Here: `t/1` at `k1`, `t/2` at `k2`, `t/3` at `k3`; one CI environment on Node v26. */
function here(): Store {
  const store = storeWith([
    ["t/1", "k1"],
    ["t/2", "k2"],
    ["t/3", "k3"],
  ]);
  environments(store, [["env-ci", "v26.13.0"]]);
  return store;
}

/**
 * Import `n`: `t/1` at this worktree's key; `t/2` at another key in CI's
 * environment; `t/3` at another key, which its first further identity holds
 * at this worktree's; and forty files this worktree does not list.
 */
function importOf(n: number): ImportRows {
  const unlisted = Array.from(
    { length: 40 },
    (_, i) => [`u/${i}`, `ku-${n}-${i}`, "env-ci"] as const,
  );
  return {
    id: `imp-${String(n).padStart(4, "0")}`,
    importedAt: 1000 + n,
    stored: [
      ["t/1", "k1", "env-here"],
      ["t/2", `k2-${n}`, "env-ci"],
      ["t/3", `k3-${n}`, "env-here"],
      ...unlisted,
    ],
    exported: [
      ["t/1", "k1", "env-here"],
      ["t/2", `k2-${n}`, "env-ci"],
      ["t/3", `k3-${n}`, "env-here"],
      ...unlisted,
    ],
    further: [[["t/3", "k3", "env-here"], ...unlisted.slice(0, 5)]],
  };
}

const read = (store: Store) =>
  counted(() => readImports(store, HERE, store.testFileKeys.list(HERE), []));

/** What one import of `importOf` reads, less its id, source and time. */
const EACH = {
  commit: "c".repeat(40),
  currentResults: 0,
  testFiles: 3,
  currentFiles: 0,
  notCurrent: { ...NONE, sameKeyKept: 2, environment: 1 },
  environmentDifferences: ["Node v26.13.0 in the export, v24.22.1 here"],
  node: { exported: "v26.13.0", here: "v24.22.1", only: true },
};

const bare = ({ importId, source, importedAt, ...rest }: ImportStatus) => rest;

describe("status reads every import with a fixed number of statements (row 018-83)", () => {
  it("reads each of 300 imports as it reads one, newest first", () => {
    const store = here();
    writeImports(
      store,
      Array.from({ length: 300 }, (_, n) => importOf(n)),
    );
    const { value } = read(store);
    expect(value).toHaveLength(300);
    expect(value.map((i) => i.importId)).toEqual(
      Array.from({ length: 300 }, (_, n) => `imp-${String(299 - n).padStart(4, "0")}`),
    );
    expect(value[0]).toMatchObject({
      source: "CI run imp-0299 on o/r at cccccccc",
      importedAt: 1299,
    });
    for (const i of value) expect(bare(i)).toEqual(EACH);
  });

  it("runs as many statements for 300 imports as for 3, and few", () => {
    const few = here();
    writeImports(few, [0, 1, 2].map(importOf));
    const many = here();
    writeImports(
      many,
      Array.from({ length: 300 }, (_, n) => importOf(n)),
    );

    const small = read(few).statements;
    const started = performance.now();
    const large = read(many).statements;
    const ms = performance.now() - started;

    expect(large).toBe(small);
    expect(large).toBeLessThanOrEqual(30);
    // Generous for a slow machine: before row 018-83 the statements alone grew with the imports.
    expect(ms).toBeLessThan(5_000);
  });

  it("reads a file at the key of the lowest slot holding it, where two further identities hold one key", () => {
    const store = here();
    environments(store, [
      ["env-a", "v20.0.0"],
      ["env-b", "v18.0.0"],
    ]);
    writeImports(store, [
      {
        id: "imp",
        importedAt: 5,
        stored: [
          ["t/2", "k2-x", "env-ci"],
          ["t/3", "k3-x", "env-here"],
        ],
        exported: [
          ["t/2", "k2-x", "env-ci"],
          ["t/3", "k3-x", "env-here"],
        ],
        // No importer writes one key under two identities; a reader still takes slot 1's.
        further: [[["t/3", "k3", "env-a"]], [["t/3", "k3", "env-b"]]],
      },
    ]);
    const [only] = read(store).value;
    expect(only).toMatchObject({
      testFiles: 2,
      notCurrent: { ...NONE, sameKeyKept: 1, environment: 1 },
      // The last differing file of the project names it: `t/3` at slot 1's environment.
      environmentDifferences: ["Node v20.0.0 in the export, v24.22.1 here"],
      node: { exported: "v20.0.0", here: "v24.22.1", only: true },
    });
  });

  it("reads `import_files` alone in a store an earlier release made, without the exported or identity tables", () => {
    const store = here();
    const { exported, further, ...earlier } = importOf(0);
    writeImports(store, [earlier]);
    const conn = connectionOf(store);
    conn.db.exec("DROP TABLE import_exported_files; DROP TABLE import_identities");
    const [only] = read(store).value;
    expect(only).toMatchObject({
      testFiles: 3,
      // `t/3` reads its own row: no export row to fall back on, so no identity is looked for.
      notCurrent: { ...NONE, sameKeyKept: 1, environment: 1, content: 1 },
    });
  });

  it("runs one statement with no import tables, and few with the tables but no import", () => {
    const store = here();
    const keys = store.testFileKeys.list(HERE);
    connectionOf(store); // opened before counting, as status has it open
    expect(counted(() => readImports(store, HERE, keys, [])).statements).toBe(1);
    writeImports(store, []);
    const empty = counted(() => readImports(store, HERE, keys, []));
    expect(empty.value).toEqual([]);
    expect(empty.statements).toBeLessThanOrEqual(5);
  });
});
