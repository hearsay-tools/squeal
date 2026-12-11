import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../../src/core/code/store/open.js";
import type { CodeStore } from "../../../src/core/code/store/types.js";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../../src/core/lint/store/open.js";
import type { LintStore } from "../../../src/core/lint/store/types.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import { connectionOf } from "../../../src/core/store/store.js";
import { CLOSURE_WRITES_KEY, statesMarkerMetaKey } from "../../../src/core/store/write-markers.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { Store } from "../../../src/core/types/store.js";
import { WORKTREE } from "../store/fixture.js";
import { MARKER_VALUE } from "../store/generate.js";
import { dumpRows } from "../store/row-dump.js";

/*
 * Row 032-14: the stores one golden case reads, made in a temporary common
 * dir by their real openers, then dumped as `rows.jsonl` lines (`db`,
 * `table`, `row`, no `decoded`) into the case's input, so the Rust test
 * loads the same rows into `schema.sql`'s tables (`test/contracts/store/`).
 * The dump is taken before the TypeScript read runs: a read that migrates an
 * older code or lint store in place must not change the input.
 */

/** How a case's code or lint store stands: absent; an empty file (`user_version` 0, which TypeScript migrates); one a newer Squeal made; or this release's, with the rows `build` writes. */
export type SideStore = "missing" | "older" | "newer" | "current";

/** A side store's dump: its rows, or its `user_version` with no rows (`empty`: no tables). */
export type DumpedSide =
  | readonly unknown[]
  | { readonly userVersion: number; readonly empty?: true };

/** Every store of one case as the Rust test loads it; a missing side store is absent. */
export interface DumpedStores {
  readonly "store.sqlite": readonly unknown[];
  readonly "code.sqlite"?: DumpedSide;
  readonly "lint.sqlite"?: DumpedSide;
}

export interface CaseStores {
  /** The worktree root: an empty temporary directory holding only `squeal.config.json`. */
  readonly root: AbsolutePath;
  readonly commonDir: AbsolutePath;
  readonly store: Store;
  /** The code store, made on first use; only when the case's code store is `current`. */
  code(): CodeStore;
  /** The lint store, made on first use; only when the case's lint store is `current`. */
  lint(): LintStore;
  /** Writes `squeal.config.json` at the root: an object as JSON, a string as it is. */
  config(value: unknown): void;
}

export interface CaseHow {
  readonly code?: SideStore;
  readonly lint?: SideStore;
}

/** The newer schema a `newer` side store holds. */
export const NEWER_VERSION = 99;

/**
 * Makes the stores, lets `build` write them, dumps them, then runs `read`
 * on them and removes the directory. Returns the dump and `read`'s value.
 */
export async function withStores<T>(
  how: CaseHow,
  build: (s: CaseStores) => void | Promise<void>,
  read: (s: CaseStores) => T,
): Promise<{ readonly stores: DumpedStores; readonly value: T }> {
  const scratch = mkdtempSync(join(tmpdir(), "squeal-contract-sections-"));
  const root = join(scratch, "root") as AbsolutePath;
  const commonDir = join(scratch, "common") as AbsolutePath;
  mkdirSync(root);
  mkdirSync(commonDir);
  writeFileSync(join(commonDir, "HEAD"), "ref: refs/heads/main\n");
  const store = openStore(commonDir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store.sqlite: ${JSON.stringify(store)}`);
  let code: CodeStore | undefined;
  let lint: LintStore | undefined;
  const s: CaseStores = {
    root,
    commonDir,
    store,
    code() {
      if (how.code !== "current") throw new Error("this case's code store is not current");
      if (code === undefined) {
        const opened = openCodeStore(commonDir, { complexity: ON }, { busyTimeoutMs: 10_000 });
        if (isCodeStoreOpenFailure(opened)) throw new Error(`code.sqlite: ${opened.reason}`);
        code = opened;
      }
      return code;
    },
    lint() {
      if (how.lint !== "current") throw new Error("this case's lint store is not current");
      if (lint === undefined) {
        const opened = openLintStore(commonDir, { lint: ON }, { busyTimeoutMs: 10_000 });
        if (isLintStoreOpenFailure(opened)) throw new Error(`lint.sqlite: ${opened.reason}`);
        lint = opened;
      }
      return lint;
    },
    config(value) {
      const text = typeof value === "string" ? value : JSON.stringify(value);
      writeFileSync(join(root, "squeal.config.json"), text);
    },
  };
  try {
    await build(s);
    if (how.code === "current") s.code();
    if (how.lint === "current") s.lint();
    await code?.sent();
    pinMarkers(store);
    const codeSide = side(how.code, codeStorePath(commonDir), () => {
      code?.close();
      code = undefined;
    });
    const lintSide = side(how.lint, lintStorePath(commonDir), () => {
      lint?.close();
      lint = undefined;
    });
    const stores: DumpedStores = {
      "store.sqlite": dumped("store.sqlite", join(commonDir, "squeal", "store.sqlite")),
      ...(codeSide === undefined ? {} : { "code.sqlite": codeSide }),
      ...(lintSide === undefined ? {} : { "lint.sqlite": lintSide }),
    };
    const value = read(s);
    return { stores, value };
  } finally {
    store.close();
    code?.close();
    lint?.close();
    rmSync(scratch, { recursive: true, force: true });
  }
}

/** Only `enabled` is read by the openers. */
const ON = { enabled: true } as never;

/**
 * The write markers' random values (`write-markers.ts`) set to the store
 * contract's fixed one, as `test/contracts/store/generate.ts` does; a marker
 * a case never made stays absent.
 */
function pinMarkers(store: Store): void {
  const conn = connectionOf(store);
  for (const key of [statesMarkerMetaKey(WORKTREE), CLOSURE_WRITES_KEY]) {
    conn.run("UPDATE meta SET value = ? WHERE key = ?", MARKER_VALUE, key);
  }
}

function dumped(name: string, path: string): unknown[] {
  return dumpRows(name, path, new Set()).map((line) => {
    const { db, table, row } = JSON.parse(line) as Record<string, unknown>;
    return { db, table, row };
  });
}

/** The side store's dump, after making an `older` or `newer` file; `close` closes a `current` one first. */
function side(
  state: SideStore | undefined,
  path: string,
  close: () => void,
): DumpedSide | undefined {
  switch (state ?? "missing") {
    case "missing":
      return undefined;
    case "older": {
      mkdirSync(join(path, ".."), { recursive: true });
      writeFileSync(path, "");
      return { userVersion: 0, empty: true };
    }
    case "newer": {
      mkdirSync(join(path, ".."), { recursive: true });
      const db = new DatabaseSync(path);
      db.exec(`PRAGMA user_version = ${NEWER_VERSION}`);
      db.exec("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)");
      db.close();
      return { userVersion: NEWER_VERSION };
    }
    case "current": {
      close();
      const name = path.endsWith("code.sqlite") ? "code.sqlite" : "lint.sqlite";
      return dumped(name, path);
    }
  }
}
