import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { isCodeStoreOpenFailure, openCodeStore } from "../../../src/core/code/store/open.js";
import type { CodeStore } from "../../../src/core/code/store/types.js";
import { isLintStoreOpenFailure, openLintStore } from "../../../src/core/lint/store/open.js";
import type { LintStore } from "../../../src/core/lint/store/types.js";
import { ensureImportTables } from "../../../src/core/store/imports.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import { ensureBirthMarks } from "../../../src/core/store/state-born.js";
import { connectionOf } from "../../../src/core/store/store.js";
import { recordRekeys } from "../../../src/core/store/transfer-rekeys.js";
import { ensureWriteMarkers } from "../../../src/core/store/write-markers.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { Store } from "../../../src/core/types/store.js";

/*
 * Row 032-03 (spec 032 D5): the three stores, opened fresh as a daemon
 * opens them (`create: true`), in a temporary git common dir.
 */

/** The three stores' file names, in the order the contract files list them. */
export const STORE_FILES = ["store.sqlite", "code.sqlite", "lint.sqlite"] as const;
export type StoreFile = (typeof STORE_FILES)[number];

export interface OpenedStores {
  readonly commonDir: AbsolutePath;
  readonly store: Store;
  readonly code: CodeStore;
  readonly lint: LintStore;
  /** The path of each store's file. */
  readonly paths: Readonly<Record<StoreFile, string>>;
  /** Closes the stores and removes the directory. */
  readonly dispose: () => void;
}

/** A fresh common dir with the three stores open, each made by its real opener. */
export function openFreshStores(): OpenedStores {
  const root = mkdtempSync(join(tmpdir(), "squeal-contract-store-"));
  const commonDir = join(root, ".git") as AbsolutePath;
  mkdirSync(commonDir);
  writeFileSync(join(commonDir, "HEAD"), "ref: refs/heads/main\n");
  const store = openStore(commonDir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store.sqlite: ${JSON.stringify(store)}`);
  const code = openCodeStore(commonDir, { complexity: COMPLEXITY_ON }, { busyTimeoutMs: 10_000 });
  if (isCodeStoreOpenFailure(code)) throw new Error(`code.sqlite: ${JSON.stringify(code)}`);
  const lint = openLintStore(commonDir, { lint: LINT_ON }, { busyTimeoutMs: 10_000 });
  if (isLintStoreOpenFailure(lint)) throw new Error(`lint.sqlite: ${JSON.stringify(lint)}`);
  const dir = join(commonDir, "squeal");
  return {
    commonDir,
    store,
    code,
    lint,
    paths: {
      "store.sqlite": join(dir, "store.sqlite"),
      "code.sqlite": join(dir, "code.sqlite"),
      "lint.sqlite": join(dir, "lint.sqlite"),
    },
    dispose: () => {
      store.close();
      code.close();
      lint.close();
      rmSync(root, { recursive: true, force: true });
    },
  };
}

/**
 * The store-wide lazy tables and triggers made with no writer's rows:
 * a daemon's registration (`ensureBirthMarks`, `ensureWriteMarkers`,
 * `daemon.ts`) and an import's first slice (`ensureImportTables`, then
 * `recordRekeys` with no file). The tables made on a first write of rows
 * are made by `writeRows` (`rows.ts`), which the schema dump also calls.
 */
export function forceRegistrationTables(store: Store): void {
  ensureBirthMarks(store);
  ensureWriteMarkers(store);
  const conn = connectionOf(store);
  conn.transaction(() => {
    ensureImportTables(conn);
    recordRekeys(store, "contract-wt", "contract-import", [], new Map());
  });
}

// Only `enabled` is read by the openers; the rest of each section is the caller's.
const COMPLEXITY_ON = { enabled: true } as Parameters<typeof openCodeStore>[1]["complexity"];
const LINT_ON = { enabled: true } as Parameters<typeof openLintStore>[1]["lint"];
