/*
 * Throwaway probe (row 015-133). Opens a COPIED store (and code store) read
 * only, the way `squeal status` and `squeal impact` do (`status/open.ts`
 * `openReadOnly`), and runs a function inside one read transaction. The
 * worktree root is a real worktree path, read for bytes only (es-module-lexer
 * reads barrels; `hasBytes`); its id is sha256 of its real path, so the
 * copied rows of that worktree are the ones read. Never point `common` at a
 * live `.git` directory.
 */
import { DatabaseSync } from "node:sqlite";
import { codeSource, withCode } from "../../../../../../src/core/delivery/code-source.js";
import type { CodeStore } from "../../../../../../src/core/code/store/types.js";
import { Connection } from "../../../../../../src/core/store/connection.js";
import { storePaths } from "../../../../../../src/core/store/paths.js";
import { SCHEMA_VERSION, userVersion } from "../../../../../../src/core/store/schema.js";
import { createStore, readTransaction } from "../../../../../../src/core/store/store.js";
import type { Store } from "../../../../../../src/core/types/store.js";

export function withCopy<T>(
  common: string,
  root: string,
  fn: (store: Store, code: CodeStore | null) => T,
): T {
  if (!common.startsWith("/tmp/")) throw new Error(`refusing a store outside /tmp: ${common}`);
  const paths = storePaths(common);
  const db = new DatabaseSync(paths.database, { readOnly: true });
  const found = userVersion(db);
  if (found !== SCHEMA_VERSION) process.stderr.write(`schema ${found}, supported ${SCHEMA_VERSION}\n`);
  const store = createStore(new Connection(db), found, paths);
  try {
    return readTransaction(store, () => {
      const viaCode = withCode(codeSource(common, root), ({ store: code }) =>
        code.read(() => fn(store, code)),
      );
      return viaCode === null || viaCode === "missing" ? fn(store, null) : viaCode;
    });
  } finally {
    store.close();
  }
}
