import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, describe, expect, it } from "vitest";
import type { GateRun } from "../../../src/core/code/gate/collect.js";
import type { KeeperDecisions } from "../../../src/core/code/gate/keep-pass.js";
import { openStored, readStores, type StoredOptions } from "../../../src/core/code/gate/stored.js";
import { codeStorePath, openCodeStore } from "../../../src/core/code/store/open.js";
import { CODE_SCHEMA_VERSION } from "../../../src/core/code/store/schema.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import { storePaths } from "../../../src/core/store/paths.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { ON } from "../helpers.js";
import { ownTmpdir } from "./collect-fixture.js";

/*
 * Spec 020 D11.7 (row 020-07c): the gate reads the stores only when both
 * are there at this Squeal's schema, and a failure while keying costs only
 * the runs it would have saved: every selected file runs, told once. With a
 * store missing it reads none and still keys, so its runs can be kept and
 * the store created then (D17.3, row 020-17c); a store it cannot read is
 * neither read nor written, and each completed file names why it was not
 * kept. Row 011-440: a store another process is still creating (schema
 * version 0, or locked at open) is missing, not unreadable, so the keeper
 * creates it. The keys a daemon gives are
 * `test/cli/code-gate-stored.test.ts`'s, the writes `code-gate-keep.test.ts`'s.
 */

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function dir(prefix: string): string {
  const made = mkdtempSync(join(tmpdir(), prefix));
  dirs.push(made);
  return made;
}

/** A common directory with the stores `which` names, empty and at this Squeal's schema. */
function commonDir(which: { main?: boolean; code?: boolean } = { main: true, code: true }) {
  const common = dir("squeal-stored-");
  if (which.main === true) {
    const store = openStore(common);
    if (isStoreOpenFailure(store)) throw new Error(store.reason);
    store.close();
  }
  if (which.code === true) {
    const store = openCodeStore(common, ON);
    if ("reason" in store) throw new Error(store.reason);
    store.close();
  }
  return common;
}

function options(common: string, extra: Partial<StoredOptions> = {}): StoredOptions {
  return {
    root: dir("squeal-stored-root-"),
    commonDir: common,
    policy: DEFAULT_POLICY,
    squealVersion: "0.0.0-test",
    env: {},
    adapters: () => Promise.reject(new Error("no adapter here")),
    ...extra,
  };
}

const REF = { project: "", path: "test/a.test.ts" };

describe("openStored: which stores it reads (spec 020 D11.7)", () => {
  it.each<[string, { main?: boolean }]>([
    ["the repository has no store", {}],
    ["the code store is missing", { main: true }],
  ])("reads none, and creates none on a lookup, when %s", async (_, which) => {
    const common = commonDir(which);
    const stored = openStored(options(common, { adapters: async () => [] }));
    expect(stored).not.toBeNull();
    expect(await stored?.stored("vitest", [REF])).toEqual(new Map());
    await stored?.close();
    expect(existsSync(storePaths(common).database)).toBe(which.main === true);
    expect(existsSync(codeStorePath(common))).toBe(false);
  });

  it("reads none when a store has another schema version, and tells why for each completed file", async () => {
    const common = commonDir();
    const db = new DatabaseSync(codeStorePath(common));
    db.exec("PRAGMA user_version = 99");
    db.close();
    expect(readStores(common)).toBeNull();
    const notes: string[] = [];
    const decided: KeeperDecisions[] = [];
    const given = options(common, {
      note: (text) => notes.push(text),
      decided: (so) => decided.push(so),
    });
    const stored = openStored(given);
    expect(await stored?.stored("vitest", [REF])).toEqual(new Map());
    expect(await stored?.peek("vitest", [REF])).toEqual(new Map());
    await stored?.ran(completed(REF));
    await stored?.flush();
    const why = `the stores were not read: the code store has schema version 99, not this Squeal's ${CODE_SCHEMA_VERSION}`;
    expect(notes).toEqual([`${why.replace(":", ", so every selected file runs:")}`]);
    expect(stored?.notKept()).toEqual(new Map([[REF.path, why]]));
    expect(decided.at(-1)).toEqual({ kept: [], notKept: [{ ...REF, reason: why }] });
    expect(stored?.kept()).toEqual([]);
    await stored?.close();
  });

  it("reads both stores of this Squeal's schema", async () => {
    const stored = openStored(options(commonDir()));
    expect(stored).not.toBeNull();
    await stored?.close();
  });
});

describe("readStores: a store still being created is missing (row 011-440)", () => {
  it("counts a code store at schema version 0 as missing and reads the main store", () => {
    const common = commonDir({ main: true });
    new DatabaseSync(codeStorePath(common)).close();
    const stores = readStores(common);
    expect([stores?.main === undefined, stores?.code === undefined]).toEqual([false, true]);
    stores?.close();
  });

  it("counts a main store at schema version 0 as missing and reads the code store", () => {
    const common = commonDir({ code: true });
    new DatabaseSync(storePaths(common).database).close();
    const stores = readStores(common);
    expect([stores?.main === undefined, stores?.code === undefined]).toEqual([true, false]);
    stores?.close();
  });

  it("counts a code store locked by its creator as missing", () => {
    const common = commonDir({ main: true });
    // As `openCodeStore` holds a new file before its WAL switch: a write transaction in the
    // default rollback journal, which locks every reader out.
    const creator = new DatabaseSync(codeStorePath(common));
    creator.exec("BEGIN EXCLUSIVE");
    creator.exec("CREATE TABLE t (x)");
    try {
      const stores = readStores(common);
      expect([stores?.main === undefined, stores?.code === undefined]).toEqual([false, true]);
      stores?.close();
    } finally {
      creator.exec("ROLLBACK");
      creator.close();
    }
  });
});

describe("openStored: a failure while keying (spec 020 D11.7)", () => {
  it("gives no stored file, tells why once, and leaves no scratch store", async () => {
    const notes: string[] = [];
    const given = options(commonDir(), { note: (text) => notes.push(text) });
    const leftInTmp = ownTmpdir();
    const stored = openStored(given);
    expect(await stored?.stored("vitest", [REF])).toEqual(new Map());
    expect(await stored?.stored("node-test", [REF])).toEqual(new Map());
    await stored?.close();
    expect(notes).toEqual([
      "the stores were not read, so every selected file runs: no adapter here",
    ]);
    expect(leftInTmp()).toEqual([]);
  });

  it("names the failure for each file a run completed (row 011-440)", async () => {
    const given = options(commonDir());
    const stored = openStored(given);
    expect(await stored?.stored("vitest", [REF])).toEqual(new Map());
    await stored?.ran(completed(REF));
    await stored?.flush();
    expect(stored?.notKept()).toEqual(
      new Map([[REF.path, "the stores were not read: no adapter here"]]),
    );
    await stored?.close();
  });
});

/** A Vitest run that completed `ref`, with no coverage record. */
function completed(ref: typeof REF): GateRun {
  const report = {
    end: "completed",
    durationMs: 1,
    completedFiles: [ref],
    results: [],
    fileErrors: [],
    failure: null,
  } as const;
  return { runner: "vitest", files: [ref], report, records: new Map() };
}
