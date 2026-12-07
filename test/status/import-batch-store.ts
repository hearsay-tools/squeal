import { DatabaseSync, StatementSync } from "node:sqlite";
import { vi } from "vitest";
import type { EnvironmentDescriptor } from "../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import { ensureImportTables } from "../../src/core/store/imports.js";
import { connectionOf } from "../../src/core/store/store.js";
import { observedHash } from "../../src/core/store/transfer-bundle.js";
import { identityId } from "../../src/core/store/transfer-identities.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 018-83: stores of import rows written straight to the import tables,
 * so a test can hold hundreds of imports, or rows no importer writes (two
 * identities of one import at one key), and count the statements a read runs.
 */

export const HERE = "0123456789abcdef";

const COMMIT = "c".repeat(40);

export function descriptor(nodeVersion: string): EnvironmentDescriptor {
  return {
    keyFormat: KEY_FORMAT_VERSION,
    project: "",
    runnerName: "vitest",
    runnerVersion: "4.1.10",
    adapterVersion: "7",
    nodeVersion,
    platform: "linux",
    arch: "x64",
    installedDependencies: "deps",
    env: { names: [], hash: "none" },
    config: { root: "r" },
    files: [],
    ci: false,
    browser: false,
  };
}

/** A store whose worktree `HERE` keys project `""` with `env-here` (Node v24.22.1) and lists `keys`. */
export function storeWith(keys: readonly (readonly [string, string | null])[]): Store {
  const store = open(fakeCommonDir());
  recordWorktreeEnvironments(
    store,
    HERE,
    [{ hash: "env-here", descriptor: descriptor("v24.22.1") }],
    1,
  );
  store.testFileKeys.upsertMany(
    keys.map(([path, key]) => ({
      worktreeId: HERE,
      testFile: { project: "", path },
      key,
      revision: 1,
      pending: null,
    })),
  );
  return store;
}

/** Stores each `[hash, Node version]` descriptor, as an import of that environment would. */
export function environments(store: Store, nodes: readonly (readonly [string, string])[]): void {
  for (const [i, [hash, node]] of nodes.entries()) {
    const worktreeId = `e${i}`.padEnd(16, "0");
    recordWorktreeEnvironments(store, worktreeId, [{ hash, descriptor: descriptor(node) }], 1);
  }
}

/** One stored file row: path, key, environment hash. */
export type Row = readonly [path: string, key: string, environment: string];

export interface ImportRows {
  readonly id: string;
  readonly importedAt: number;
  /** `import_files` rows of the import's own id. */
  readonly stored: readonly Row[];
  /** `import_exported_files` rows; none for an import an earlier release made. */
  readonly exported?: readonly Row[];
  /** By slot from 1, the `import_files` rows of each further identity. */
  readonly further?: readonly (readonly Row[])[];
}

/** Writes `imports` to the import tables, as the importer's rows. */
export function writeImports(store: Store, imports: readonly ImportRows[]): void {
  const conn = connectionOf(store);
  conn.transaction(() => {
    ensureImportTables(conn);
    const files = (table: string, id: string, rows: readonly Row[]) => {
      for (const [path, key, environment] of rows) {
        conn.run(
          `INSERT INTO ${table} (import_id, project, path, key, environment, closure, observed)
           VALUES (?, '', ?, ?, ?, '', ?)`,
          id,
          path,
          key,
          environment,
          observedHash({}),
        );
      }
    };
    const header = (id: string) =>
      JSON.stringify({
        squealVersion: "0.0.0",
        keyFormat: KEY_FORMAT_VERSION,
        commit: COMMIT,
        dirty: false,
        createdAt: 1,
        source: {
          kind: "github",
          repository: "o/r",
          runId: id,
          ref: null,
          event: "push",
          sha: COMMIT,
        },
      });
    for (const i of imports) {
      conn.run(
        "INSERT INTO imports (id, header, file_hash, imported_at) VALUES (?, ?, 'h', ?)",
        i.id,
        header(i.id),
        i.importedAt,
      );
      files("import_files", i.id, i.stored);
      files("import_exported_files", i.id, i.exported ?? []);
      (i.further ?? []).forEach((rows, n) => {
        const id = identityId(i.id, n + 1);
        conn.run(
          "INSERT INTO imports (id, header, file_hash, imported_at) VALUES (?, ?, 'h', ?)",
          id,
          header(i.id),
          i.importedAt,
        );
        conn.run(
          "INSERT INTO import_identities (id, import_id, slot) VALUES (?, ?, ?)",
          id,
          i.id,
          n + 1,
        );
        files("import_files", id, rows);
      });
    }
  });
}

/** Runs `fn`, counting the SQL statements it executes on any `node:sqlite` database. */
export function counted<T>(fn: () => T): { value: T; statements: number } {
  let statements = 0;
  const spies = [
    ...(["all", "get", "run", "iterate"] as const).map((m) =>
      vi.spyOn(StatementSync.prototype, m).mockImplementation(function (
        this: StatementSync,
        ...args: unknown[]
      ) {
        statements++;
        // biome-ignore lint/suspicious/noExplicitAny: the original method, called with its own arguments.
        return (spies0[m] as any).apply(this, args);
      }),
    ),
    vi.spyOn(DatabaseSync.prototype, "exec").mockImplementation(function (
      this: DatabaseSync,
      sql: string,
    ) {
      statements++;
      return execOriginal.call(this, sql);
    }),
  ];
  try {
    return { value: fn(), statements };
  } finally {
    for (const spy of spies) spy.mockRestore();
  }
}

const spies0 = {
  all: StatementSync.prototype.all,
  get: StatementSync.prototype.get,
  run: StatementSync.prototype.run,
  iterate: StatementSync.prototype.iterate,
};
const execOriginal = DatabaseSync.prototype.exec;
